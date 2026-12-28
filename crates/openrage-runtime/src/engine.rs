// The city gets one tick at a time. The mayor campaigned on two.
use crate::cinematic::{
    CinematicCollisionProbe, CinematicContext, CinematicDirector, CinematicFrame, CinematicTarget,
};
use crate::host::InputSnapshot;
use crate::live_edit::{
    LiveEditChangeSet, LiveEditHistory, LiveEditPreset, LiveEditRegistry, TuneError, TuneProperty,
    TuneRule, TuneValue,
};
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
    pub wanted: crate::WantedSystem,
    pub traffic: crate::TrafficSystem,
    pub(crate) incidents: crate::incident::Incidents,
    pub cinematic: CinematicDirector,
    pub audio: AudioSystem,
    pub live_edit: LiveEditRegistry,
    pub live_edit_history: LiveEditHistory,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Self {
        let mut render = RenderHost::default();
        render.enabled = config.enable_render;
        let mut audio = AudioSystem::default();
        audio.enabled = config.enable_audio;
        let mut live_edit = LiveEditRegistry::default();
        register_default_tuning(&mut live_edit);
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
            wanted: crate::WantedSystem::default(),
            traffic: Default::default(),
            incidents: Default::default(),
            cinematic: CinematicDirector::default(),
            audio,
            live_edit,
            live_edit_history: LiveEditHistory::default(),
        }
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Validated local inspector entrypoint. Only named, registered properties can
    /// alter runtime state; arbitrary memory or file edits are never exposed.
    pub fn apply_live_edit(
        &mut self,
        id: &str,
        value: TuneValue,
    ) -> std::result::Result<(), TuneError> {
        self.live_edit.set(id, value.clone())?;
        match (id, value) {
            ("weather.time-scale", TuneValue::Float(value)) => self.weather.time_scale = value,
            ("weather.transition-rate", TuneValue::Float(value)) => {
                self.weather.transition_rate = value
            }
            ("cinematic.idle-seconds", TuneValue::Float(value)) => {
                self.cinematic.config.idle_seconds = value
            }
            ("cinematic.input-deadzone", TuneValue::Float(value)) => {
                self.cinematic.config.input_deadzone = value
            }
            ("physics.character-invulnerable", TuneValue::Bool(value)) => {
                self.physics.set_character_invulnerable(value)
            }
            ("debug.show-collision", TuneValue::Bool(value)) => {
                let mut overlays = self.live_edit.snapshot().overlays;
                overlays.show_collision = value;
                self.live_edit.set_overlays(overlays);
            }
            ("debug.show-streaming", TuneValue::Bool(value)) => {
                let mut overlays = self.live_edit.snapshot().overlays;
                overlays.show_streaming = value;
                self.live_edit.set_overlays(overlays);
            }
            ("debug.show-entities", TuneValue::Bool(value)) => {
                let mut overlays = self.live_edit.snapshot().overlays;
                overlays.show_entities = value;
                self.live_edit.set_overlays(overlays);
            }
            _ => {}
        }
        Ok(())
    }

    /// Validates all requested edits before applying any runtime change.
    pub fn apply_live_edit_batch(
        &mut self,
        edits: &[(String, TuneValue)],
    ) -> std::result::Result<(), TuneError> {
        for (id, value) in edits {
            self.live_edit.validate_change(id, value)?;
        }
        for (id, value) in edits {
            self.apply_live_edit(id, value.clone())?;
        }
        Ok(())
    }

    pub fn apply_live_edit_preset(
        &mut self,
        preset: &LiveEditPreset,
    ) -> std::result::Result<(), TuneError> {
        self.live_edit.validate_preset(preset)?;
        let edits: Vec<_> = preset
            .values
            .iter()
            .map(|(id, value)| (id.clone(), value.clone()))
            .collect();
        self.apply_live_edit_batch(&edits)?;
        self.live_edit.set_overlays(preset.overlays);
        Ok(())
    }

    pub fn apply_live_edit_batch_recorded(
        &mut self,
        label: impl Into<String>,
        edits: &[(String, TuneValue)],
    ) -> std::result::Result<(), TuneError> {
        let before = edits
            .iter()
            .map(|(id, _)| {
                self.live_edit
                    .value(id)
                    .cloned()
                    .map(|value| (id.clone(), value))
                    .ok_or_else(|| TuneError::Unknown(id.clone()))
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.apply_live_edit_batch(edits)?;
        self.live_edit_history.record(LiveEditChangeSet {
            label: label.into(),
            before,
            after: edits.to_vec(),
        });
        Ok(())
    }

    pub fn undo_live_edit(&mut self) -> std::result::Result<bool, TuneError> {
        let Some(change) = self.live_edit_history.take_undo() else {
            return Ok(false);
        };
        self.apply_live_edit_batch(&change.before)?;
        Ok(true)
    }

    pub fn redo_live_edit(&mut self) -> std::result::Result<bool, TuneError> {
        let Some(change) = self.live_edit_history.take_redo() else {
            return Ok(false);
        };
        self.apply_live_edit_batch(&change.after)?;
        Ok(true)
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
        let player = (self.physics.mode == openrage_physics::ControlMode::Driving)
            .then_some(self.physics.vehicle);
        let tick = self.traffic.simulation_ticks();
        self.traffic.tick_with_player(dt, player);
        if tick != self.traffic.simulation_ticks() {
            if let Some(driver) = self
                .traffic
                .controlled_vehicle()
                .and_then(|id| self.traffic.driver(id))
            {
                self.physics.vehicle = driver.body;
            }
        }
        self.animation.tick(dt);
        self.weather.tick(dt);
        self.wanted.tick(dt);
        self.traffic.sync_dispatch(&mut self.wanted);
        self.tick_incidents(dt);
        self.ai.tick(dt);
        self.audio.tick(dt);
        self.render.tick(dt);
    }

    /// Advances the original OpenRage cinematic policy through the same engine
    /// boundary used by standalone and embedded hosts. The caller retains
    /// ownership of input sampling, collision queries, rendering, HUD drawing,
    /// and any decision to consume the returned auto-cruise intent.
    pub fn tick_cinematic<P: CinematicCollisionProbe>(
        &mut self,
        dt: f32,
        input: InputSnapshot,
        context: CinematicContext,
        target: CinematicTarget,
        probe: &P,
    ) -> CinematicFrame {
        self.cinematic.tick(dt, input, context, target, probe)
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

fn register_default_tuning(registry: &mut LiveEditRegistry) {
    for property in [
        TuneProperty {
            id: "weather.time-scale".into(),
            group: "weather".into(),
            label: "Game hours per real second".into(),
            value: TuneValue::Float(1.0 / 60.0),
            rule: TuneRule::Float {
                min: 0.0,
                max: 24.0,
            },
            live_safe: true,
        },
        TuneProperty {
            id: "cinematic.idle-seconds".into(),
            group: "cinematic".into(),
            label: "Idle cinematic threshold".into(),
            value: TuneValue::Float(30.0),
            rule: TuneRule::Float {
                min: 1.0,
                max: 600.0,
            },
            live_safe: true,
        },
        TuneProperty {
            id: "cinematic.input-deadzone".into(),
            group: "cinematic".into(),
            label: "Input deadzone".into(),
            value: TuneValue::Float(0.15),
            rule: TuneRule::Float { min: 0.0, max: 1.0 },
            live_safe: true,
        },
        TuneProperty {
            id: "debug.show-streaming".into(),
            group: "debug".into(),
            label: "Show streaming overlay".into(),
            value: TuneValue::Bool(false),
            rule: TuneRule::Bool,
            live_safe: true,
        },
        TuneProperty {
            id: "debug.show-entities".into(),
            group: "debug".into(),
            label: "Show entity overlay".into(),
            value: TuneValue::Bool(false),
            rule: TuneRule::Bool,
            live_safe: true,
        },
        TuneProperty {
            id: "weather.transition-rate".into(),
            group: "weather".into(),
            label: "Weather blend rate".into(),
            value: TuneValue::Float(0.05),
            rule: TuneRule::Float {
                min: 0.0,
                max: 10.0,
            },
            live_safe: true,
        },
        TuneProperty {
            id: "physics.character-invulnerable".into(),
            group: "physics".into(),
            label: "Character invulnerable".into(),
            value: TuneValue::Bool(false),
            rule: TuneRule::Bool,
            live_safe: true,
        },
        TuneProperty {
            id: "debug.show-collision".into(),
            group: "debug".into(),
            label: "Show collision overlay".into(),
            value: TuneValue::Bool(false),
            rule: TuneRule::Bool,
            live_safe: true,
        },
    ] {
        registry
            .register(property)
            .expect("built-in tuning schema is valid");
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

    #[test]
    fn registered_live_edit_updates_real_runtime_state() {
        let mut engine = Engine::new(EngineConfig::default());
        engine
            .apply_live_edit("weather.time-scale", TuneValue::Float(2.0))
            .unwrap();
        engine
            .apply_live_edit("physics.character-invulnerable", TuneValue::Bool(true))
            .unwrap();
        assert_eq!(engine.weather.time_scale, 2.0);
        assert_eq!(engine.physics.character_response.health, 100.0);
    }

    #[test]
    fn batch_validation_prevents_partial_engine_mutation() {
        let mut engine = Engine::new(EngineConfig::default());
        let edits = [
            ("weather.time-scale".into(), TuneValue::Float(2.0)),
            ("weather.transition-rate".into(), TuneValue::Float(50.0)),
        ];
        assert!(engine.apply_live_edit_batch(&edits).is_err());
        assert_eq!(engine.weather.time_scale, 1.0 / 60.0);
    }

    #[test]
    fn preset_applies_as_one_validated_runtime_transaction() {
        let mut engine = Engine::new(EngineConfig::default());
        let mut preset = engine.live_edit.preset("fast-clock");
        preset
            .values
            .insert("weather.time-scale".into(), TuneValue::Float(3.0));
        engine.apply_live_edit_preset(&preset).unwrap();
        assert_eq!(engine.weather.time_scale, 3.0);
    }

    #[test]
    fn recorded_edits_undo_and_redo_real_runtime_state() {
        let mut engine = Engine::new(EngineConfig::default());
        let edits = [("weather.time-scale".into(), TuneValue::Float(3.0))];
        engine
            .apply_live_edit_batch_recorded("fast", &edits)
            .unwrap();
        engine.undo_live_edit().unwrap();
        assert_eq!(engine.weather.time_scale, 1.0 / 60.0);
        engine.redo_live_edit().unwrap();
        assert_eq!(engine.weather.time_scale, 3.0);
    }

    #[test]
    fn live_edit_updates_cinematic_policy() {
        let mut engine = Engine::new(EngineConfig::default());
        engine
            .apply_live_edit("cinematic.idle-seconds", TuneValue::Float(12.0))
            .unwrap();
        assert_eq!(engine.cinematic.config.idle_seconds, 12.0);
    }

    #[test]
    fn engine_exposes_cinematic_tick_without_host_coupling() {
        struct Clear;
        impl CinematicCollisionProbe for Clear {
            fn sweep_camera(
                &self,
                _: openrage_core::Vec3,
                to: openrage_core::Vec3,
                _: f32,
            ) -> openrage_core::Vec3 {
                to
            }
            fn has_line_of_sight(&self, _: openrage_core::Vec3, _: openrage_core::Vec3) -> bool {
                true
            }
        }

        let mut engine = Engine::new(EngineConfig::default());
        engine
            .apply_live_edit("cinematic.idle-seconds", TuneValue::Float(1.0))
            .unwrap();
        let target = CinematicTarget {
            anchor: openrage_core::Vec3::ZERO,
            velocity: openrage_core::Vec3::ZERO,
            forward: openrage_core::Vec3::new(0.0, 1.0, 0.0),
        };
        let mut frame = engine.tick_cinematic(
            0.25,
            InputSnapshot::default(),
            CinematicContext::default(),
            target,
            &Clear,
        );
        for _ in 0..3 {
            frame = engine.tick_cinematic(
                0.25,
                InputSnapshot::default(),
                CinematicContext::default(),
                target,
                &Clear,
            );
        }
        assert_eq!(frame.state, crate::cinematic::CinematicState::IdleCinematic);
        assert!(frame.shot.is_some());
    }
}
