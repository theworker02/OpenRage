// Some assembly required. The next of kin were not amused.
//! Normalized character assembly — ORKB `norm.character`.
//!
//! Composes already-parsed drawable / skeleton / texture resources.
//! Does not invent YMT layouts or skinning streams.

use crate::drawable::ParsedDrawable;
use crate::mesh::Mesh;
use crate::skeleton::ParsedSkeleton;
use crate::texture::TextureImage;
use crate::ydd::DrawableDictionaryAsset;
use crate::yft::FragmentAsset;
use crate::ytd::TextureDictionaryAsset;

#[derive(Debug, Clone)]
pub struct CharacterComponent {
    pub name: String,
    pub drawable: ParsedDrawable,
}

#[derive(Debug, Clone)]
pub struct AssembledCharacter {
    pub name: String,
    pub skeleton: Option<ParsedSkeleton>,
    pub components: Vec<CharacterComponent>,
    pub textures: Vec<TextureImage>,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
    /// Skinning not implemented — always true until weight decode exists.
    pub skinning_unsupported: bool,
}

impl AssembledCharacter {
    pub fn from_ydd(
        name: &str,
        dict: &DrawableDictionaryAsset,
        textures: Option<&TextureDictionaryAsset>,
    ) -> Self {
        let mut diagnostics = dict.diagnostics.clone();
        let mut skeleton = None;
        let mut components = Vec::new();
        for (i, e) in dict.entries.iter().enumerate() {
            if skeleton.is_none() {
                if let Some(sk) = &e.drawable.skeleton {
                    skeleton = Some(sk.clone());
                }
            }
            components.push(CharacterComponent {
                name: if e.name.is_empty() {
                    format!("component_{i}")
                } else {
                    e.name.clone()
                },
                drawable: e.drawable.clone(),
            });
        }
        let textures = textures
            .map(|t| t.textures.clone())
            .unwrap_or_default();
        if skeleton.is_none() {
            diagnostics.push("character: no skeleton on YDD drawables".into());
        }
        Self {
            name: name.into(),
            skeleton,
            components,
            textures,
            orkb_ids: vec![
                "norm.character".into(),
                "fmt.ydd.legacy.gta5".into(),
                "fmt.skeleton.gta5".into(),
            ],
            diagnostics,
            skinning_unsupported: true,
        }
    }

    pub fn from_fragment(name: &str, frag: &FragmentAsset) -> Self {
        let mut diagnostics = frag.diagnostics.clone();
        let skeleton = frag
            .drawable
            .as_ref()
            .and_then(|d| d.skeleton.clone());
        let mut components = Vec::new();
        if let Some(d) = &frag.drawable {
            components.push(CharacterComponent {
                name: d.name.clone(),
                drawable: d.clone(),
            });
        }
        for (i, d) in frag.extra_drawables.iter().enumerate() {
            components.push(CharacterComponent {
                name: if d.name.is_empty() {
                    format!("extra_{i}")
                } else {
                    d.name.clone()
                },
                drawable: d.clone(),
            });
        }
        if skeleton.is_none() {
            diagnostics.push("character: fragment drawable has no skeleton".into());
        }
        Self {
            name: name.into(),
            skeleton,
            components,
            textures: Vec::new(),
            orkb_ids: vec![
                "norm.character".into(),
                "fmt.yft.legacy.gta5".into(),
                "fmt.skeleton.gta5".into(),
            ],
            diagnostics,
            skinning_unsupported: true,
        }
    }

    pub fn primary_mesh(&self) -> Option<Mesh> {
        self.components
            .first()
            .and_then(|c| c.drawable.merged_mesh())
    }
}
