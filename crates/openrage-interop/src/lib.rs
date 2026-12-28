// The witness protection program for assets changing formats.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Engine interchange — ORKB `interop.gltf`.
//!
//! Exports OpenRage normalized assets to **glTF 2.0 binary (`.glb`)**, the format
//! Unreal Engine, Unity, and Blender all import natively. This is not a native
//! Unreal/Unity plugin and not a full RAGE runtime; it is the documented bridge.
//!
//! Axis: when [`GltfExportOptions::y_up`] is true (default), a root node rotates
//! Z-up Rage/OpenRage space into glTF's Y-up convention.

#![forbid(unsafe_code)]

mod error;
mod gltf;

pub use error::{InteropError, Result};
pub use gltf::{export_glb, write_glb, GltfExportOptions, GltfExportRequest};
