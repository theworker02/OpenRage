// The host provides the body. We provide the questionable decisions.
//! Host/platform contracts for standalone and embedded OpenRage execution.
//!
//! These contracts use only OpenRage core types. They intentionally contain no
//! window, GPU, Unity, Unreal, or operating-system dependency.

use openrage_core::{Mat34, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HostEntityId(pub u64);

pub trait TransformProvider {
    fn read_transform(&self, entity: HostEntityId) -> Option<Mat34>;
}

pub trait TransformSink {
    fn write_transform(&mut self, entity: HostEntityId, transform: Mat34);
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshCommand {
    pub entity: HostEntityId,
    pub mesh_key: String,
    pub transform: Mat34,
}

pub trait MeshSink {
    fn submit_mesh(&mut self, command: MeshCommand);
}

#[derive(Debug, Clone, PartialEq)]
pub struct LightCommand {
    pub entity: HostEntityId,
    pub anchor: String,
    pub color: [f32; 3],
    pub intensity: f32,
}

pub trait LightSink {
    fn submit_light(&mut self, command: LightCommand);
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioCommand {
    pub entity: HostEntityId,
    pub source_group: String,
    pub gain: f32,
    pub pitch: f32,
    pub position: Vec3,
}

pub trait AudioBackend {
    fn submit_audio(&mut self, command: AudioCommand);
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputSnapshot {
    pub move_x: f32,
    pub move_y: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub action_primary: bool,
    pub action_secondary: bool,
}

pub trait InputSource {
    fn sample_input(&self) -> InputSnapshot;
}

pub trait FileSystem {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, String>;
}
