// No actors were harmed during rehearsal. The scripts were not so lucky.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Independent OpenRage script IR VM (v0.6 vertical slice).
//!
//! This is **not** a retail `.ysc` decoder. Programs are synthetic JSON IR fixtures that
//! call natives through signature contracts (`native.ped-anim-task-contracts`) and a small
//! host subset (anim-dict stubs + task scheduler). See ORKB `sys.script-vm`.

#![forbid(unsafe_code)]

pub mod host;
pub mod ir;
pub mod language;
pub mod value;
pub mod vm;

pub use host::{HostError, NativeHost};
pub use ir::{Op, ScriptProgram};
pub use language::{CompileError, compile_openscript};
pub use value::Value;
pub use vm::{ScriptThread, ThreadState, VmError};

use openrage_natives::NativeError;

pub struct ScriptSystem {
    pub host: NativeHost,
    /// OpenRage-authored mission programs, executed in insertion order each tick.
    pub threads: Vec<ScriptThread>,
    pub ticks: u64,
}

impl std::fmt::Debug for ScriptSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptSystem")
            .field("ticks", &self.ticks)
            .field(
                "threads",
                &self
                    .threads
                    .iter()
                    .map(|t| (&t.name, t.state))
                    .collect::<Vec<_>>(),
            )
            .field("host_log_len", &self.host.log.len())
            .finish()
    }
}

impl Default for ScriptSystem {
    fn default() -> Self {
        Self::new().expect("ped/anim/task native snapshot must load")
    }
}

impl ScriptSystem {
    pub fn new() -> Result<Self, NativeError> {
        Ok(Self {
            host: NativeHost::new()?,
            threads: Vec::new(),
            ticks: 0,
        })
    }

    pub fn load(&mut self, program: ScriptProgram) {
        self.threads.clear();
        self.start(program);
    }

    /// Add an independent synthetic mission program. Programs share one native host and
    /// cooperative clock; this is an OpenRage lifecycle model, not retail script threading.
    pub fn start(&mut self, program: ScriptProgram) -> usize {
        self.threads.push(ScriptThread::new(&program));
        self.threads.len() - 1
    }

    pub fn load_path(&mut self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        let program = ScriptProgram::from_path(path)?;
        self.load(program);
        Ok(())
    }

    /// Tick host tasks once, then every active program. `max_ops` is per program per frame.
    pub fn tick_ms(&mut self, dt_ms: u32, max_ops: usize) -> Result<(), VmError> {
        self.ticks += 1;
        self.host.tick_tasks(dt_ms);
        for thread in &mut self.threads {
            thread.tick_shared_host(&mut self.host, dt_ms, max_ops)?;
        }
        Ok(())
    }

    /// Engine-friendly tick (`dt` in seconds). Faults are logged via tracing and swallowed
    /// so a bad script does not stop the whole frame.
    pub fn tick(&mut self, dt: f32) {
        let dt_ms = (dt.max(0.0) * 1000.0).round() as u32;
        if let Err(e) = self.tick_ms(dt_ms, 256) {
            tracing::warn!(error = %e, "script tick fault");
        }
    }

    pub fn thread_state(&self) -> Option<ThreadState> {
        self.threads.first().map(|t| t.state)
    }

    pub fn thread_states(&self) -> impl Iterator<Item = (&str, ThreadState)> {
        self.threads.iter().map(|t| (t.name.as_str(), t.state))
    }

    pub fn host_log(&self) -> &[String] {
        &self.host.log
    }
}
