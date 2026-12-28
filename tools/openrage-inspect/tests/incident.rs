// The getaway driver picked a straight road so the jury could check the arithmetic.
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_openrage"))
        .arg("sim-incident")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn stop_at_the_perimeter_and_report_the_actual_transform() {
    let output = run(&[
        "--start",
        "-3,-4,0",
        "--target",
        "0,0,0",
        "--speed",
        "10",
        "--radius",
        "2",
        "--seconds",
        "1",
    ]);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("position=-1.200,-1.600,0.000 distance=2.000")
    );
}

#[test]
fn reject_invalid_scenes() {
    for args in [
        ["--speed", "NaN"],
        ["--target", "0,0,inf"],
        ["--seconds", "inf"],
        ["--service", "15"],
        ["--start", "1,2"],
    ] {
        let output = run(&args);
        assert!(!output.status.success());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn detours_are_explicit_and_report_progress() {
    let bounds = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/world/openrage_block_bounds.json"
    );
    let args = [
        "--bounds", bounds, "--start", "0,2,0.5", "--target", "4,2,0.5", "--radius", "0",
    ];
    let direct = run(&args);
    assert!(direct.status.success());
    let text = String::from_utf8(direct.stdout).unwrap();
    assert!(!text.contains("route="));
    assert!(text.contains("distance=3.500"));
    let mut routed = args.to_vec();
    routed.push("--detour");
    let result = run(&routed);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("route=Arrived"));
    assert!(text.contains("distance=0.000"));
}
