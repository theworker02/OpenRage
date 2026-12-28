// Another spotless rehearsal for a plan that looks terrible on paper.
//! Move-blend-ratio host through the IR VM (`beh.locomotion`).

use openrage_ai::{MoveBlendBand, PedId};
use openrage_script::{ScriptProgram, ScriptSystem, ThreadState};

fn fixture_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/scripts/mbr_demo.json")
}

#[test]
fn mbr_demo_reaches_running_band() {
    let program = ScriptProgram::from_path(fixture_path()).expect("load");
    let mut sys = ScriptSystem::new().unwrap();
    sys.load(program);

    // Drive waits in 50ms slices so locomotion approaches desired.
    for _ in 0..20 {
        sys.tick_ms(50, 64).expect("tick");
        if sys.thread_state() == Some(ThreadState::Halted) {
            break;
        }
    }
    assert_eq!(sys.thread_state(), Some(ThreadState::Halted));
    assert_eq!(
        sys.host.locomotion.band(PedId(1)),
        MoveBlendBand::Running
    );
    assert!(
        sys.host_log()
            .iter()
            .any(|l| l.contains("IS_MOVE_BLEND_RATIO_RUNNING") && l.contains("true")),
        "log={:?}",
        sys.host_log()
    );
}
