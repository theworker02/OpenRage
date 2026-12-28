// The placement office regrets the overlap between the school and the canal.
//! YMAP placements — ORKB `fmt.ymap.foundation`.
//!
//! Entity fields follow the public typed model in ragekit `docs/maps.md`
//! (`Entity { archetype_name, position, rotation … }`) and CodeWalker
//! `CEntityDef` name/position/rotation usage. Normalized JSON/fixtures only —
//! not a meta binary parser.

use openrage_math::{Mat34, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EntityPlacement {
    /// Name of the archetype in a loaded YTYP (joaat-matched on resolve).
    pub archetype_name: String,
    pub position: Vec3,
    /// Quaternion xyzw (CodeWalker / ragekit entity rotation).
    pub rotation_xyzw: [f32; 4],
    pub scale_xy: [f32; 2],
    pub flags: u32,
    /// Optional parent entity index for LOD links (−1 = none).
    /// Walked by streaming (`SuppressedByLodChild`) and static placement.
    #[serde(default = "default_parent_index")]
    pub parent_index: i32,
    #[serde(default)]
    pub transform: Mat34,
}

fn default_parent_index() -> i32 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct YmapDocument {
    pub name: String,
    /// YTYP / map-types names this map depends on (fixture / manifest level).
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub entities: Vec<EntityPlacement>,
    pub orkb_ids: Vec<String>,
}

impl YmapDocument {
    pub fn empty(name: &str) -> Self {
        Self {
            name: name.into(),
            dependencies: Vec::new(),
            entities: Vec::new(),
            orkb_ids: vec!["fmt.ymap.foundation".into()],
        }
    }
}
