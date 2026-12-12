//! OpenRage runtime — independent clean-room engine host.
//!
//! Composes subsystem crates. See `docs/ROADMAP.md` and `research/`.

#![forbid(unsafe_code)]

pub mod engine;
pub mod weather;

pub use engine::{Engine, EngineConfig, EngineError};
pub use weather::{WeatherKind, WeatherSystem};
