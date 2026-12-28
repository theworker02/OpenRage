// The script requested a miracle. The host asked for a typed receipt.
//! Native host: type-check via `NativeRegistry`, dispatch a small OpenRage subset.

use crate::value::Value;
use openrage_ai::{
    LocomotionSystem, MoveBlendBand, PedId, ScriptTaskStatus, TaskKind, TaskScheduler, TimedTask,
};
use openrage_natives::{NativeError, NativeRegistry, NativeType};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    UnknownNative(String),
    Native(NativeError),
    BadArg { native: String, detail: String },
    Unimplemented(String),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownNative(n) => write!(f, "unknown native `{n}`"),
            Self::Native(e) => write!(f, "{e}"),
            Self::BadArg { native, detail } => write!(f, "{native}: {detail}"),
            Self::Unimplemented(n) => write!(f, "native host unimplemented: {n}"),
        }
    }
}

impl std::error::Error for HostError {}

/// Runtime state shared between the VM and native handlers.
pub struct NativeHost {
    pub registry: NativeRegistry,
    pub tasks: TaskScheduler,
    pub locomotion: LocomotionSystem,
    pub loaded_anim_dicts: HashSet<String>,
    /// Trace of successfully dispatched natives (for tests / CLI).
    pub log: Vec<String>,
}

impl NativeHost {
    pub fn new() -> Result<Self, NativeError> {
        Ok(Self {
            registry: NativeRegistry::with_ped_anim_task_contracts()?,
            tasks: TaskScheduler::with_sequence_capacity(8),
            locomotion: LocomotionSystem::default(),
            loaded_anim_dicts: HashSet::new(),
            log: Vec::new(),
        })
    }

    /// `args` are in parameter order (first signature param first).
    pub fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, HostError> {
        let sig = self
            .registry
            .signature_by_name(name)
            .ok_or_else(|| HostError::UnknownNative(name.to_string()))?;
        let types: Vec<NativeType> = args.iter().map(Value::as_native_type).collect();
        sig.check_call(&types).map_err(HostError::Native)?;

        let result = match name {
            "REQUEST_ANIM_DICT" => {
                let dict = string_arg(name, &args[0])?;
                self.loaded_anim_dicts.insert(dict.clone());
                self.log.push(format!("REQUEST_ANIM_DICT({dict})"));
                Value::Null
            }
            "DOES_ANIM_DICT_EXIST" => {
                let dict = string_arg(name, &args[0])?;
                // OpenRage fixture host: any non-empty name "exists".
                let ok = !dict.is_empty();
                self.log
                    .push(format!("DOES_ANIM_DICT_EXIST({dict}) -> {ok}"));
                Value::Bool(ok)
            }
            "HAS_ANIM_DICT_LOADED" => {
                let dict = string_arg(name, &args[0])?;
                let ok = self.loaded_anim_dicts.contains(&dict);
                self.log
                    .push(format!("HAS_ANIM_DICT_LOADED({dict}) -> {ok}"));
                Value::Bool(ok)
            }
            "REMOVE_ANIM_DICT" => {
                let dict = string_arg(name, &args[0])?;
                self.loaded_anim_dicts.remove(&dict);
                self.log.push(format!("REMOVE_ANIM_DICT({dict})"));
                Value::Null
            }
            "TASK_PAUSE" => {
                let ped = ped_arg(name, &args[0])?;
                let ms = args[1].as_u32().ok_or_else(|| HostError::BadArg {
                    native: name.into(),
                    detail: "expected duration ms".into(),
                })?;
                self.tasks.assign(ped, Arc::new(TimedTask::pause(ms)));
                self.log.push(format!("TASK_PAUSE(ped={}, ms={ms})", ped.0));
                Value::Null
            }
            "TASK_STAND_STILL" => {
                let ped = ped_arg(name, &args[0])?;
                let time = args[1].as_i64().ok_or_else(|| HostError::BadArg {
                    native: name.into(),
                    detail: "expected time".into(),
                })?;
                let duration = if time < 0 {
                    None
                } else {
                    Some(u32::try_from(time).unwrap_or(u32::MAX))
                };
                self.tasks
                    .assign(ped, Arc::new(TimedTask::stand_still(duration)));
                self.log
                    .push(format!("TASK_STAND_STILL(ped={}, time={time})", ped.0));
                Value::Null
            }
            "CLEAR_PED_TASKS" | "CLEAR_PED_TASKS_IMMEDIATELY" => {
                let ped = ped_arg(name, &args[0])?;
                self.tasks.clear(ped);
                self.log.push(format!("{name}(ped={})", ped.0));
                Value::Null
            }
            "GET_SCRIPT_TASK_STATUS" => {
                let ped = ped_arg(name, &args[0])?;
                let hash = hash_arg(name, &args[1])?;
                let status = self.tasks.script_task_status(ped, TaskKind(hash));
                let code = status.code();
                self.log.push(format!(
                    "GET_SCRIPT_TASK_STATUS(ped={}, hash={hash:#x}) -> {code} ({status:?})",
                    ped.0
                ));
                Value::Int(i64::from(code))
            }
            "SET_PED_DESIRED_MOVE_BLEND_RATIO" => {
                let ped = ped_arg(name, &args[0])?;
                let v = float_arg(name, &args[1])?;
                self.locomotion.set_desired(ped, v);
                self.log.push(format!(
                    "SET_PED_DESIRED_MOVE_BLEND_RATIO(ped={}, {v})",
                    ped.0
                ));
                Value::Null
            }
            "GET_PED_DESIRED_MOVE_BLEND_RATIO" => {
                let ped = ped_arg(name, &args[0])?;
                let v = self.locomotion.desired(ped);
                self.log.push(format!(
                    "GET_PED_DESIRED_MOVE_BLEND_RATIO(ped={}) -> {v}",
                    ped.0
                ));
                Value::Float(v)
            }
            "SET_PED_MIN_MOVE_BLEND_RATIO" => {
                let ped = ped_arg(name, &args[0])?;
                let v = float_arg(name, &args[1])?;
                self.locomotion.set_min(ped, v);
                self.log
                    .push(format!("SET_PED_MIN_MOVE_BLEND_RATIO(ped={}, {v})", ped.0));
                Value::Null
            }
            "SET_PED_MAX_MOVE_BLEND_RATIO" => {
                let ped = ped_arg(name, &args[0])?;
                let v = float_arg(name, &args[1])?;
                self.locomotion.set_max(ped, v);
                self.log
                    .push(format!("SET_PED_MAX_MOVE_BLEND_RATIO(ped={}, {v})", ped.0));
                Value::Null
            }
            "SET_PED_MOVE_RATE_OVERRIDE" => {
                let ped = ped_arg(name, &args[0])?;
                let v = float_arg(name, &args[1])?;
                self.locomotion.set_rate_override(ped, v);
                self.log
                    .push(format!("SET_PED_MOVE_RATE_OVERRIDE(ped={}, {v})", ped.0));
                Value::Null
            }
            "IS_MOVE_BLEND_RATIO_STILL" => {
                let ped = ped_arg(name, &args[0])?;
                let ok = self.locomotion.band(ped) == MoveBlendBand::Still;
                self.log
                    .push(format!("IS_MOVE_BLEND_RATIO_STILL(ped={}) -> {ok}", ped.0));
                Value::Bool(ok)
            }
            "IS_MOVE_BLEND_RATIO_WALKING" => {
                let ped = ped_arg(name, &args[0])?;
                let ok = self.locomotion.band(ped) == MoveBlendBand::Walking;
                self.log.push(format!(
                    "IS_MOVE_BLEND_RATIO_WALKING(ped={}) -> {ok}",
                    ped.0
                ));
                Value::Bool(ok)
            }
            "IS_MOVE_BLEND_RATIO_RUNNING" => {
                let ped = ped_arg(name, &args[0])?;
                let ok = self.locomotion.band(ped) == MoveBlendBand::Running;
                self.log.push(format!(
                    "IS_MOVE_BLEND_RATIO_RUNNING(ped={}) -> {ok}",
                    ped.0
                ));
                Value::Bool(ok)
            }
            "IS_MOVE_BLEND_RATIO_SPRINTING" => {
                let ped = ped_arg(name, &args[0])?;
                let ok = self.locomotion.band(ped) == MoveBlendBand::Sprinting;
                self.log.push(format!(
                    "IS_MOVE_BLEND_RATIO_SPRINTING(ped={}) -> {ok}",
                    ped.0
                ));
                Value::Bool(ok)
            }
            other => {
                self.log.push(format!("{other}(checked, no-op host)"));
                return Err(HostError::Unimplemented(other.to_string()));
            }
        };
        Ok(result)
    }

    pub fn tick_tasks(&mut self, dt_ms: u32) {
        self.tasks.tick(dt_ms);
        self.locomotion.tick(dt_ms as f32 / 1000.0);
    }

    pub fn task_status(&self, ped: PedId, kind: TaskKind) -> ScriptTaskStatus {
        self.tasks.script_task_status(ped, kind)
    }
}

fn string_arg(native: &str, v: &Value) -> Result<String, HostError> {
    v.as_str()
        .map(str::to_string)
        .ok_or_else(|| HostError::BadArg {
            native: native.into(),
            detail: format!("expected string, got {v:?}"),
        })
}

fn ped_arg(native: &str, v: &Value) -> Result<PedId, HostError> {
    match v {
        Value::Ped(id) | Value::Entity(id) => Ok(PedId(*id)),
        Value::Int(id) if *id >= 0 && *id <= i64::from(u32::MAX) => Ok(PedId(*id as u32)),
        _ => Err(HostError::BadArg {
            native: native.into(),
            detail: format!("expected ped/entity, got {v:?}"),
        }),
    }
}

fn hash_arg(native: &str, v: &Value) -> Result<u32, HostError> {
    match v {
        Value::Hash(h) => Ok(*h),
        Value::Int(i) if *i >= 0 && *i <= i64::from(u32::MAX) => Ok(*i as u32),
        _ => Err(HostError::BadArg {
            native: native.into(),
            detail: format!("expected hash, got {v:?}"),
        }),
    }
}

fn float_arg(native: &str, v: &Value) -> Result<f32, HostError> {
    v.as_f32().ok_or_else(|| HostError::BadArg {
        native: native.into(),
        detail: format!("expected float, got {v:?}"),
    })
}
