# Roadmap

Target: **RDR2-oriented** Rage-compatible runtime, built bottom-up.
Milestones are proposed slices — not completion estimates or guarantees of
commercial game compatibility.

## v0.1 — Engine foundation

- [x] Modular Rust workspace (`crates/` + `tools/` + `research/`)
- [x] Research database (sources, knowledge map, format index)
- [x] Virtual filesystem (`openrage-vfs`)
- [x] RPF7 parse / list / extract (unencrypted / OPEN)
- [x] RSC7 header probe
- [x] Asset kind map + CLI (`openrage`)
- [x] Runtime host composing subsystem crates
- [x] Synthetic fixtures under `tests/fixtures`
- [ ] Optional user-supplied key provider (keys never committed)

## v0.2 — Asset visualization _(Phase 2 — in progress)_

- [x] ORKB + `rage-research` + MCP + mdBook sources
- [x] RSC virtual page resolve / reader
- [x] YTD/YDR fixture path + normalized textures/meshes
- [x] wgpu headless render + `openrage-viewer`
- [ ] Complete legacy YDR vertex graph parity
- [x] Windowed interactive viewer controls (`--character` WASD / RMB look / Space)
- [x] YBN collision debug draw (semantic AABB overlay; no binary YBN)

## v0.3 — World reconstruction

- [x] YMAP / YTYP load & archetype resolve (semantic JSON fixtures)
- [x] Static environment render of a map slice (`--demo block` + fixture YDR/YDD instances)

## v0.4 — Open-world streaming

- [x] Residency decisions + LOD distance + memory budgets (no async I/O yet)
- [x] Spatial partitioning / sector grid
- [x] Sync load/unload of resident fixture drawables (`sys.streaming-load`)
- [x] Async parallel file prefetch for resident drawables (`tokio::fs` + `spawn_blocking` decode)
- [x] VFS-backed streaming source (loose mounts / OPEN RPF; no decrypt)

## v0.5 — Playable environment

- [x] Capsule character vs fixture AABB solids (`beh.aabb-character-controller` + `openrage sim-character`)
- [x] Windowed camera / input wired to character (`openrage-viewer --character`)
- [x] Basic arcade AABB vehicle + enter/exit (`beh.aabb-vehicle-controller`, `sim-vehicle`, F in `--character`)

## v0.6 — Scripting runtime

- [x] Independent script IR VM (`sys.script-vm`, synthetic JSON — not YSC)
- [x] Native signature registry (pinned ped/anim/task subset)
- [x] Original / synthetic test scripts only (`tests/fixtures/scripts/`, `openrage run-script`)
- [ ] Broader native host surface / multi-thread mission lifecycle
- [ ] YSC research decode (evidence-gated; not invented layouts)

## v0.7 — World simulation

- [x] Ped move-blend-ratio host (`beh.locomotion`, `mbr_demo` script fixture)
- [x] Local wanted level and single-response dispatch eligibility (`sys.wanted-dispatch`, `openrage sim-wanted`)
- [x] Host-driven incident response, moving targets and static obstacle stops (`sys.incidents`, `openrage sim-incident`)
- [x] Optional same-height responder detours around static boxes (`sim-incident --detour`)
- [x] Authored road routing, arcade steering, following and intersection yielding (`sys.road-traffic`, `openrage sim-traffic`)
- [x] Two-lane passing, coordinated pursuit and local animated traffic replay (`sim-traffic --html`)
- [x] Native 3D traffic, signal phases, crosswalk pedestrians and wanted patrol dispatch
- [x] Pedestrian path graphs, local avoidance, live vehicle pursuit and detailed native street geometry
- [x] Oriented vehicle contacts, solid shop footprints, pedestrian detours and street shadow maps
- [ ] Link traffic drivers to incident units and resolve blocked opposing lanes
- [x] Signed clock offsets, pause and timed weather presets (`sys.weather-time`, `openrage sim-weather`)
- [ ] Ped scenarios, ambient traffic generation and viewer presentation
- [ ] Retail timecycle / weather asset decode (evidence-gated)
- [ ] Animation playback (wire clips to viewer / peds)

## v0.8 — Audio control foundation

- [x] Deterministic adaptive-score stem ramps and vehicle engine-loop control values
- [ ] Playback backend, spatialization, and ambient-zone runtime
- [ ] AWC / REL research and decoding (evidence-gated; no invented layouts)

## v1.0 — Standalone engine

Independent open-world runtime with a **documented** compatible feature set —
not a drop-in replacement claim for retail titles.

## Architecture map

```
Graphics (wgpu)     Script VM + natives     Simulation (AI / gameplay)
        \                  |                      /
         \                 |                     /
          ----  openrage-runtime  --------------
                         |
              Resource management & VFS
           RPF · RSC · YDR · YTD · YMAP · YTYP
                         |
              User-supplied / authorized local data
```

Public understanding of each area:
[`research/compatibility/KNOWLEDGE_MAP.md`](../research/compatibility/KNOWLEDGE_MAP.md).
