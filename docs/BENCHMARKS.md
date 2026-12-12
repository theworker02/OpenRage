# Benchmarks (Phase 4)

These are measurements of OpenRAGE's CPU paths on one recorded machine. They are
**not** performance targets, not comparisons with the engine, and not valid for other
hardware.

## Hardware (recorded)

| Item | Value |
|------|-------|
| OS | Windows 10.0.26200, x86_64 |
| CPU | AMD Ryzen 9 9950X 16-Core Processor (16 cores, 32 logical, 4300 MHz nominal) |
| RAM | ~61 GB |
| Toolchain | rustc 1.96.0 (ac68faa20 2026-05-25), cargo 1.96.0 |
| Build | `--release` |
| Power/thermal state | not controlled |

## How to reproduce

```text
cargo test -p openrage-animation --release --test bench_smoke -- --ignored --nocapture
```

The harness is `crates/openrage-animation/tests/bench_smoke.rs`. It uses warm-up plus a
fixed iteration count and an average. It reports no variance.

## Results (single run, this machine)

| Path | Size | Time per iteration |
|------|------|--------------------|
| `evaluate_locals` | 512-bone chain | 27.9 µs |
| `sample_clip` | 64 tracks × 120 keys | 1.75 µs |
| `skin_matrices` | 64 palette slots | 0.44 µs |
| `skin_vertices` | 20,000 vertices, 4 influences | 317 µs |

Implied throughput for `skin_vertices` is roughly 63 M vertices/s on this run, from
one run. The number is not a claim for any scene or any retail asset.

## Not measured yet

- File parse time for drawables, texture dictionaries and clip dictionaries (needs a
  user-supplied asset; the repository carries only synthetic fixtures).
- GPU skinning (no GPU path exists).
- Run-to-run variance. Only one run was recorded.
- Debug-build numbers (the harness prints `build=release` or `build=debug` on each line).

## Known gaps

- Skinning is single-threaded and allocates per call.
- No SIMD. The skin path uses `glam` scalar operations.
