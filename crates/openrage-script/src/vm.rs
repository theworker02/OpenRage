// An infinite loop is just a life sentence with no parole officer.
//! OpenRage IR interpreter — synthetic programs only (not retail YSC).

use crate::host::{HostError, NativeHost};
use crate::ir::{Op, ScriptProgram};
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadState {
    Running,
    Waiting,
    Halted,
    Faulted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmError {
    StackUnderflow,
    BadJump { to: usize, len: usize },
    TypeError(String),
    Host(String),
    AlreadyHalted,
}

impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StackUnderflow => write!(f, "stack underflow"),
            Self::BadJump { to, len } => write!(f, "jump target {to} out of range (len {len})"),
            Self::TypeError(s) => write!(f, "type error: {s}"),
            Self::Host(s) => write!(f, "host: {s}"),
            Self::AlreadyHalted => write!(f, "thread already halted"),
        }
    }
}

impl std::error::Error for VmError {}

impl From<HostError> for VmError {
    fn from(e: HostError) -> Self {
        Self::Host(e.to_string())
    }
}

pub struct ScriptThread {
    pub name: String,
    code: Vec<Op>,
    pub pc: usize,
    pub stack: Vec<Value>,
    pub state: ThreadState,
    wait_remaining_ms: u32,
    pub fault: Option<String>,
}

impl ScriptThread {
    pub fn new(program: &ScriptProgram) -> Self {
        Self {
            name: program.name.clone(),
            code: program.code.clone(),
            pc: 0,
            stack: Vec::new(),
            state: ThreadState::Running,
            wait_remaining_ms: 0,
            fault: None,
        }
    }

    pub fn is_alive(&self) -> bool {
        matches!(self.state, ThreadState::Running | ThreadState::Waiting)
    }

    /// Advance wall-clock wait + host tasks, then execute until Wait/Halt/Fault or `max_ops`.
    pub fn tick(
        &mut self,
        host: &mut NativeHost,
        dt_ms: u32,
        max_ops: usize,
    ) -> Result<(), VmError> {
        self.tick_inner(host, dt_ms, max_ops, true)
    }

    /// Tick while the caller owns shared-host time advancement. This lets a mission host
    /// run several cooperative programs without advancing tasks once per program.
    pub(crate) fn tick_shared_host(
        &mut self,
        host: &mut NativeHost,
        dt_ms: u32,
        max_ops: usize,
    ) -> Result<(), VmError> {
        self.tick_inner(host, dt_ms, max_ops, false)
    }

    fn tick_inner(
        &mut self,
        host: &mut NativeHost,
        dt_ms: u32,
        max_ops: usize,
        advance_host_tasks: bool,
    ) -> Result<(), VmError> {
        if matches!(self.state, ThreadState::Halted | ThreadState::Faulted) {
            return Ok(());
        }

        if advance_host_tasks {
            // Standalone thread callers retain the original task-clock behaviour.
            host.tick_tasks(dt_ms);
        }

        if self.state == ThreadState::Waiting {
            self.wait_remaining_ms = self.wait_remaining_ms.saturating_sub(dt_ms);
            if self.wait_remaining_ms > 0 {
                return Ok(());
            }
            self.state = ThreadState::Running;
        }

        let mut ops = 0;
        while self.state == ThreadState::Running && ops < max_ops {
            self.step(host)?;
            ops += 1;
        }
        Ok(())
    }

    fn step(&mut self, host: &mut NativeHost) -> Result<(), VmError> {
        if self.pc >= self.code.len() {
            self.state = ThreadState::Halted;
            return Ok(());
        }
        let op = self.code[self.pc].clone();
        self.pc += 1;
        match op {
            Op::Nop => {}
            Op::Push { value } => self.stack.push(value),
            Op::Dup => {
                let v = self.peek()?.clone();
                self.stack.push(v);
            }
            Op::Pop => {
                self.pop()?;
            }
            Op::Add => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.stack.push(add_values(&a, &b)?);
            }
            Op::Jump { to } => {
                self.jump(to)?;
            }
            Op::JumpIfFalse { to } => {
                let cond = self.pop()?;
                if !truthy(&cond) {
                    self.jump(to)?;
                }
            }
            Op::Native { name } => {
                let sig = host
                    .registry
                    .signature_by_name(&name)
                    .ok_or_else(|| VmError::Host(format!("unknown native `{name}`")))?;
                let n = sig.params.len();
                // Short stacks are passed through so `check_call` can report arity.
                let args: Vec<Value> = if self.stack.len() <= n {
                    self.stack.drain(..).collect()
                } else {
                    self.stack.drain(self.stack.len() - n..).collect()
                };
                let ret = match host.call(&name, &args) {
                    Ok(v) => v,
                    Err(e) => {
                        self.fault = Some(e.to_string());
                        self.state = ThreadState::Faulted;
                        return Err(e.into());
                    }
                };
                if !matches!(ret, Value::Null) {
                    self.stack.push(ret);
                }
            }
            Op::Wait { ms } => {
                let ms = match ms {
                    Some(v) => v,
                    None => self.pop()?.as_u32().ok_or_else(|| {
                        VmError::TypeError("wait expects non-negative int".into())
                    })?,
                };
                if ms == 0 {
                    // Yield one host tick without blocking further.
                } else {
                    self.wait_remaining_ms = ms;
                    self.state = ThreadState::Waiting;
                }
            }
            Op::Halt => {
                self.state = ThreadState::Halted;
            }
        }
        Ok(())
    }

    fn jump(&mut self, to: usize) -> Result<(), VmError> {
        if to > self.code.len() {
            return Err(VmError::BadJump {
                to,
                len: self.code.len(),
            });
        }
        self.pc = to;
        Ok(())
    }

    fn pop(&mut self) -> Result<Value, VmError> {
        self.stack.pop().ok_or(VmError::StackUnderflow)
    }

    fn peek(&self) -> Result<&Value, VmError> {
        self.stack.last().ok_or(VmError::StackUnderflow)
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Null => false,
        Value::String(s) => !s.is_empty(),
        Value::Hash(h) | Value::Entity(h) | Value::Ped(h) => *h != 0,
    }
}

fn add_values(a: &Value, b: &Value) -> Result<Value, VmError> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x + y)),
        (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x + y)),
        (Value::Int(x), Value::Float(y)) => Ok(Value::Float(*x as f32 + y)),
        (Value::Float(x), Value::Int(y)) => Ok(Value::Float(x + *y as f32)),
        _ => Err(VmError::TypeError(format!("cannot add {a:?} and {b:?}"))),
    }
}
