// Archetypes are hereditary. So is that dent in every mailbox.
//! YTYP archetypes — ORKB `fmt.ytyp.foundation`.
//!
//! Field names and `assetType` enum values come from public CodeWalker
//! `CBaseArchetypeDef` / `rage__fwArchetypeDef__eAssetType` (MetaTypes.cs at
//! pinned `src.codewalker`) and ragekit `docs/maps.md` (`MapTypes` / `Archetype`).
//! This module is the **normalized semantic model**, not a meta/PSO binary parser.

use serde::{Deserialize, Serialize};

/// `rage__fwArchetypeDef__eAssetType` (CodeWalker MetaTypes.cs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    #[default]
    Uninitialized = 0,
    Fragment = 1,
    Drawable = 2,
    DrawableDictionary = 3,
    Assetless = 4,
}

impl AssetType {
    pub fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Uninitialized),
            1 => Some(Self::Fragment),
            2 => Some(Self::Drawable),
            3 => Some(Self::DrawableDictionary),
            4 => Some(Self::Assetless),
            _ => None,
        }
    }

    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

/// One archetype (`CBaseArchetypeDef` semantic fields used for streaming deps).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Archetype {
    /// Archetype name (string form of the joaat name hash).
    pub name: String,
    /// Primary asset name (drawable / fragment / dict entry).
    pub asset_name: String,
    pub asset_type: AssetType,
    /// Optional dictionary names (empty = none). Hashes in-game; strings here for fixtures.
    #[serde(default)]
    pub texture_dictionary: String,
    #[serde(default)]
    pub drawable_dictionary: String,
    #[serde(default)]
    pub clip_dictionary: String,
    #[serde(default)]
    pub physics_dictionary: String,
    pub lod_dist: f32,
    pub flags: u32,
}

impl Archetype {
    pub fn name_hash(&self) -> u32 {
        openrage_core::jenkins_lowercase(&self.name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct YtypDocument {
    pub name: String,
    pub archetypes: Vec<Archetype>,
    pub orkb_ids: Vec<String>,
}

impl YtypDocument {
    pub fn empty(name: &str) -> Self {
        Self {
            name: name.into(),
            archetypes: Vec::new(),
            orkb_ids: vec!["fmt.ytyp.foundation".into()],
        }
    }

    pub fn find_by_name(&self, name: &str) -> Option<&Archetype> {
        let h = openrage_core::jenkins_lowercase(name);
        self.archetypes
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name) || a.name_hash() == h)
    }
}
