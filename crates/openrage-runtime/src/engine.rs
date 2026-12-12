use crate::weather::WeatherSystem;
use openrage_ai::AiSystem;
use openrage_ai::{MoveBlendBand, PedId};
use openrage_animation::AnimationSystem;
use openrage_animation::LocomotionState;
use openrage_audio::AudioSystem;
use openrage_physics::PhysicsSystem;
use openrage_rpf::RpfArchive;
use openrage_script::ScriptSystem;
use openrage_streaming::StreamingSystem;
use openrage_vfs::VirtualFs;
use openrage_world::WorldSystem;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Vfs(#[from] openrage_vfs::VfsError),

    #[error(transparent)]
    Rpf(#[from] openrage_rpf::ArchiveError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, EngineError>;

#[derive(Debug, Clone, Default)]
pub struct EngineConfig {
    pub enable_render: bool,
    pub enable_audio: bool,
}

/// Lightweight render tick host (GPU work lives in `openrage-render` / viewer).
#[derive(Debug, Default)]
pub struct RenderHost {
    pub enabled: bool,
    pub ticks: u64,
}

impl RenderHost {
    pub fn tick(&mut self, _dt: f32) {
        if self.enabled {
            self.ticks += 1;
        }
    }
}

#[derive(Debug)]
pub struct Engine {
    config: EngineConfig,
    pub vfs: VirtualFs,
    pub streaming: StreamingSystem,
    pub world: WorldSystem,
    pub physics: PhysicsSystem,
    pub animation: AnimationSystem,
    pub render: RenderHost,
    pub scripts: ScriptSystem,
    pub ai: AiSystem,
    pub weather: WeatherSystem,
    pub audio: AudioSystem,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Self {
        let mut render = RenderHost::default();
        render.enabled = config.enable_render;
        let mut audio = AudioSystem::default();
        audio.enabled = config.enable_audio;
        Self {
            config,
            vfs: VirtualFs::new(),
            streaming: StreamingSystem::default(),
            world: WorldSystem::default(),
            physics: PhysicsSystem::default(),
            animation: AnimationSystem::default(),
            render,
            scripts: ScriptSystem::default(),
            ai: AiSystem::default(),
            weather: WeatherSystem::default(),
            audio,
        }
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn mount_archive(&mut self, name: &str, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let header = RpfArchive::peek_header(path)?;
        self.vfs.mount_rpf(name, path)?;
        self.streaming.register_package(header.entry_count as usize);
        Ok(())
    }

    pub fn tick(&mut self, dt: f32) {
        self.tick_scripts(dt);
        self.tick_gameplay(dt);
    }

    /// Runs script-owned work only. The script host cannot directly own renderer,
    /// audio, streaming, or simulation state; it can request typed host actions.
    pub fn tick_scripts(&mut self, dt: f32) {
        self.scripts.tick(dt);
    }

    /// Runs game-owned systems only. Keeping this separate makes frame orchestration
    /// explicit and lets alternate frontends drive scripts at a controlled cadence.
    pub fn tick_gameplay(&mut self, dt: f32) {
        self.streaming.tick(dt);
        self.world.tick(dt);
        self.physics.tick(dt);
        self.animation.tick(dt);
        self.weather.tick(dt);
        self.ai.tick(dt);
        self.audio.tick(dt);
        self.render.tick(dt);
    }

    /// Maps a simulated ped's MBR band into the single presentation locomotion
    /// state owned by the animation host. Multi-ped clip binding remains future work.
    pub fn sync_locomotion_animation(&mut self, ped: PedId, dt: f32) {
        let state = match self.ai.locomotion.band(ped) {
            MoveBlendBand::Still => LocomotionState::Idle,
            MoveBlendBand::Walking => LocomotionState::Walk,
            MoveBlendBand::Running => LocomotionState::Run,
            MoveBlendBand::Sprinting => LocomotionState::Sprint,
        };
        self.animation.tick_locomotion(dt, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_and_script_ticks_can_be_scheduled_separately() {
        let mut engine = Engine::new(EngineConfig::default());
        engine.tick_scripts(1.0 / 60.0);
        assert_eq!(engine.scripts.ticks, 1);
        assert_eq!(engine.ai.ticks, 0);

        engine.tick_gameplay(1.0 / 60.0);
        assert_eq!(engine.scripts.ticks, 1);
        assert_eq!(engine.ai.ticks, 1);
    }
}
