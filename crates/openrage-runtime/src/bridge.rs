// Two hosts claimed the same transform. Custody is decided per frame.
//! Explicit frame coordinator for standalone and embedded hosts.

use crate::Engine;
use crate::host::{HostEntityId, InputSnapshot, InputSource, TransformProvider, TransformSink};
use openrage_world::EntityId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeMode {
    Standalone,
    Embedded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformAuthority {
    /// Core simulation writes transforms to the host after fixed simulation steps.
    Core,
    /// Host transforms are read before simulation; the core does not write them back.
    Host,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTiming {
    pub fixed_dt: f32,
    pub frame_dt: f32,
    pub max_substeps: u32,
}

impl Default for FrameTiming {
    fn default() -> Self {
        Self {
            fixed_dt: 1.0 / 60.0,
            frame_dt: 1.0 / 60.0,
            max_substeps: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityBinding {
    pub core: EntityId,
    pub host: HostEntityId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameReport {
    pub fixed_steps: u32,
    pub input: InputSnapshot,
}

#[derive(Debug)]
pub struct BridgeSession {
    pub mode: RuntimeMode,
    pub authority: TransformAuthority,
    bindings: Vec<EntityBinding>,
    accumulator: f32,
}

impl BridgeSession {
    pub fn new(mode: RuntimeMode, authority: TransformAuthority) -> Self {
        Self {
            mode,
            authority,
            bindings: Vec::new(),
            accumulator: 0.0,
        }
    }

    pub fn bind_entity(&mut self, core: EntityId, host: HostEntityId) {
        if let Some(binding) = self
            .bindings
            .iter_mut()
            .find(|binding| binding.core == core)
        {
            binding.host = host;
        } else {
            self.bindings.push(EntityBinding { core, host });
        }
    }

    pub fn bindings(&self) -> &[EntityBinding] {
        &self.bindings
    }

    /// Runs one visible frame. Scripts advance once per frame; game systems advance
    /// in explicit bounded fixed steps. No background tick or global host state exists.
    pub fn run_frame<H>(
        &mut self,
        engine: &mut Engine,
        host: &mut H,
        timing: FrameTiming,
    ) -> FrameReport
    where
        H: TransformProvider + TransformSink + InputSource,
    {
        let frame_dt = finite_nonnegative(timing.frame_dt).min(0.25);
        let fixed_dt = finite_nonnegative(timing.fixed_dt).max(0.000_1);
        let input = host.sample_input();
        if self.authority == TransformAuthority::Host {
            self.pull_transforms(engine, host);
        }
        engine.tick_scripts(frame_dt);
        self.accumulator =
            (self.accumulator + frame_dt).min(fixed_dt * timing.max_substeps.max(1) as f32);
        let mut fixed_steps = 0;
        while self.accumulator >= fixed_dt && fixed_steps < timing.max_substeps {
            engine.tick_gameplay(fixed_dt);
            self.accumulator -= fixed_dt;
            fixed_steps += 1;
        }
        if self.authority == TransformAuthority::Core {
            self.push_transforms(engine, host);
        }
        FrameReport { fixed_steps, input }
    }

    fn pull_transforms<H: TransformProvider>(&self, engine: &mut Engine, host: &H) {
        for binding in &self.bindings {
            if let (Some(transform), Some(entity)) = (
                host.read_transform(binding.host),
                engine.world.live_entities.entity_mut(binding.core),
            ) {
                entity.transform = transform;
            }
        }
    }

    fn push_transforms<H: TransformSink>(&self, engine: &Engine, host: &mut H) {
        for binding in &self.bindings {
            if let Some(entity) = engine.world.live_entities.entity(binding.core) {
                host.write_transform(binding.host, entity.transform);
            }
        }
    }
}

fn finite_nonnegative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EngineConfig, host::InputSnapshot};
    use openrage_core::Mat34;
    use openrage_world::{AssetType, RuntimeArchetype};
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct FakeHost {
        transforms: BTreeMap<HostEntityId, Mat34>,
    }
    impl TransformProvider for FakeHost {
        fn read_transform(&self, id: HostEntityId) -> Option<Mat34> {
            self.transforms.get(&id).copied()
        }
    }
    impl TransformSink for FakeHost {
        fn write_transform(&mut self, id: HostEntityId, transform: Mat34) {
            self.transforms.insert(id, transform);
        }
    }
    impl InputSource for FakeHost {
        fn sample_input(&self) -> InputSnapshot {
            InputSnapshot {
                move_x: 1.0,
                ..Default::default()
            }
        }
    }

    fn engine_with_entity() -> (Engine, EntityId) {
        let mut engine = Engine::new(EngineConfig::default());
        engine
            .world
            .live_entities
            .register_archetype(RuntimeArchetype::new("actor", AssetType::Drawable))
            .expect("archetype");
        let id = engine
            .world
            .live_entities
            .spawn("actor", Mat34::identity())
            .expect("entity");
        (engine, id)
    }

    #[test]
    fn core_authority_pushes_transforms_with_bounded_fixed_steps() {
        let (mut engine, entity) = engine_with_entity();
        let mut host = FakeHost::default();
        let mut bridge = BridgeSession::new(RuntimeMode::Embedded, TransformAuthority::Core);
        bridge.bind_entity(entity, HostEntityId(9));
        let report = bridge.run_frame(
            &mut engine,
            &mut host,
            FrameTiming {
                fixed_dt: 0.1,
                frame_dt: 0.25,
                max_substeps: 2,
            },
        );
        assert_eq!(report.fixed_steps, 2);
        assert_eq!(report.input.move_x, 1.0);
        assert_eq!(
            host.read_transform(HostEntityId(9)),
            Some(Mat34::identity())
        );
    }

    #[test]
    fn host_authority_pulls_without_overwriting_host_transform() {
        let (mut engine, entity) = engine_with_entity();
        let mut host = FakeHost::default();
        let host_id = HostEntityId(4);
        let transform = Mat34 {
            rows: [
                [1.0, 0.0, 0.0, 3.0],
                [0.0, 1.0, 0.0, 2.0],
                [0.0, 0.0, 1.0, 1.0],
            ],
        };
        host.write_transform(host_id, transform);
        let mut bridge = BridgeSession::new(RuntimeMode::Embedded, TransformAuthority::Host);
        bridge.bind_entity(entity, host_id);
        bridge.run_frame(&mut engine, &mut host, FrameTiming::default());
        assert_eq!(
            engine
                .world
                .live_entities
                .entity(entity)
                .expect("entity")
                .transform,
            transform
        );
    }
}
