//! World entities and map placement — Phase 3 metadata slice.
//!
//! Semantic YMAP/YTYP models + archetype→drawable dependency resolution.
//! Binary meta/PSO parsers are not claimed here.

#![forbid(unsafe_code)]

pub mod drawable_lib;
pub mod place;
pub mod residency;
pub mod resolve;
pub mod ybn;
pub mod ymap;
pub mod ytyp;

pub use drawable_lib::{
    AssetByteSource, DrawableFileKind, DrawableFileRequest, DrawableLibrary, LoadedDrawableMesh,
    MeshSource,
};
pub use place::{
    build_placement_scene, build_placement_scene_with_library, build_placement_scene_with_options,
    default_asset_root_for, placeholder_mesh, placement_scene_from_fixture,
    placement_scene_from_fixture_with_options, placement_scene_from_path,
    placement_scene_from_path_with_options, PlacementInstance, PlacementOptions, PlacementScene,
};
pub use residency::{
    candidates_from_report, default_streaming_for_block, stream_place_world,
    stream_place_world_async, stream_place_world_vfs, StreamPlaceReport, WorldStreamer,
};
pub use resolve::{
    dependencies_for_archetype, resolve_ymap, ArchetypeIndex, AssetDepKind, AssetDependency,
    ResolveError, ResolveReport, ResolvedEntity, WorldBlockFixture,
};
pub use ybn::{Aabb, CollisionBound, CollisionBounds, YbnDocument};
pub use ymap::{EntityPlacement, YmapDocument};
pub use ytyp::{Archetype, AssetType, YtypDocument};

#[derive(Debug, Default)]
pub struct WorldSystem {
    pub entity_count: usize,
    pub ticks: u64,
}

impl WorldSystem {
    pub fn tick(&mut self, _dt: f32) {
        self.ticks += 1;
    }

    /// Apply a resolve report's entity count (residency decisions live in streaming).
    pub fn load_resolved(&mut self, report: &ResolveReport) {
        self.entity_count = report.entities.len();
    }
}
