// The city arrived in a box. Someone shook it.
//! Narrow bridge from the evidence-backed YFT parser to original runtime bindings.
//!
//! The asset parser owns YFT offsets and resource decoding. This adapter deliberately
//! exports only child bone tags and transforms already decoded by that parser.

use crate::{FragmentBinding, FragmentBone};
use openrage_assets::{AssetError, FragmentAsset};

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedFragmentBinding {
    pub binding: FragmentBinding,
    pub source_orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
}

/// Build an OpenRage attachment contract from a supported legacy YFT fragment.
///
/// Names are deterministic OpenRage names derived from documented numeric bone tags;
/// they are not claimed to be original skeleton bone names.
pub fn import_yft_fragment(
    archetype_name: impl Into<String>,
    bytes: &[u8],
) -> Result<ImportedFragmentBinding, AssetError> {
    let fragment = FragmentAsset::from_bytes("import.yft", bytes)?;
    let bones = fragment
        .physics_children
        .iter()
        .map(|child| FragmentBone {
            name: format!("bone_tag_{}", child.bone_tag),
            local_offset: {
                let [x, y, z] = child.transform.translation();
                openrage_math::Mat34 {
                    rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]],
                }
            },
        })
        .collect();

    Ok(ImportedFragmentBinding {
        binding: FragmentBinding {
            archetype_name: archetype_name.into(),
            fragment_ref: fragment.name,
            bones,
        },
        source_orkb_ids: fragment.orkb_ids,
        diagnostics: fragment.diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_synthetic_yft_children_to_explicit_runtime_anchors() {
        let bytes = FragmentAsset::build_synthetic_fixture().expect("fixture");
        let imported = import_yft_fragment("or_vehicle", &bytes).expect("import");
        assert_eq!(imported.binding.archetype_name, "or_vehicle");
        assert_eq!(imported.binding.bones[0].name, "bone_tag_27922");
        assert!(
            imported
                .source_orkb_ids
                .iter()
                .any(|id| id == "fmt.yft.legacy.gta5")
        );
    }
}
