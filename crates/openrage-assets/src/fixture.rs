// No commercial assets were harmed. The cube had no representation.
//! Independently generated OpenRage fixture scenes for CI (no game assets).
//!
//! Shipped demos use [`Mesh::complex_prop_assembly`] — never quads/cubes.

use crate::material::Material;
use crate::mesh::Mesh;
use crate::texture::TextureImage;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureScene {
    pub name: String,
    pub mesh: Mesh,
    pub materials: Vec<Material>,
    pub textures: Vec<TextureImage>,
    pub orkb_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureAsset {
    pub magic: String,
    pub version: u32,
    pub scene: FixtureScene,
}

impl FixtureAsset {
    pub const MAGIC: &'static str = "ORASSET1";

    /// Default CI / viewer fixture: multi-submesh curved prop (not simple geometry).
    pub fn demo_complex_prop() -> Self {
        let tex_a = TextureImage::checker("prop_albedo", 64);
        let tex_b = TextureImage::checker("knob_albedo", 32);
        let mut mat_ring = Material::default();
        mat_ring.name = "ring_ribbon".into();
        mat_ring.diffuse_texture = Some(tex_a.name.clone());
        let mut mat_knob = Material::default();
        mat_knob.name = "knob".into();
        mat_knob.diffuse_texture = Some(tex_b.name.clone());
        let mesh = Mesh::complex_prop_assembly();
        mesh.assert_not_simple_geometry();
        Self {
            magic: Self::MAGIC.into(),
            version: 1,
            scene: FixtureScene {
                name: "demo_complex_prop".into(),
                mesh,
                materials: vec![mat_ring, mat_knob],
                textures: vec![tex_a, tex_b],
                orkb_ids: vec![
                    "norm.mesh".into(),
                    "norm.texture".into(),
                    "norm.material".into(),
                    "sys.render".into(),
                ],
            },
        }
    }

    /// Alias for older call sites — same as [`Self::demo_complex_prop`].
    pub fn demo_textured_quad() -> Self {
        Self::demo_complex_prop()
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(text: &str) -> Result<Self> {
        let a: Self = serde_json::from_str(text)?;
        if a.magic != Self::MAGIC {
            return Err(crate::AssetError::Message(format!(
                "bad fixture magic {}",
                a.magic
            )));
        }
        for t in &a.scene.textures {
            t.validate()?;
        }
        a.scene.mesh.assert_not_simple_geometry();
        Ok(a)
    }

    pub fn write_path(&self, path: impl AsRef<Path>) -> Result<()> {
        self.scene.mesh.assert_not_simple_geometry();
        std::fs::write(path, self.to_json()?)?;
        Ok(())
    }

    pub fn read_path(path: impl AsRef<Path>) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::from_json(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_complex_demo() {
        let a = FixtureAsset::demo_complex_prop();
        assert!(!a.scene.mesh.is_simple_geometry());
        let j = a.to_json().unwrap();
        let b = FixtureAsset::from_json(&j).unwrap();
        assert!(b.scene.mesh.indices.len() / 3 > 400);
        assert_eq!(b.scene.textures.len(), 2);
        assert!(b.scene.mesh.submeshes.len() >= 3);
    }
}
