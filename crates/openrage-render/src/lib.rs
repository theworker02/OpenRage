// Every frame is a group project with a sixteen millisecond deadline.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! wgpu renderer — ORKB `sys.render`.
//!
//! Independent shaders; no Rockstar visual-parity claim.

#![forbid(unsafe_code)]

mod atmosphere;
mod camera;
mod gpu;
mod pass;
mod shadow;
mod skin;

pub use atmosphere::{AtmosphereError, AtmosphereFrame, AtmosphereProfile, AtmosphereTarget};
pub use camera::{Camera, CameraMode};
pub use gpu::{OverlayVertex, RenderError, Renderer, RendererStats};
pub use pass::DrawMode;
pub use skin::{GpuSkinInput, GpuSkinner, SkinnedVertices, apply_skinned_vertices};
