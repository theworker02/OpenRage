//! Shared primitives for the OpenRage clean-room Rage-compatible stack.

#![forbid(unsafe_code)]

pub mod error;
pub mod hash;
pub mod io;

pub use error::{Error, Result};
pub use hash::{jenkins, jenkins_lowercase};
pub use io::BinaryReader;
pub use openrage_math::{Mat34, Vec3, Vec4};
