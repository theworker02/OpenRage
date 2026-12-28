// Missing buildings are a paperwork problem until someone leans on one.
//! YMAP entity → YTYP archetype → drawable/texture dependency graph.
//!
//! ORKB `fmt.ymap.foundation` / `fmt.ytyp.foundation`. Resolution rules follow
//! public `assetType` meaning (CodeWalker `rage__fwArchetypeDef__eAssetType`)
//! and dictionary name fields on `CBaseArchetypeDef`. No binary meta decode.

use crate::ymap::{EntityPlacement, YmapDocument};
use crate::ytyp::{Archetype, AssetType, YtypDocument};
use openrage_core::jenkins_lowercase;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ResolveError {
    #[error("archetype not found for entity archetype_name={0}")]
    MissingArchetype(String),
    #[error("ymap dependency ytyp '{0}' was not loaded")]
    MissingDependency(String),
    #[error("I/O: {0}")]
    Io(String),
    #[error("JSON: {0}")]
    Json(String),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, ResolveError>;

/// A streaming/file dependency implied by an archetype.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AssetDependency {
    pub kind: AssetDepKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetDepKind {
    /// `name.ydr`
    Drawable,
    /// `name.ydd` (dictionary); entry may be separate via DrawableEntry
    DrawableDictionary,
    /// Entry inside a drawable dictionary (`asset_name` when type is DrawableDictionary).
    DrawableEntry,
    /// `name.yft`
    Fragment,
    /// `name.ytd`
    TextureDictionary,
    /// `name.ycd` when clip_dictionary is set
    ClipDictionary,
    /// Physics dictionary name when set (bound type not decoded here)
    PhysicsDictionary,
}

/// One placed entity after archetype lookup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedEntity {
    pub entity_index: usize,
    pub archetype_name: String,
    pub archetype_hash: u32,
    pub asset_type: AssetType,
    pub position: [f32; 3],
    pub rotation_xyzw: [f32; 4],
    /// From archetype `lodDist` (metres) — used by streaming residency.
    pub lod_dist: f32,
    /// YMAP entity `parentIndex` (−1 = none).
    #[serde(default = "default_parent_index")]
    pub parent_index: i32,
    pub dependencies: Vec<AssetDependency>,
}

fn default_parent_index() -> i32 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResolveReport {
    pub ymap_name: String,
    pub entities: Vec<ResolvedEntity>,
    /// Unique deps across all entities (sorted).
    pub unique_dependencies: Vec<AssetDependency>,
    pub orkb_ids: Vec<String>,
}

/// Index of archetypes from one or more YTYP documents.
#[derive(Debug, Default, Clone)]
pub struct ArchetypeIndex {
    /// name hash → (ytyp name, archetype)
    by_hash: BTreeMap<u32, (String, Archetype)>,
    ytyp_names: BTreeSet<String>,
}

impl ArchetypeIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_ytyp(&mut self, doc: &YtypDocument) {
        self.ytyp_names.insert(doc.name.clone());
        for a in &doc.archetypes {
            self.by_hash
                .insert(a.name_hash(), (doc.name.clone(), a.clone()));
        }
    }

    pub fn contains_ytyp(&self, name: &str) -> bool {
        self.ytyp_names.iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    pub fn get(&self, archetype_name: &str) -> Option<&(String, Archetype)> {
        let h = jenkins_lowercase(archetype_name);
        self.by_hash.get(&h)
    }

    pub fn len(&self) -> usize {
        self.by_hash.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }
}

/// Map an archetype to the files/entries a streamer must request.
pub fn dependencies_for_archetype(a: &Archetype) -> Vec<AssetDependency> {
    let mut deps = Vec::new();
    match a.asset_type {
        AssetType::Drawable => {
            let name = if a.asset_name.is_empty() {
                a.name.clone()
            } else {
                a.asset_name.clone()
            };
            deps.push(AssetDependency {
                kind: AssetDepKind::Drawable,
                name,
            });
        }
        AssetType::DrawableDictionary => {
            let dict = if a.drawable_dictionary.is_empty() {
                a.asset_name.clone()
            } else {
                a.drawable_dictionary.clone()
            };
            if !dict.is_empty() {
                deps.push(AssetDependency {
                    kind: AssetDepKind::DrawableDictionary,
                    name: dict,
                });
            }
            if !a.asset_name.is_empty() {
                deps.push(AssetDependency {
                    kind: AssetDepKind::DrawableEntry,
                    name: a.asset_name.clone(),
                });
            }
        }
        AssetType::Fragment => {
            let name = if a.asset_name.is_empty() {
                a.name.clone()
            } else {
                a.asset_name.clone()
            };
            deps.push(AssetDependency {
                kind: AssetDepKind::Fragment,
                name,
            });
        }
        AssetType::Assetless | AssetType::Uninitialized => {}
    }
    if !a.texture_dictionary.is_empty() {
        deps.push(AssetDependency {
            kind: AssetDepKind::TextureDictionary,
            name: a.texture_dictionary.clone(),
        });
    }
    if !a.clip_dictionary.is_empty() {
        deps.push(AssetDependency {
            kind: AssetDepKind::ClipDictionary,
            name: a.clip_dictionary.clone(),
        });
    }
    if !a.physics_dictionary.is_empty() {
        deps.push(AssetDependency {
            kind: AssetDepKind::PhysicsDictionary,
            name: a.physics_dictionary.clone(),
        });
    }
    deps
}

/// Resolve every entity in `ymap` against `index`.
///
/// If `ymap.dependencies` is non-empty, each named YTYP must be present in the index.
pub fn resolve_ymap(ymap: &YmapDocument, index: &ArchetypeIndex) -> Result<ResolveReport> {
    for dep in &ymap.dependencies {
        if !index.contains_ytyp(dep) {
            return Err(ResolveError::MissingDependency(dep.clone()));
        }
    }

    let mut entities = Vec::with_capacity(ymap.entities.len());
    let mut unique: BTreeSet<AssetDependency> = BTreeSet::new();

    for (entity_index, ent) in ymap.entities.iter().enumerate() {
        let resolved = resolve_entity(entity_index, ent, index)?;
        for d in &resolved.dependencies {
            unique.insert(d.clone());
        }
        entities.push(resolved);
    }

    Ok(ResolveReport {
        ymap_name: ymap.name.clone(),
        entities,
        unique_dependencies: unique.into_iter().collect(),
        orkb_ids: vec!["fmt.ymap.foundation".into(), "fmt.ytyp.foundation".into()],
    })
}

fn resolve_entity(
    entity_index: usize,
    ent: &EntityPlacement,
    index: &ArchetypeIndex,
) -> Result<ResolvedEntity> {
    let Some((_ytyp, arch)) = index.get(&ent.archetype_name) else {
        return Err(ResolveError::MissingArchetype(ent.archetype_name.clone()));
    };
    let dependencies = dependencies_for_archetype(arch);
    Ok(ResolvedEntity {
        entity_index,
        archetype_name: arch.name.clone(),
        archetype_hash: arch.name_hash(),
        asset_type: arch.asset_type,
        position: [ent.position.x, ent.position.y, ent.position.z],
        rotation_xyzw: ent.rotation_xyzw,
        lod_dist: arch.lod_dist,
        parent_index: ent.parent_index,
        dependencies,
    })
}

impl ResolvedEntity {
    /// Whether this entity wants a drawable / fragment / YDD entry resident.
    pub fn wants_drawable(&self) -> bool {
        self.dependencies.iter().any(|d| {
            matches!(
                d.kind,
                AssetDepKind::Drawable
                    | AssetDepKind::DrawableDictionary
                    | AssetDepKind::DrawableEntry
                    | AssetDepKind::Fragment
            )
        })
    }

    /// Whether this entity wants a texture dictionary resident.
    pub fn wants_texture_dict(&self) -> bool {
        self.dependencies
            .iter()
            .any(|d| d.kind == AssetDepKind::TextureDictionary)
    }
}

/// Authoring fixture: one JSON document with both a YTYP and a YMAP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldBlockFixture {
    pub ytyp: YtypDocument,
    pub ymap: YmapDocument,
}

impl WorldBlockFixture {
    pub fn from_json_str(s: &str) -> Result<Self> {
        serde_json::from_str(s).map_err(|e| ResolveError::Json(e.to_string()))
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let s =
            std::fs::read_to_string(path.as_ref()).map_err(|e| ResolveError::Io(e.to_string()))?;
        Self::from_json_str(&s)
    }

    pub fn resolve(&self) -> Result<ResolveReport> {
        let mut index = ArchetypeIndex::new();
        index.insert_ytyp(&self.ytyp);
        resolve_ymap(&self.ymap, &index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_math::Vec3;

    fn sample_fixture() -> WorldBlockFixture {
        WorldBlockFixture {
            ytyp: YtypDocument {
                name: "openrage_block_types".into(),
                archetypes: vec![
                    Archetype {
                        name: "or_prop_crate_lod".into(),
                        asset_name: "or_prop_crate".into(),
                        asset_type: AssetType::Drawable,
                        texture_dictionary: "or_prop_crate".into(),
                        drawable_dictionary: String::new(),
                        clip_dictionary: String::new(),
                        physics_dictionary: String::new(),
                        lod_dist: 120.0,
                        flags: 0,
                    },
                    Archetype {
                        name: "or_prop_crate".into(),
                        asset_name: "or_prop_crate".into(),
                        asset_type: AssetType::Drawable,
                        texture_dictionary: "or_prop_crate".into(),
                        drawable_dictionary: String::new(),
                        clip_dictionary: String::new(),
                        physics_dictionary: String::new(),
                        lod_dist: 60.0,
                        flags: 0,
                    },
                    Archetype {
                        name: "or_head_slot".into(),
                        asset_name: "or_head_001".into(),
                        asset_type: AssetType::DrawableDictionary,
                        texture_dictionary: "or_ped_heads".into(),
                        drawable_dictionary: "or_ped_heads".into(),
                        clip_dictionary: String::new(),
                        physics_dictionary: String::new(),
                        lod_dist: 40.0,
                        flags: 0,
                    },
                    Archetype {
                        name: "or_mlo_room".into(),
                        asset_name: "or_mlo_room".into(),
                        asset_type: AssetType::Assetless,
                        texture_dictionary: String::new(),
                        drawable_dictionary: String::new(),
                        clip_dictionary: String::new(),
                        physics_dictionary: String::new(),
                        lod_dist: 100.0,
                        flags: 0,
                    },
                ],
                orkb_ids: vec!["fmt.ytyp.foundation".into()],
            },
            ymap: YmapDocument {
                name: "openrage_block".into(),
                dependencies: vec!["openrage_block_types".into()],
                entities: vec![
                    EntityPlacement {
                        archetype_name: "or_prop_crate_lod".into(),
                        position: Vec3::new(1.4, 0.2, 0.4),
                        rotation_xyzw: [0.0, 0.0, 0.3827, 0.9239],
                        scale_xy: [1.0, 1.0],
                        flags: 0,
                        parent_index: -1,
                        transform: Default::default(),
                    },
                    EntityPlacement {
                        archetype_name: "or_prop_crate".into(),
                        position: Vec3::new(1.4, 0.2, 0.4),
                        rotation_xyzw: [0.0, 0.0, 0.3827, 0.9239],
                        scale_xy: [1.0, 1.0],
                        flags: 0,
                        parent_index: 0,
                        transform: Default::default(),
                    },
                    EntityPlacement {
                        archetype_name: "or_head_slot".into(),
                        position: Vec3::new(-1.2, 0.6, 0.9),
                        rotation_xyzw: [0.0, 0.2588, 0.0, 0.9659],
                        scale_xy: [1.0, 1.0],
                        flags: 0,
                        parent_index: -1,
                        transform: Default::default(),
                    },
                    EntityPlacement {
                        archetype_name: "or_mlo_room".into(),
                        position: Vec3::ZERO,
                        rotation_xyzw: [0.0, 0.0, 0.0, 1.0],
                        scale_xy: [1.0, 1.0],
                        flags: 0,
                        parent_index: -1,
                        transform: Default::default(),
                    },
                ],
                orkb_ids: vec!["fmt.ymap.foundation".into()],
            },
        }
    }

    #[test]
    fn resolves_drawable_and_ydd_deps() {
        let report = sample_fixture().resolve().unwrap();
        assert_eq!(report.entities.len(), 4);
        assert_eq!(report.entities[1].asset_type, AssetType::Drawable);
        assert_eq!(report.entities[1].parent_index, 0);
        assert!(
            report.entities[1]
                .dependencies
                .iter()
                .any(|d| { d.kind == AssetDepKind::Drawable && d.name == "or_prop_crate" })
        );
        assert!(
            report.entities[1].dependencies.iter().any(|d| {
                d.kind == AssetDepKind::TextureDictionary && d.name == "or_prop_crate"
            })
        );
        assert!(
            report.entities[2].dependencies.iter().any(|d| {
                d.kind == AssetDepKind::DrawableDictionary && d.name == "or_ped_heads"
            })
        );
        assert!(
            report.entities[2]
                .dependencies
                .iter()
                .any(|d| { d.kind == AssetDepKind::DrawableEntry && d.name == "or_head_001" })
        );
        assert!(report.entities[3].dependencies.is_empty());
        assert!(report.unique_dependencies.len() >= 4);
    }

    #[test]
    fn missing_archetype_is_explicit() {
        let mut f = sample_fixture();
        f.ymap.entities[0].archetype_name = "does_not_exist".into();
        let err = f.resolve().unwrap_err();
        assert!(matches!(err, ResolveError::MissingArchetype(_)));
    }

    #[test]
    fn missing_ytyp_dependency_is_explicit() {
        let mut f = sample_fixture();
        f.ymap.dependencies = vec!["not_loaded".into()];
        let err = f.resolve().unwrap_err();
        assert!(matches!(err, ResolveError::MissingDependency(_)));
    }

    #[test]
    fn fixture_file_roundtrip() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block.json"
        );
        let f = WorldBlockFixture::from_path(path).expect("fixture on disk");
        let report = f.resolve().unwrap();
        assert_eq!(report.ymap_name, "openrage_block");
        assert_eq!(report.entities.len(), 4);
        assert_eq!(report.entities[1].parent_index, 0);
        assert!(
            report
                .unique_dependencies
                .iter()
                .any(|d| d.kind == AssetDepKind::Drawable)
        );
    }

    #[test]
    fn asset_type_enum_matches_codewalker_values() {
        assert_eq!(AssetType::from_u32(2), Some(AssetType::Drawable));
        assert_eq!(AssetType::DrawableDictionary.as_u32(), 3);
        assert_eq!(AssetType::Assetless.as_u32(), 4);
    }
}
