// The plot has been reduced to a series of legally actionable instructions.
//! OpenRage script IR — synthetic fixtures only (not retail YSC).

use crate::value::Value;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Nop,
    /// Push an immediate value.
    Push {
        value: Value,
    },
    /// Duplicate top of stack.
    Dup,
    /// Pop and discard.
    Pop,
    /// Pop b, pop a, push a+b (ints/floats).
    Add,
    /// Unconditional jump to instruction index.
    Jump {
        to: usize,
    },
    /// Pop cond; if false/0 jump to `to`.
    JumpIfFalse {
        to: usize,
    },
    /// Call a registered native by name (pops signature arity args).
    Native {
        name: String,
    },
    /// Cooperative wait: yield for `ms` milliseconds (from immediate or top-of-stack).
    Wait {
        ms: Option<u32>,
    },
    /// Stop the thread successfully.
    Halt,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScriptProgram {
    pub name: String,
    #[serde(default)]
    pub orkb_ids: Vec<String>,
    /// Number of local slots (reserved; not fully used in v0).
    #[serde(default)]
    pub locals: usize,
    pub code: Vec<Op>,
}

impl ScriptProgram {
    pub fn from_json_str(s: &str) -> Result<Self, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let s = std::fs::read_to_string(path.as_ref()).map_err(|e| e.to_string())?;
        Self::from_json_str(&s)
    }
}
