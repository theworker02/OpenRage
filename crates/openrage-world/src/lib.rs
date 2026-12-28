// We built a world and immediately needed a department of missing objects.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! World entities and map placement — Phase 3 metadata slice.
//!
//! Semantic YMAP/YTYP models + archetype→drawable dependency resolution.
//! Binary meta/PSO parsers are not claimed here.

#![forbid(unsafe_code)]

pub mod binary_import;
pub mod drawable_lib;
pub mod entity;
pub mod manifest;
pub mod place;
pub mod residency;
pub mod resolve;
pub mod vehicle_meta;
pub mod ybn;
pub mod ymap;
pub mod ytyp;

pub use binary_import::{ImportedFragmentBinding, import_yft_fragment};
pub use drawable_lib::{
    AssetByteSource, DrawableFileKind, DrawableFileRequest, DrawableLibrary, LoadedDrawableMesh,
    MeshSource,
};
pub use entity::{
    EntityAttachment, EntityError, EntityId, EntityStore, LiveEntity, RuntimeArchetype,
};
pub use manifest::{
    FragmentBinding, FragmentBone, ManifestArchetype, ManifestError, RUNTIME_MANIFEST_VERSION,
    RuntimeManifest, VehicleAnchor, VehicleLayout,
};
pub use place::{
    PlacementInstance, PlacementOptions, PlacementScene, build_placement_scene,
    build_placement_scene_with_library, build_placement_scene_with_options, default_asset_root_for,
    placeholder_mesh, placement_scene_from_fixture, placement_scene_from_fixture_with_options,
    placement_scene_from_path, placement_scene_from_path_with_options,
};
pub use residency::{
    StreamPlaceReport, WorldStreamer, candidates_from_report, default_streaming_for_block,
    stream_place_world, stream_place_world_async, stream_place_world_vfs,
};
pub use resolve::{
    ArchetypeIndex, AssetDepKind, AssetDependency, ResolveError, ResolveReport, ResolvedEntity,
    WorldBlockFixture, dependencies_for_archetype, resolve_ymap,
};
pub use vehicle_meta::{VehicleMetaDocument, VehicleMetaEntry, VehicleMetaError};
pub use ybn::{Aabb, CollisionBound, CollisionBounds, YbnDocument};
pub use ymap::{EntityPlacement, YmapDocument};
pub use ytyp::{Archetype, AssetType, YtypDocument};

#[derive(Debug, Default)]
pub struct WorldSystem {
    pub entity_count: usize,
    pub ticks: u64,
    pub live_entities: EntityStore,
}

impl WorldSystem {
    pub fn tick(&mut self, _dt: f32) {
        self.ticks += 1;
        self.entity_count = self.live_entities.len();
    }

    /// Apply a resolve report's entity count (residency decisions live in streaming).
    pub fn load_resolved(&mut self, report: &ResolveReport) {
        self.entity_count = report.entities.len();
    }
}
