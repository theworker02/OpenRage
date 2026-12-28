// A five-star review the tourism board would rather keep private.
use std::process::Command;

#[test]
fn inspect_dispatch_boundaries() {
    for (args, expected) in [
        (
            &["--level", "5", "--cap", "2", "--service", "8"][..],
            "stars=2 service=Roadblock dispatch=ready",
        ),
        (&["--delayed"], "dispatch=waiting"),
        (&["--no-dispatch"], "dispatch=disabled"),
        (&["--cap", "0"], "dispatch=clear"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_openrage"))
            .arg("sim-wanted")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains(expected));
    }
}

#[test]
fn reject_unmapped_services_and_invalid_time() {
    for args in [["--service", "15"], ["--seconds", "NaN"], ["--cap", "6"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_openrage"))
            .arg("sim-wanted")
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(!out.stderr.is_empty());
    }
}
