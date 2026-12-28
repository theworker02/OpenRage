// If it is not on the manifest, it fell off the truck.
//! Versioned OpenRage runtime manifests for original world content.
//!
//! This JSON schema binds normalized archetypes, collision references, fragment
//! anchors, and vehicle attachment points without claiming any binary metadata layout.

use crate::{AssetType, EntityError, EntityStore, RuntimeArchetype};
use openrage_math::Mat34;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const RUNTIME_MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RuntimeManifest {
    pub version: u32,
    pub name: String,
    #[serde(default)]
    pub archetypes: Vec<ManifestArchetype>,
    #[serde(default)]
    pub vehicle_layouts: Vec<VehicleLayout>,
    #[serde(default)]
    pub fragment_bindings: Vec<FragmentBinding>,
    #[serde(default)]
    pub orkb_ids: Vec<String>,
}

impl RuntimeManifest {
    pub fn from_json_str(value: &str) -> Result<Self, ManifestError> {
        let manifest: Self =
            serde_json::from_str(value).map_err(|e| ManifestError::Json(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.version != RUNTIME_MANIFEST_VERSION {
            return Err(ManifestError::UnsupportedVersion(self.version));
        }
        let names: BTreeSet<_> = self.archetypes.iter().map(|a| a.name.as_str()).collect();
        if names.len() != self.archetypes.len() {
            return Err(ManifestError::DuplicateArchetype);
        }
        for owner in self
            .vehicle_layouts
            .iter()
            .map(|layout| &layout.archetype_name)
            .chain(
                self.fragment_bindings
                    .iter()
                    .map(|binding| &binding.archetype_name),
            )
        {
            if !names.contains(owner.as_str()) {
                return Err(ManifestError::UnknownArchetype(owner.clone()));
            }
        }
        Ok(())
    }

    /// Builds the immutable archetype registry, collecting named anchors declared
    /// in vehicle and fragment sections into each archetype's attachment contract.
    pub fn build_entity_store(&self) -> Result<EntityStore, ManifestError> {
        self.validate()?;
        let mut anchors: BTreeMap<&str, BTreeSet<String>> = self
            .archetypes
            .iter()
            .map(|archetype| (archetype.name.as_str(), archetype.attachment_points.clone()))
            .collect();
        for layout in &self.vehicle_layouts {
            let points = anchors
                .get_mut(layout.archetype_name.as_str())
                .expect("validated owner");
            for anchor in layout.seats.iter().chain(layout.doors.iter()) {
                if !points.insert(anchor.bone.clone()) {
                    return Err(ManifestError::DuplicateAnchor {
                        archetype: layout.archetype_name.clone(),
                        anchor: anchor.bone.clone(),
                    });
                }
            }
        }
        for binding in &self.fragment_bindings {
            let points = anchors
                .get_mut(binding.archetype_name.as_str())
                .expect("validated owner");
            for bone in &binding.bones {
                points.insert(bone.name.clone());
            }
        }

        let mut store = EntityStore::default();
        for archetype in &self.archetypes {
            let mut runtime = RuntimeArchetype::new(&archetype.name, archetype.asset_type);
            runtime.behavior_flags = archetype.behavior_flags;
            runtime.default_health = archetype.default_health;
            runtime.attachment_points = anchors.remove(archetype.name.as_str()).unwrap_or_default();
            store
                .register_archetype(runtime)
                .map_err(ManifestError::Entity)?;
        }
        Ok(store)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ManifestArchetype {
    pub name: String,
    pub asset_type: AssetType,
    #[serde(default)]
    pub behavior_flags: u64,
    #[serde(default = "default_health")]
    pub default_health: f32,
    #[serde(default)]
    pub attachment_points: BTreeSet<String>,
    /// A normalized collision-document/bound name, never a binary YBN offset.
    #[serde(default)]
    pub collision_ref: Option<String>,
}

fn default_health() -> f32 {
    100.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VehicleLayout {
    pub archetype_name: String,
    #[serde(default)]
    pub seats: Vec<VehicleAnchor>,
    #[serde(default)]
    pub doors: Vec<VehicleAnchor>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VehicleAnchor {
    pub id: String,
    pub bone: String,
    #[serde(default)]
    pub local_offset: Mat34,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FragmentBinding {
    pub archetype_name: String,
    /// Application-authored resource key, not a YFT field or pointer.
    pub fragment_ref: String,
    #[serde(default)]
    pub bones: Vec<FragmentBone>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FragmentBone {
    pub name: String,
    #[serde(default)]
    pub local_offset: Mat34,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    Json(String),
    UnsupportedVersion(u32),
    DuplicateArchetype,
    UnknownArchetype(String),
    DuplicateAnchor { archetype: String, anchor: String },
    Entity(EntityError),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(f, "manifest JSON: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported manifest version {version}")
            }
            Self::DuplicateArchetype => write!(f, "manifest has duplicate archetype names"),
            Self::UnknownArchetype(name) => {
                write!(f, "manifest references unknown archetype `{name}`")
            }
            Self::DuplicateAnchor { archetype, anchor } => {
                write!(f, "archetype `{archetype}` repeats anchor `{anchor}`")
            }
            Self::Entity(error) => write!(f, "entity registry: {error}"),
        }
    }
}

impl std::error::Error for ManifestError {}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str =
        include_str!("../../../tests/fixtures/world/openrage_runtime_manifest.json");

    #[test]
    fn manifest_builds_vehicle_and_fragment_attachment_contracts() {
        let manifest = RuntimeManifest::from_json_str(FIXTURE).expect("manifest");
        let store = manifest.build_entity_store().expect("store");
        let points = &store
            .archetype("or_vehicle")
            .expect("vehicle")
            .attachment_points;
        assert!(points.contains("seat_driver"));
        assert!(points.contains("door_lf"));
        assert!(points.contains("wheel_lf"));
    }

    #[test]
    fn manifest_rejects_unknown_layout_owner() {
        let invalid = r#"{"version":1,"name":"bad","archetypes":[],"vehicle_layouts":[{"archetype_name":"missing"}]}"#;
        assert!(matches!(
            RuntimeManifest::from_json_str(invalid),
            Err(ManifestError::UnknownArchetype(_))
        ));
    }
}
