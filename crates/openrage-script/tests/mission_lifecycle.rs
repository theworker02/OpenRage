// Make sure a dead mission does not keep collecting overtime.
//! Independent mission lifecycle: multiple OpenRage JSON IR programs share one host clock.

use openrage_ai::{PedId, ScriptTaskStatus, TaskKind};
use openrage_script::{Op, ScriptProgram, ScriptSystem, ThreadState, Value};

fn pause_program(name: &str, ped: u32, ms: i64) -> ScriptProgram {
    ScriptProgram {
        name: name.into(),
        orkb_ids: vec!["sys.script-vm".into(), "beh.task-scheduler".into()],
        locals: 0,
        code: vec![
            Op::Push {
                value: Value::Ped(ped),
            },
            Op::Push {
                value: Value::Int(ms),
            },
            Op::Native {
                name: "TASK_PAUSE".into(),
            },
            Op::Wait {
                ms: Some(ms as u32),
            },
            Op::Halt,
        ],
    }
}

#[test]
fn missions_share_one_clock_and_complete_independently() {
    let mut scripts = ScriptSystem::new().unwrap();
    let first = scripts.start(pause_program("intro", 1, 20));
    let second = scripts.start(pause_program("ambient", 2, 40));
    assert_eq!((first, second), (0, 1));

    scripts.tick_ms(20, 32).unwrap();
    assert_eq!(
        scripts.thread_states().collect::<Vec<_>>(),
        vec![
            ("intro", ThreadState::Waiting),
            ("ambient", ThreadState::Waiting)
        ]
    );
    assert_eq!(
        scripts
            .host
            .task_status(PedId(1), TaskKind::from_name("SCRIPT_TASK_PAUSE")),
        ScriptTaskStatus::WaitingToStart
    );

    scripts.tick_ms(20, 32).unwrap();
    assert_eq!(
        scripts.thread_states().next().unwrap().1,
        ThreadState::Halted
    );
    assert_eq!(
        scripts.thread_states().nth(1).unwrap().1,
        ThreadState::Waiting
    );

    scripts.tick_ms(20, 32).unwrap();
    assert!(
        scripts
            .thread_states()
            .all(|(_, state)| state == ThreadState::Halted)
    );
}
