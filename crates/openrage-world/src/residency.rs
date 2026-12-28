// Eviction notices go out as soon as the camera leaves town.
//! Residency-gated drawable load/unload for world-block fixtures.
//!
//! ORKB `sys.streaming-budgets` / `sys.streaming-load`: apply sector/LOD/budget
//! decisions, async-prefetch resident drawables (dir or VFS) with
//! `spawn_blocking` decode, evict non-resident cache entries, and build a
//! filtered placement scene from the warmed library.

use crate::ResolveError;
use crate::drawable_lib::{DrawableFileRequest, DrawableLibrary};
use crate::place::{PlacementScene, build_placement_scene_with_library, default_asset_root_for};
use crate::resolve::{ResolveReport, ResolvedEntity, WorldBlockFixture};
use openrage_math::Vec3;
use openrage_streaming::{ResidencyReport, StreamCandidate, StreamingBudget, StreamingSystem};
use openrage_vfs::VirtualFs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Build streaming candidates from a resolve report.
pub fn candidates_from_report(report: &ResolveReport) -> Vec<StreamCandidate> {
    report
        .entities
        .iter()
        .map(|e| StreamCandidate {
            entity_index: e.entity_index,
            position: Vec3::new(e.position[0], e.position[1], e.position[2]),
            lod_dist: e.lod_dist,
            parent_index: e.parent_index,
            wants_drawable: e.wants_drawable(),
            wants_texture_dict: e.wants_texture_dict(),
            label: e.archetype_name.clone(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamPlaceReport {
    pub residency: ResidencyReport,
    pub loaded_assets: usize,
    pub evicted_assets: usize,
    pub placed_meshes: usize,
    /// Files fetched from disk/VFS on this sync.
    pub async_fetched: usize,
    pub async_io: bool,
    /// Decode ran on `spawn_blocking` worker threads.
    pub decode_blocking: bool,
    /// `directory` or `vfs`.
    pub byte_source: String,
    pub orkb_ids: Vec<String>,
}

#[derive(Debug)]
pub struct WorldStreamer {
    pub streaming: StreamingSystem,
    pub library: DrawableLibrary,
}

impl WorldStreamer {
    pub fn new(asset_root: impl Into<PathBuf>, streaming: StreamingSystem) -> Self {
        Self {
            streaming,
            library: DrawableLibrary::new(asset_root),
        }
    }

    pub fn from_vfs(vfs: Arc<VirtualFs>, streaming: StreamingSystem) -> Self {
        Self {
            streaming,
            library: DrawableLibrary::from_vfs(vfs),
        }
    }

    pub fn from_world_json(world_json: &Path, streaming: StreamingSystem) -> Self {
        Self::new(default_asset_root_for(world_json), streaming)
    }

    /// Async residency sync: parallel reads + blocking decode for resident assets.
    pub async fn async_place(
        &mut self,
        fixture: &WorldBlockFixture,
        camera: Vec3,
    ) -> Result<(PlacementScene, StreamPlaceReport), ResolveError> {
        let report = fixture.resolve()?;
        let candidates = candidates_from_report(&report);
        let residency = self.streaming.update_residency(camera, &candidates).clone();

        let resident: BTreeSet<usize> = residency
            .decisions
            .iter()
            .filter(|d| d.resident)
            .map(|d| d.entity_index)
            .collect();

        let before = self.library.cached_total();
        let mut reqs: Vec<DrawableFileRequest> = Vec::new();
        for e in &report.entities {
            if !resident.contains(&e.entity_index) {
                continue;
            }
            reqs.extend(DrawableLibrary::requests_for_entity(e));
        }
        let async_fetched = self.library.prefetch_async(&reqs).await?;

        for e in &report.entities {
            if !resident.contains(&e.entity_index) {
                continue;
            }
            let _ = self.library.mesh_for_entity(e)?;
        }

        let keep = retain_set_for_residents(&report.entities, &resident);
        self.library.retain_names(&keep);
        let after = self.library.cached_total();
        let evicted = before.saturating_sub(after);
        let byte_source = self.library.source().label().to_string();

        let placed = place_residents_only(fixture, &report, &resident, &mut self.library)?;

        let mut orkb = residency.orkb_ids.clone();
        for id in ["beh.static-placements", "sys.streaming-load"] {
            if !orkb.iter().any(|x| x == id) {
                orkb.push(id.into());
            }
        }

        let stream_report = StreamPlaceReport {
            residency,
            loaded_assets: after,
            evicted_assets: evicted,
            placed_meshes: placed.drawable_instances + placed.placeholder_instances,
            async_fetched,
            async_io: true,
            decode_blocking: true,
            byte_source,
            orkb_ids: orkb,
        };
        Ok((placed, stream_report))
    }

    /// Blocking wrapper around [`Self::async_place`] (owns a current-thread runtime).
    pub fn sync_place(
        &mut self,
        fixture: &WorldBlockFixture,
        camera: Vec3,
    ) -> Result<(PlacementScene, StreamPlaceReport), ResolveError> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| ResolveError::Message(format!("tokio runtime: {e}")))?;
        rt.block_on(self.async_place(fixture, camera))
    }
}

fn retain_set_for_residents(
    entities: &[ResolvedEntity],
    resident: &BTreeSet<usize>,
) -> BTreeSet<String> {
    let mut keep = BTreeSet::new();
    for e in entities {
        if !resident.contains(&e.entity_index) {
            continue;
        }
        for k in DrawableLibrary::retain_keys_for_entity(e) {
            keep.insert(k);
        }
    }
    keep
}

fn place_residents_only(
    fixture: &WorldBlockFixture,
    report: &ResolveReport,
    resident: &BTreeSet<usize>,
    library: &mut DrawableLibrary,
) -> Result<PlacementScene, ResolveError> {
    let filtered_entities: Vec<_> = report
        .entities
        .iter()
        .filter(|e| resident.contains(&e.entity_index))
        .cloned()
        .collect();
    let filtered_report = ResolveReport {
        ymap_name: report.ymap_name.clone(),
        entities: filtered_entities,
        unique_dependencies: report.unique_dependencies.clone(),
        orkb_ids: report.orkb_ids.clone(),
    };
    build_placement_scene_with_library(
        &filtered_report,
        &fixture.ymap.entities,
        Some(library),
        false,
        true,
    )
}

/// One-shot: load world JSON, stream at camera (async I/O under the hood).
pub fn stream_place_world(
    world_json: impl AsRef<Path>,
    camera: Vec3,
    streaming: StreamingSystem,
) -> Result<(PlacementScene, StreamPlaceReport), ResolveError> {
    let path = world_json.as_ref();
    let fixture = WorldBlockFixture::from_path(path)?;
    let mut streamer = WorldStreamer::from_world_json(path, streaming);
    streamer.sync_place(&fixture, camera)
}

/// One-shot via a VFS (loose mounts and/or OPEN RPFs).
pub fn stream_place_world_vfs(
    world_json: impl AsRef<Path>,
    vfs: Arc<VirtualFs>,
    camera: Vec3,
    streaming: StreamingSystem,
) -> Result<(PlacementScene, StreamPlaceReport), ResolveError> {
    let path = world_json.as_ref();
    let fixture = WorldBlockFixture::from_path(path)?;
    let mut streamer = WorldStreamer::from_vfs(vfs, streaming);
    streamer.sync_place(&fixture, camera)
}

/// One-shot async variant (call from an existing tokio runtime).
pub async fn stream_place_world_async(
    world_json: impl AsRef<Path>,
    camera: Vec3,
    streaming: StreamingSystem,
) -> Result<(PlacementScene, StreamPlaceReport), ResolveError> {
    let path = world_json.as_ref();
    let fixture = WorldBlockFixture::from_path(path)?;
    let mut streamer = WorldStreamer::from_world_json(path, streaming);
    streamer.async_place(&fixture, camera).await
}

pub fn default_streaming_for_block() -> StreamingSystem {
    StreamingSystem {
        grid: openrage_streaming::SectorGrid::new(64.0),
        sector_ring: 1,
        budget: StreamingBudget::default(),
        ..StreamingSystem::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/world/openrage_block.json")
    }

    fn drawables_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/world/drawables")
    }

    #[test]
    fn near_camera_loads_drawables_async_io() {
        let (placed, report) = stream_place_world(
            block_path(),
            Vec3::new(0.0, 0.0, 0.0),
            default_streaming_for_block(),
        )
        .unwrap();
        assert!(report.residency.resident_entities >= 2);
        assert!(report.loaded_assets >= 1);
        assert!(report.async_io);
        assert!(report.decode_blocking);
        assert_eq!(report.byte_source, "directory");
        assert!(report.async_fetched >= 1);
        assert!(placed.drawable_instances >= 1);
        assert!(report.orkb_ids.iter().any(|id| id == "sys.streaming-load"));
        // HD child resident → LOD parent suppressed.
        let lod = report
            .residency
            .decisions
            .iter()
            .find(|d| d.label == "or_prop_crate_lod")
            .unwrap();
        assert_eq!(
            lod.reject,
            Some(openrage_streaming::RejectReason::SuppressedByLodChild)
        );
        assert!(!lod.resident);
    }

    #[test]
    fn mid_range_uses_lod_parent_not_hd_child() {
        let (placed, report) = stream_place_world(
            block_path(),
            Vec3::new(1.4, 90.0, 0.4),
            default_streaming_for_block(),
        )
        .unwrap();
        let by = |name: &str| {
            report
                .residency
                .decisions
                .iter()
                .find(|d| d.label == name)
                .unwrap()
        };
        assert!(by("or_prop_crate_lod").resident);
        assert_eq!(
            by("or_prop_crate").reject,
            Some(openrage_streaming::RejectReason::OutsideLodDistance)
        );
        assert_eq!(placed.drawable_instances, 1);
    }

    #[test]
    fn far_camera_unloads_all() {
        let mut streamer =
            WorldStreamer::from_world_json(&block_path(), default_streaming_for_block());
        streamer.streaming.sector_ring = 0;
        let fixture = WorldBlockFixture::from_path(block_path()).unwrap();
        let (_near, near_rep) = streamer
            .sync_place(&fixture, Vec3::new(0.0, 0.0, 0.0))
            .unwrap();
        assert!(streamer.library.cached_total() >= 1);
        assert!(near_rep.async_fetched >= 1);
        let (far, report) = streamer
            .sync_place(&fixture, Vec3::new(400.0, 0.0, 0.0))
            .unwrap();
        assert_eq!(report.residency.resident_entities, 0);
        assert_eq!(streamer.library.cached_total(), 0);
        assert_eq!(far.drawable_instances, 0);
        assert!(report.evicted_assets >= 1);
        assert_eq!(report.async_fetched, 0);
    }

    #[tokio::test]
    async fn async_place_parallel_prefetch() {
        let mut streamer =
            WorldStreamer::from_world_json(&block_path(), default_streaming_for_block());
        let fixture = WorldBlockFixture::from_path(block_path()).unwrap();
        let (placed, report) = streamer
            .async_place(&fixture, Vec3::new(0.0, 0.0, 0.0))
            .await
            .unwrap();
        assert!(report.async_io);
        assert!(report.decode_blocking);
        assert!(report.async_fetched >= 2);
        assert_eq!(placed.drawable_instances, 2);
        let (_p2, r2) = streamer
            .async_place(&fixture, Vec3::new(0.0, 0.0, 0.0))
            .await
            .unwrap();
        assert_eq!(r2.async_fetched, 0);
    }

    #[test]
    fn vfs_loose_mount_loads_drawables() {
        let mut vfs = VirtualFs::new();
        vfs.mount_loose("world", drawables_dir()).unwrap();
        let (placed, report) = stream_place_world_vfs(
            block_path(),
            Arc::new(vfs),
            Vec3::new(0.0, 0.0, 0.0),
            default_streaming_for_block(),
        )
        .unwrap();
        assert_eq!(report.byte_source, "vfs");
        assert!(report.decode_blocking);
        assert!(report.async_fetched >= 2);
        assert_eq!(placed.drawable_instances, 2);
    }

    #[test]
    fn vfs_open_rpf_mount_loads_drawables() {
        let crate_ydr = std::fs::read(drawables_dir().join("or_prop_crate.ydr")).unwrap();
        let heads_ydd = std::fs::read(drawables_dir().join("or_ped_heads.ydd")).unwrap();
        let raw = openrage_rpf::build_flat_archive(
            &[
                ("or_prop_crate.ydr", crate_ydr.as_slice()),
                ("or_ped_heads.ydd", heads_ydd.as_slice()),
            ],
            openrage_rpf::Encryption::Open,
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let rpf_path = dir.path().join("openrage_block.rpf");
        std::fs::write(&rpf_path, &raw).unwrap();

        let mut vfs = VirtualFs::new();
        vfs.mount_rpf("block", &rpf_path).unwrap();
        let (placed, report) = stream_place_world_vfs(
            block_path(),
            Arc::new(vfs),
            Vec3::new(0.0, 0.0, 0.0),
            default_streaming_for_block(),
        )
        .unwrap();
        assert_eq!(report.byte_source, "vfs");
        assert!(report.decode_blocking);
        assert!(report.async_fetched >= 2);
        assert_eq!(placed.drawable_instances, 2);
    }
}
