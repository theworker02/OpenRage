// The town has artificial intelligence. The zoning board remains on the waiting list.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! AI / scenario host — public knowledge is limited; see knowledge map.

#![forbid(unsafe_code)]

pub mod locomotion;
pub mod task;

pub use locomotion::{
    band_of, thresholds as locomotion_thresholds, LocomotionSystem, MoveBlendBand, PedLocomotion,
};
pub use task::{
    ActiveTask, PedId, ScriptTaskStatus, SequenceId, TaskError, TaskKind, TaskScheduler, TaskSpec,
    TaskStep, TimedTask,
};

#[derive(Debug, Default)]
pub struct AiSystem {
    pub ticks: u64,
    pub tasks: TaskScheduler,
    pub locomotion: LocomotionSystem,
}

impl AiSystem {
    pub fn tick(&mut self, dt: f32) {
        self.ticks += 1;
        self.tasks.tick((dt.max(0.0) * 1000.0).round() as u32);
        self.locomotion.tick(dt.max(0.0));
    }
}
