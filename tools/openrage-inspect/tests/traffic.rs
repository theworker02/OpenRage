// No stunt drivers. The fixture has already spent its budget on road closures.
use std::process::{Command, Output};

fn replay(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_openrage"))
        .args([
            "sim-traffic",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/world/traffic_crossing.json"
            ),
        ])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn both_drivers_finish_and_one_yields() {
    let run = replay(&["--seconds", "20"]);
    assert!(run.status.success());
    let output = String::from_utf8(run.stdout).unwrap();
    assert!(output.contains("state=Turning"));
    let final_rows: Vec<_> = output.lines().filter(|l| l.starts_with("t=20 ")).collect();
    assert_eq!(final_rows.len(), 2);
    assert!(final_rows.iter().all(|row| row.contains("state=Arrived")));
    assert!(final_rows.iter().any(|row| !row.ends_with("yield_ticks=0")));
}

#[test]
fn closure_uses_a_bypass_or_reports_no_route() {
    let run = replay(&["--seconds", "0", "--close", "2"]);
    assert!(run.status.success());
    let output = String::from_utf8(run.stdout).unwrap();
    assert!(output.contains("car=10 node=1 next=7"));
    assert!(output.contains("car=20 node=5 next=- state=NoRoute"));
}

#[test]
fn refuse_unknown_closures_and_excessive_durations() {
    for args in [["--close", "77"], ["--seconds", "301"]] {
        let run = replay(&args);
        assert!(!run.status.success());
        assert!(!run.stderr.is_empty());
        assert!(run.stdout.is_empty());
    }
}
