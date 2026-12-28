// The plot thickens only after somebody presses resume.
//! Vertical slice: synthetic IR → native check_call → task host.

use openrage_ai::{PedId, ScriptTaskStatus, TaskKind};
use openrage_script::{ScriptProgram, ScriptSystem, ThreadState, Value};

fn fixture_path() -> std::path::PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/scripts/pause_demo.json")
}

use std::path::PathBuf;

#[test]
fn pause_demo_fixture_runs_to_halt() {
    let program = ScriptProgram::from_path(fixture_path()).expect("load fixture");
    assert_eq!(program.name, "pause_demo");
    assert!(program.orkb_ids.iter().any(|id| id == "sys.script-vm"));

    let mut sys = ScriptSystem::new().expect("host");
    sys.load(program);

    // First tick: request dict, pause task, enter wait(50).
    sys.tick_ms(16, 64).expect("tick0");
    assert_eq!(sys.thread_state(), Some(ThreadState::Waiting));
    assert!(sys.host.loaded_anim_dicts.contains("openrage@demo"));
    assert!(
        sys.host_log()
            .iter()
            .any(|l| l.starts_with("TASK_PAUSE(ped=1"))
    );
    // Scheduler start latency: assigned this tick, active starts on the next task tick.
    assert_eq!(
        sys.host.task_status(PedId(1), TaskKind::from_name("SCRIPT_TASK_PAUSE")),
        ScriptTaskStatus::WaitingToStart
    );

    // Drain wait + finish pause.
    sys.tick_ms(50, 64).expect("tick_wait");
    assert_eq!(sys.thread_state(), Some(ThreadState::Halted));
    assert!(
        sys.host_log()
            .iter()
            .any(|l| l.contains("GET_SCRIPT_TASK_STATUS"))
    );
}

#[test]
fn arity_mismatch_faults_thread() {
    let program = ScriptProgram {
        name: "bad_arity".into(),
        orkb_ids: vec![],
        locals: 0,
        code: vec![
            openrage_script::Op::Push {
                value: Value::String("x".into()),
            },
            // TASK_PAUSE needs ped + ms; only one arg on stack → arity error after type check path
            // Actually registry arity: we push one string, native expects 2 → Arity
            openrage_script::Op::Native {
                name: "TASK_PAUSE".into(),
            },
            openrage_script::Op::Halt,
        ],
    };
    let mut sys = ScriptSystem::new().unwrap();
    sys.load(program);
    let err = sys.tick_ms(0, 8).expect_err("should fault");
    assert!(err.to_string().contains("expected 2"), "{err}");
    assert_eq!(sys.thread_state(), Some(ThreadState::Faulted));
}
