// The smoke test used to be literal. We miss that laptop.
//! Timing harness for the CPU animation paths. Ignored by default so `cargo test`
//! stays fast and deterministic.
//!
//! Run in release and record the output with the hardware block it prints:
//!
//! ```text
//! cargo test -p openrage-animation --release --test bench_smoke -- --ignored --nocapture
//! ```
//!
//! These are measurements of this implementation on the machine that runs them. They are
//! not performance targets and not comparisons with the engine.

use glam::{Mat4, Quat, Vec3};
use openrage_animation::{evaluate_locals, sample_clip, skin_matrices, skin_vertices, IndependentClip, TrsKey};
use openrage_assets::{ParsedBone, ParsedSkeleton, SkinStreams};
use std::time::Instant;

fn hardware_block() -> String {
    let cpu = std::env::var("PROCESSOR_IDENTITY").unwrap_or_else(|_| "unknown (non-Windows or unset)".into());
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    format!(
        "os={} arch={} logical_cores={} cpu=\"{}\" build={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cores,
        cpu,
        if cfg!(debug_assertions) { "debug" } else { "release" }
    )
}

fn time<F: FnMut()>(label: &str, iters: u32, mut f: F) {
    f(); // warm-up
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let per = start.elapsed().as_secs_f64() / f64::from(iters);
    println!("{label:<36} {:>12.3} us/iter  ({iters} iters)", per * 1e6);
}

fn chain_skeleton(bones: usize) -> ParsedSkeleton {
    let parsed: Vec<ParsedBone> = (0..bones)
        .map(|i| ParsedBone {
            name: format!("b{i}"),
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: [0.0, 0.1, 0.0],
            scale: [1.0; 3],
            parent_index: if i == 0 { -1 } else { (i - 1) as i16 },
            next_sibling: -1,
            flags: 0,
            index: i as i16,
            tag: i as u16,
        })
        .collect();
    let parents = parsed.iter().map(|b| b.parent_index).collect();
    ParsedSkeleton {
        bones: parsed,
        parent_indices: parents,
        ..Default::default()
    }
}

#[test]
#[ignore = "benchmark; run in release with --ignored"]
fn bench_animation_cpu_paths() {
    println!("hardware: {}", hardware_block());

    // Skeleton evaluation on a 512-bone chain (locals supplied, no file I/O).
    let skel = chain_skeleton(512);
    let locals: Vec<Mat4> = (0..512)
        .map(|_| Mat4::from_rotation_translation(Quat::from_rotation_z(0.01), Vec3::new(0.0, 0.1, 0.0)))
        .collect();
    time("evaluate_locals (512 bones)", 200, || {
        let _ = evaluate_locals(&skel, &locals).expect("valid chain");
    });

    // Clip sampling: 64 tracks, 120 keys each, sampled mid-clip.
    let track: Vec<TrsKey> = (0..120)
        .map(|k| TrsKey {
            time: k as f32 / 120.0,
            translation: [k as f32 * 0.01, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        })
        .collect();
    let clip = IndependentClip {
        name: "bench".into(),
        duration: 1.0,
        tracks: vec![track; 64],
    };
    time("sample_clip (64 tracks x 120 keys)", 2_000, || {
        let _ = sample_clip(&clip, 0.5);
    });

    // Skin: 64-slot palette over 20k vertices, four influences each.
    let bones = 64;
    let pose: Vec<Mat4> = (0..bones)
        .map(|i| Mat4::from_translation(Vec3::new(i as f32 * 0.01, 0.0, 0.0)))
        .collect();
    let inv: Vec<Mat4> = pose.iter().map(|m| m.inverse()).collect();
    let palette: Vec<u16> = (0..bones as u16).collect();
    let n = 20_000;
    let positions = vec![[0.5f32, 0.5, 0.5]; n];
    let normals = vec![[0.0f32, 1.0, 0.0]; n];
    let streams = SkinStreams {
        indices: vec![[0, 1, 2, 3]; n],
        weights: vec![[64, 64, 64, 63]; n],
    };
    time("skin_matrices (64 slots)", 2_000, || {
        let _ = skin_matrices(&pose, &inv, &palette).expect("valid palette");
    });
    let mats = skin_matrices(&pose, &inv, &palette).expect("valid palette");
    time("skin_vertices (20k verts, 4 infl.)", 20, || {
        let _ = skin_vertices(&positions, &normals, &streams, &mats).expect("valid streams");
    });
}
