// The forecast called for a chance of regression.
use std::process::{Command, Output};

fn simulate(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_openrage"))
        .env_remove("RUST_LOG")
        .arg("sim-weather")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn zero_duration_only_reports_initial_state() {
    let output = simulate(&["--hour", "0", "--add-seconds", "-1", "--seconds", "0"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.matches("clock=").count(), 1);
    assert!(text.contains("t=0.000 clock=23:59:59 weather=CLEAR blend=0.00"));
}

#[test]
fn final_fractional_step_does_not_overshoot() {
    let output = simulate(&[
        "--paused",
        "--second",
        "42",
        "--seconds",
        "0.25",
        "--hz",
        "5",
        "--blend-seconds",
        "0.5",
    ]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("t=0.250 clock=12:00:42 weather=CLEAR blend=0.50"));
    assert!(text.contains("active=RAIN"));
}

#[test]
fn invalid_simulations_fail_before_stepping() {
    for args in [
        &["--hour", "24"][..],
        &["--second", "60"],
        &["--seconds", "inf"],
        &["--hz", "NaN"],
        &["--seconds", "1000001"],
        &["--blend-seconds", "NaN"],
        &["--now", "--blend-seconds", "4"],
    ] {
        let output = simulate(args);
        assert!(!output.status.success(), "{args:?}");
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn outgoing_forecast_gets_one_trace_line_at_completion() {
    let args = ["--seconds", "3", "--blend-seconds", "2", "--hz", "10"];
    let normal = simulate(&args);
    assert!(normal.status.success());
    assert!(!String::from_utf8_lossy(&normal.stdout).contains("end me, I must die."));

    let traced = Command::new(env!("CARGO_BIN_EXE_openrage"))
        .env("RUST_LOG", "openrage_runtime::weather=trace")
        .arg("sim-weather")
        .args(args)
        .output()
        .unwrap();
    assert!(traced.status.success());
    let text = String::from_utf8(traced.stdout).unwrap();
    let (before, after) = text.split_once("end me, I must die.").unwrap();
    assert!(before.contains("t=1.000"));
    assert!(after.contains("t=2.000"));
    assert!(!after.contains("end me, I must die."));
}
