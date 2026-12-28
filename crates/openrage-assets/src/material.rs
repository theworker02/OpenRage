// The gold finish is convincing right up until the pawn shop.
//! Normalized materials — ORKB `norm.material`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub diffuse_texture: Option<String>,
    pub normal_texture: Option<String>,
    pub emissive: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub alpha_cutoff: Option<f32>,
    pub transparent: bool,
    /// Rage shader parameter names retained as metadata (not evaluated).
    pub shader_params: Vec<(String, String)>,
    pub orkb_ids: Vec<String>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "default".into(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            diffuse_texture: None,
            normal_texture: None,
            emissive: [0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 0.8,
            alpha_cutoff: None,
            transparent: false,
            shader_params: Vec::new(),
            orkb_ids: vec!["norm.material".into()],
        }
    }
}
