// Even the dead have a backlog. At least theirs stops growing.
//! Script task scheduler — ORKB `beh.task-scheduler`.
//!
//! **OpenRAGE design.** The engine's task tree, priorities and per-task logic are not public.
//! This scheduler reproduces only the script-visible contracts in
//! `research/specifications/task-system.md`:
//! - `GET_SCRIPT_TASK_STATUS` codes 0/1/2/3/7, including the `SCRIPT_TASK_ANY` and
//!   `SCRIPT_TASK_INVALID` queries;
//! - the open → add → close → perform → clear sequence protocol, with perform refused while
//!   the sequence is open and sequence id 0 meaning failure;
//! - `GET_SEQUENCE_PROGRESS` as the index of the running step.
//!
//! Everything else (one script task slot per ped, one open sequence at a time, a fixed
//! sequence pool, one-tick start latency) is an OpenRAGE choice.

use openrage_core::hash::jenkins_lowercase;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PedId(pub u32);

/// Script task identifier: the joaat hash of a `SCRIPT_TASK_*` name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskKind(pub u32);

impl TaskKind {
    pub fn from_name(name: &str) -> Self {
        Self(jenkins_lowercase(name))
    }

    pub fn any() -> Self {
        Self::from_name("SCRIPT_TASK_ANY")
    }

    pub fn invalid() -> Self {
        Self::from_name("SCRIPT_TASK_INVALID")
    }

    pub fn perform_sequence() -> Self {
        Self::from_name("SCRIPT_TASK_PERFORM_SEQUENCE")
    }
}

/// `GET_SCRIPT_TASK_STATUS` return values. `Dormant` is documented, but what produces it
/// is not, so this scheduler never reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptTaskStatus {
    WaitingToStart,
    Performing,
    Dormant,
    Vacant,
    FinishedOrNotFound,
}

impl ScriptTaskStatus {
    pub fn code(self) -> i32 {
        match self {
            Self::WaitingToStart => 0,
            Self::Performing => 1,
            Self::Dormant => 2,
            Self::Vacant => 3,
            Self::FinishedOrNotFound => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStep {
    Running,
    Finished,
}

/// A running task instance.
pub trait ActiveTask: Send {
    fn update(&mut self, dt_ms: u32) -> TaskStep;
}

/// An immutable task description; sequences hold these and start a fresh instance per run.
pub trait TaskSpec: Send + Sync + fmt::Debug {
    fn kind(&self) -> TaskKind;
    fn start(&self) -> Box<dyn ActiveTask>;
}

/// A task that runs for a fixed time, or until cleared when `duration_ms` is `None`.
/// Used for `TASK_PAUSE` / `TASK_STAND_STILL`, whose signatures take a duration in ms. How
/// the engine treats negative durations is not documented, so `None` is the caller's choice.
#[derive(Debug, Clone)]
pub struct TimedTask {
    pub kind: TaskKind,
    pub duration_ms: Option<u32>,
}

impl TimedTask {
    pub fn pause(ms: u32) -> Self {
        Self { kind: TaskKind::from_name("SCRIPT_TASK_PAUSE"), duration_ms: Some(ms) }
    }

    pub fn stand_still(ms: Option<u32>) -> Self {
        Self { kind: TaskKind::from_name("SCRIPT_TASK_STAND_STILL"), duration_ms: ms }
    }
}

struct TimedRun {
    remaining: Option<u32>,
}

impl ActiveTask for TimedRun {
    fn update(&mut self, dt_ms: u32) -> TaskStep {
        match &mut self.remaining {
            None => TaskStep::Running,
            Some(r) => {
                *r = r.saturating_sub(dt_ms);
                if *r == 0 {
                    TaskStep::Finished
                } else {
                    TaskStep::Running
                }
            }
        }
    }
}

impl TaskSpec for TimedTask {
    fn kind(&self) -> TaskKind {
        self.kind
    }

    fn start(&self) -> Box<dyn ActiveTask> {
        Box::new(TimedRun { remaining: self.duration_ms })
    }
}

/// Non-zero sequence handle; 0 is the documented failure value and is never issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    SequencePoolFull,
    SequenceAlreadyOpen,
    UnknownSequence(SequenceId),
    SequenceNotOpen(SequenceId),
    SequenceStillOpen(SequenceId),
    EmptySequence(SequenceId),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SequencePoolFull => write!(f, "no free sequence slot"),
            Self::SequenceAlreadyOpen => write!(f, "another sequence is open"),
            Self::UnknownSequence(id) => write!(f, "sequence {} is not allocated", id.0),
            Self::SequenceNotOpen(id) => write!(f, "sequence {} is not open", id.0),
            Self::SequenceStillOpen(id) => write!(f, "sequence {} must be closed first", id.0),
            Self::EmptySequence(id) => write!(f, "sequence {} has no tasks", id.0),
        }
    }
}

impl std::error::Error for TaskError {}

#[derive(Debug)]
struct SequenceSlot {
    open: bool,
    steps: Vec<Arc<dyn TaskSpec>>,
}

enum Running {
    Single {
        spec: Arc<dyn TaskSpec>,
        active: Option<Box<dyn ActiveTask>>,
    },
    Sequence {
        steps: Arc<[Arc<dyn TaskSpec>]>,
        index: usize,
        active: Option<Box<dyn ActiveTask>>,
    },
}

/// Per-ped script task slots plus a fixed sequence pool.
pub struct TaskScheduler {
    peds: BTreeMap<PedId, Running>,
    sequences: Vec<Option<SequenceSlot>>,
}

impl fmt::Debug for TaskScheduler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskScheduler")
            .field("peds", &self.peds.len())
            .field("sequences_in_use", &self.sequences.iter().flatten().count())
            .field("sequence_capacity", &self.sequences.len())
            .finish()
    }
}

impl Default for TaskScheduler {
    fn default() -> Self {
        Self::with_sequence_capacity(Self::DEFAULT_SEQUENCE_CAPACITY)
    }
}

impl TaskScheduler {
    /// OpenRAGE choice; the engine's pool size is not documented.
    pub const DEFAULT_SEQUENCE_CAPACITY: usize = 64;

    pub fn with_sequence_capacity(capacity: usize) -> Self {
        Self { peds: BTreeMap::new(), sequences: (0..capacity).map(|_| None).collect() }
    }

    /// Replace the ped's script task. The task starts on the next [`tick`](Self::tick).
    pub fn assign(&mut self, ped: PedId, spec: Arc<dyn TaskSpec>) {
        self.peds.insert(ped, Running::Single { spec, active: None });
    }

    /// `CLEAR_PED_TASKS` / `CLEAR_PED_TASKS_IMMEDIATELY`. The two differ in blend-out, which
    /// belongs to animation; both empty the slot here.
    pub fn clear(&mut self, ped: PedId) {
        self.peds.remove(&ped);
    }

    fn slot(&self, id: SequenceId) -> Result<&SequenceSlot, TaskError> {
        (id.0 as usize)
            .checked_sub(1)
            .and_then(|i| self.sequences.get(i))
            .and_then(Option::as_ref)
            .ok_or(TaskError::UnknownSequence(id))
    }

    fn slot_mut(&mut self, id: SequenceId) -> Result<&mut SequenceSlot, TaskError> {
        (id.0 as usize)
            .checked_sub(1)
            .and_then(|i| self.sequences.get_mut(i))
            .and_then(Option::as_mut)
            .ok_or(TaskError::UnknownSequence(id))
    }

    pub fn open_sequence(&mut self) -> Result<SequenceId, TaskError> {
        if self.sequences.iter().flatten().any(|s| s.open) {
            return Err(TaskError::SequenceAlreadyOpen);
        }
        let free = self
            .sequences
            .iter()
            .position(Option::is_none)
            .ok_or(TaskError::SequencePoolFull)?;
        self.sequences[free] = Some(SequenceSlot { open: true, steps: Vec::new() });
        Ok(SequenceId(free as u32 + 1))
    }

    pub fn add_to_sequence(&mut self, id: SequenceId, spec: Arc<dyn TaskSpec>) -> Result<(), TaskError> {
        let slot = self.slot_mut(id)?;
        if !slot.open {
            return Err(TaskError::SequenceNotOpen(id));
        }
        slot.steps.push(spec);
        Ok(())
    }

    pub fn close_sequence(&mut self, id: SequenceId) -> Result<(), TaskError> {
        let slot = self.slot_mut(id)?;
        if !slot.open {
            return Err(TaskError::SequenceNotOpen(id));
        }
        slot.open = false;
        Ok(())
    }

    /// Start a closed sequence on `ped`. The ped runs its own copy of the step list, so
    /// clearing the sequence afterwards does not stop it.
    pub fn perform_sequence(&mut self, ped: PedId, id: SequenceId) -> Result<(), TaskError> {
        let slot = self.slot(id)?;
        if slot.open {
            return Err(TaskError::SequenceStillOpen(id));
        }
        if slot.steps.is_empty() {
            return Err(TaskError::EmptySequence(id));
        }
        let steps: Arc<[Arc<dyn TaskSpec>]> = slot.steps.clone().into();
        self.peds.insert(ped, Running::Sequence { steps, index: 0, active: None });
        Ok(())
    }

    /// Free the sequence slot for reuse.
    pub fn clear_sequence(&mut self, id: SequenceId) -> Result<(), TaskError> {
        self.slot(id)?;
        self.sequences[id.0 as usize - 1] = None;
        Ok(())
    }

    /// Index of the running sequence step, or `None` when the ped is not performing one.
    pub fn sequence_progress(&self, ped: PedId) -> Option<usize> {
        match self.peds.get(&ped)? {
            Running::Sequence { index, .. } => Some(*index),
            Running::Single { .. } => None,
        }
    }

    pub fn script_task_status(&self, ped: PedId, kind: TaskKind) -> ScriptTaskStatus {
        let running = self.peds.get(&ped);
        if kind == TaskKind::any() {
            return if running.is_some() {
                ScriptTaskStatus::Performing
            } else {
                ScriptTaskStatus::Vacant
            };
        }
        if kind == TaskKind::invalid() {
            return if running.is_some() {
                ScriptTaskStatus::FinishedOrNotFound
            } else {
                ScriptTaskStatus::Vacant
            };
        }
        let (current, started) = match running {
            Some(Running::Single { spec, active }) => (spec.kind(), active.is_some()),
            Some(Running::Sequence { index, active, .. }) => {
                (TaskKind::perform_sequence(), *index > 0 || active.is_some())
            }
            None => return ScriptTaskStatus::FinishedOrNotFound,
        };
        match (current == kind, started) {
            (false, _) => ScriptTaskStatus::FinishedOrNotFound,
            (true, false) => ScriptTaskStatus::WaitingToStart,
            (true, true) => ScriptTaskStatus::Performing,
        }
    }

    /// Advance every ped in ascending `PedId` order. A task (or sequence step) not yet started
    /// is started and updated in the same tick; after a step finishes, the next one starts on
    /// the following tick.
    pub fn tick(&mut self, dt_ms: u32) {
        let mut done = Vec::new();
        for (&ped, running) in self.peds.iter_mut() {
            match running {
                Running::Single { spec, active } => {
                    let task = active.get_or_insert_with(|| spec.start());
                    if task.update(dt_ms) == TaskStep::Finished {
                        done.push(ped);
                    }
                }
                Running::Sequence { steps, index, active } => {
                    let task = active.get_or_insert_with(|| steps[*index].start());
                    if task.update(dt_ms) == TaskStep::Finished {
                        *active = None;
                        *index += 1;
                        if *index == steps.len() {
                            done.push(ped);
                        }
                    }
                }
            }
        }
        for ped in done {
            self.peds.remove(&ped);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ScriptTaskStatus::*;

    const P: PedId = PedId(1);

    #[test]
    fn single_task_status_follows_documented_codes() {
        let mut s = TaskScheduler::default();
        let pause = TimedTask::pause(100);
        let kind = pause.kind();
        assert_eq!(s.script_task_status(P, kind).code(), 7);
        assert_eq!(s.script_task_status(P, TaskKind::any()).code(), 3);

        s.assign(P, Arc::new(pause));
        assert_eq!(s.script_task_status(P, kind), WaitingToStart);
        assert_eq!(s.script_task_status(P, TaskKind::any()), Performing);
        assert_eq!(s.script_task_status(P, TaskKind::invalid()).code(), 7);

        s.tick(60);
        assert_eq!(s.script_task_status(P, kind), Performing);
        assert_eq!(s.script_task_status(P, TimedTask::stand_still(None).kind()), FinishedOrNotFound);
        s.tick(40);
        assert_eq!(s.script_task_status(P, kind), FinishedOrNotFound);
        assert_eq!(s.script_task_status(P, TaskKind::any()), Vacant);
        assert_eq!(s.script_task_status(P, TaskKind::invalid()), Vacant);
    }

    #[test]
    fn sequence_protocol() {
        let mut s = TaskScheduler::with_sequence_capacity(2);
        let id = s.open_sequence().unwrap();
        assert_ne!(id.0, 0);
        assert_eq!(s.open_sequence(), Err(TaskError::SequenceAlreadyOpen));
        s.add_to_sequence(id, Arc::new(TimedTask::pause(10))).unwrap();
        s.add_to_sequence(id, Arc::new(TimedTask::stand_still(Some(20)))).unwrap();
        assert_eq!(s.perform_sequence(P, id), Err(TaskError::SequenceStillOpen(id)));
        s.close_sequence(id).unwrap();
        assert_eq!(s.add_to_sequence(id, Arc::new(TimedTask::pause(1))), Err(TaskError::SequenceNotOpen(id)));

        s.perform_sequence(P, id).unwrap();
        s.clear_sequence(id).unwrap();
        let seq = TaskKind::perform_sequence();
        assert_eq!(s.script_task_status(P, seq), WaitingToStart);
        assert_eq!(s.sequence_progress(P), Some(0));

        s.tick(10);
        assert_eq!(s.sequence_progress(P), Some(1));
        assert_eq!(s.script_task_status(P, seq), Performing);
        s.tick(15);
        assert_eq!(s.sequence_progress(P), Some(1));
        s.tick(5);
        assert_eq!(s.sequence_progress(P), None);
        assert_eq!(s.script_task_status(P, seq), FinishedOrNotFound);
    }

    #[test]
    fn sequence_pool_is_finite_and_reusable() {
        let mut s = TaskScheduler::with_sequence_capacity(1);
        let a = s.open_sequence().unwrap();
        s.close_sequence(a).unwrap();
        assert_eq!(s.open_sequence(), Err(TaskError::SequencePoolFull));
        assert_eq!(s.perform_sequence(P, a), Err(TaskError::EmptySequence(a)));
        s.clear_sequence(a).unwrap();
        assert_eq!(s.clear_sequence(a), Err(TaskError::UnknownSequence(a)));
        assert_eq!(s.open_sequence(), Ok(a));
        assert_eq!(s.add_to_sequence(SequenceId(0), Arc::new(TimedTask::pause(1))), Err(TaskError::UnknownSequence(SequenceId(0))));
    }

    #[test]
    fn indefinite_task_runs_until_cleared_and_assign_replaces() {
        let mut s = TaskScheduler::default();
        let still = TimedTask::stand_still(None);
        let kind = still.kind();
        s.assign(P, Arc::new(still));
        s.tick(1_000_000);
        assert_eq!(s.script_task_status(P, kind), Performing);
        s.assign(P, Arc::new(TimedTask::pause(5)));
        assert_eq!(s.script_task_status(P, kind), FinishedOrNotFound);
        s.clear(P);
        assert_eq!(s.script_task_status(P, TaskKind::any()), Vacant);
    }
}
