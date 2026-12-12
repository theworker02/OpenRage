//! wgpu renderer — ORKB `sys.render`.
//!
//! Independent shaders; no Rockstar visual-parity claim.

#![forbid(unsafe_code)]

mod camera;
mod gpu;
mod pass;
mod skin;

pub use camera::{Camera, CameraMode};
pub use gpu::{OverlayVertex, RenderError, Renderer, RendererStats};
pub use pass::DrawMode;
pub use skin::{apply_skinned_vertices, GpuSkinInput, GpuSkinner, SkinnedVertices};
