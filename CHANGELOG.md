# Changelog

All notable changes are documented here. OpenRage follows semantic versioning while
it remains pre-1.0: minor versions may add capabilities and refine interfaces;
breaking changes are called out explicitly.

## Unreleased

- Added vehicle and shop contacts, pedestrian detours around stationary vehicles, live shadow mapping and reflective glass. Traffic scenes now specify shop positions with `buildings`. Custom scenes that relied on automatic storefront placement should add explicit footprints.

- Added `--drive` for player-controlled wanted pursuits, pedestrian path routing and avoidance, traffic reaction delays and brake lights. The native street view adds multisampling, articulated walkers, new vehicle bodywork and storefronts.

- Added native 3D traffic playback, signal-controlled queues, crosswalk pedestrians and optional wanted patrols. The viewer now links the existing runtime. Increased the driving model's following distance to keep queued vehicle bodies apart.

- Added two-lane passing, pursuit formations and a standalone animated traffic replay with `sim-traffic --html`. Existing JSON roads default to one lane. Rust code constructing a `Road` directly must supply `lanes`.

- Added `sim-traffic` and `Engine::traffic` for authored directed roads, closures, cruise control, rolling turns, following and predictive yielding. A new synthetic intersection demonstrates a bypass and a disconnected route.
- Shared vehicle motion integration with the manual controller, corrected its zero-yaw documentation and used the exact default quarter turn in `sim-vehicle`.

- Added optional static detours to incident responders. Use `sim-incident --detour` to see the route state. Responders reuse turns between frames and replan after target, geometry or position changes.

- Added dispatch handoff, incident tracking, host-selected responder spawns, per-service unit limits, and target following with static obstacle stops. Replay a fixed target with `sim-incident`.
- Added `EntityStore::despawn` to detach surviving children without removing their live instances.

- Added a local wanted-level queue and police dispatch controls to gameplay and `sim-wanted`. Hosts can consume one request per applied report. Use the separate incident system to spawn responders.

- Simulate signed clock offsets, a paused clock and timed forecast changes with `sim-weather`. Zero duration reports the initial state. Partial frames stop at the requested duration.
- **Rust API change** `WeatherSystem.time_of_day` and `.transition` now use `f64` to reduce accumulated rounding errors. Convert explicitly typed `f32` assignments with `.into()`. Tick inputs and rates remain `f32`. Invalid and nonpositive frame durations no longer count as ticks.

## 0.4.0 - 2026-12-27

- Added 65,536 deterministic binary16 conformance cases for interleaved Half2 and Half4 vertices, checked against Python struct in CI.
- Documented a locked CLI build and single-pattern test replay.

- Added static collision probes and anchor selection to `sim-cinematic`.
- Cinematic shots now track moving targets and restore gameplay when blocked.
- Added software citation metadata.

## 0.3.0 — 2026-12-12

### Added

- Official original Open Frame branding assets and usage guidance.
- Read-only `openrage-api` HTTP service for ORKB search, records, sources, health,
  and OpenAPI discovery.
- Container build for `ghcr.io/theworker02/openrage-api` and a tag-triggered GitHub
  Actions publishing workflow.
- Detailed README setup, workflow, MCP, API, deployment, and release guidance.
- Engine-bound cinematic runtime control and inspector simulation workflow.

### Security and boundaries

- The API binds to loopback by default and only exposes bounded read-only ORKB
  queries.
- No API endpoint exposes arbitrary files, engine control, assets, process access,
  or scripting execution.

### Compatibility

This release remains an independent clean-room research project. It does not claim
commercial-engine parity, broad retail-asset compatibility, or game integration.

## 0.2.0 — 2026-12-11

Initial evidence-gated workspace release with original runtime, research, tooling,
and synthetic-fixture foundations.
