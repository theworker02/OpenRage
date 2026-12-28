<p align="center">
  <img src="docs/brand/openrage-logo.jpeg" width="720" alt="OpenRage logo with gold lettering and red devil faces on black" />
</p>

# OpenRage

[![Workspace checks](https://img.shields.io/github/actions/workflow/status/theworker02/OpenRage/orkb-and-tests.yml?branch=main&style=flat-square&label=workspace%20CI)](https://github.com/theworker02/OpenRage/actions/workflows/orkb-and-tests.yml)
[![Latest release](https://img.shields.io/github/v/release/theworker02/OpenRage?style=flat-square&color=14735C&label=release&sort=date)](https://github.com/theworker02/OpenRage/releases/latest)
[![OpenRage discussions](https://img.shields.io/badge/community-discussions-6443A4?style=flat-square)](https://github.com/theworker02/OpenRage/discussions)

> **Open world systems, examined in daylight.**

**OpenRage** is an independent, clean-room Rust workspace for studying and building
open-world engine technology: resource inspection, streaming, scene assembly,
animation, scripted behaviour, runtime simulation, and presentation systems.

It is deliberately a research-driven engine project—not a launcher, a mod loader,
a game-data downloader, or a promise of commercial-game compatibility. Every
implemented claim is backed by a documented scope, synthetic tests, and an explicit
account of what remains unknown.

Read the [OpenRage article on DEV](https://dev.to/magnexis/openrage-building-an-independent-open-world-research-engine-in-the-open-3682).

| Project signal | Meaning |
| --- | --- |
| **OR** | Original runtime and tooling systems authored in this repository |
| **KB** | OpenRage Knowledge Base (ORKB): sources, confidence, limitations, and implementation links |
| **Synthetic-first** | Tests use project-owned fixtures; no commercial assets belong in this tree |
| **Evidence-gated** | Unknown binary layouts stay unknown until public evidence supports them |

## Table of contents

- [What OpenRage is](#what-openrage-is)
- [What it is not](#what-it-is-not)
- [Project identity](#project-identity)
- [Current capability map](#current-capability-map)
- [Architecture](#architecture)
- [Workspace map](#workspace-map)
- [Quick start](#quick-start)
- [Installation and everyday use](#installation-and-everyday-use)
- [Public knowledge API](#public-knowledge-api)
- [Common workflows](#common-workflows)
- [OpenScript: internal authored scripting](#openscript-internal-authored-scripting)
- [Animation, locomotion, and vehicles](#animation-locomotion-and-vehicles)
- [Audio-control foundation](#audio-control-foundation)
- [Research and clean-room practice](#research-and-clean-room-practice)
- [Compatibility language](#compatibility-language)
- [Testing and quality gates](#testing-and-quality-gates)
- [Documentation guide](#documentation-guide)
- [Contributing](#contributing)
- [Security and responsible use](#security-and-responsible-use)
- [Releases](#releases)
- [Roadmap](#roadmap)
- [Citation](#citation)
- [License](#license)

## What OpenRage is

OpenRage is a local-first engineering project that turns public, legitimate
technical knowledge into an original, inspectable implementation. Its goal is to
develop the kinds of systems an open-world runtime needs while preserving an honest
boundary between:

1. **Verified format facts** — publicly documented fields, resource structures, or
   signatures that are recorded in ORKB with source lineage.
2. **Original OpenRage design** — APIs, simulation rules, scheduling policies,
   authored sample assets, tooling UX, and runtime architecture built here.
3. **Unresolved research** — formats and behaviours that are deliberately left
   unsupported rather than guessed.

The result is a foundation for original worlds and tooling, with useful
interoperability research where it can be responsibly supported. It is designed for
people who want to understand how large worlds are composed without treating a
commercial game executable as a library or a source of assets.

## What it is not

OpenRage does not:

- contain, download, decrypt, redistribute, or bundle commercial game assets;
- attempt to circumvent encryption, authentication, anti-cheat, or access controls;
- target online services or live-process modification;
- claim to be a drop-in engine replacement for Rockstar Games products;
- decode unsupported `.ysc`, AWC, REL, or compressed YCD sequence data;
- treat a green synthetic test as proof of retail compatibility;
- copy code from external research tools whose license does not allow it.

Rockstar Games, RAGE, Grand Theft Auto, and Red Dead Redemption are trademarks of
their respective owners. OpenRage is independent and unaffiliated.

## Project identity

The OpenRage identity is intentionally technical, calm, and inspectable. We favor
clear evidence over theatrical reverse-engineering language, dense developer tools
over generic dashboards, and original systems over imitation.

### Brand principles

- **Daylight over mystique.** Show limits, provenance, and failure states.
- **Systems over screenshots.** The central artifact is a reproducible toolchain.
- **Original by construction.** Names, code, fixtures, and interfaces are authored
  for OpenRage.
- **Precision over hype.** “Tested” means tests exist; it does not mean parity.
- **Local ownership.** Workspaces, fixtures, and inspection output remain under the
  developer’s control.

The [primary logo](docs/brand/openrage-logo.jpeg) appears above and in the
Rust documentation for every workspace package. Use **OpenRage** in prose
and `openrage-*` for crate names.

## Current capability map

The workspace is at **v0.2 / Phase 4 in progress**. This table reports actual scope,
not an aspiration checklist.

| Area | Current capability | Boundary |
| --- | --- | --- |
| Research | ORKB records, source catalog, SQLite FTS search, evidence checker, read-only MCP | Source records are not code licenses |
| Archives | RPF7 inspection for unencrypted/OPEN archives | No decryption or Enhanced archive support |
| Resources | RSC7 headers, page mapping, virtual pointer work | Only documented/implemented paths |
| Assets | Fixture-led YDR/YDD/YFT/YTD normalization; Gen9 texture probe | Incomplete retail graph coverage |
| World | Semantic YMAP/YTYP resolution, bounded XML vehicle metadata subset, fixture AABB debug, and legacy-YFT anchor adapter | No general binary metadata parser |
| Live entities | Original immutable-archetype / mutable-instance store, health, flags, and attachment contracts | No retail entity, vehicle-layout, or IK compatibility claim |
| Streaming | Sector grid, LOD/budget decisions, sync and async fixture loading | No retail streaming parity |
| Host adapters | Engine-neutral contracts and explicit fixed/frame coordinator for standalone or embedded hosts | No Unity/Unreal plugin yet |
| Rendering | wgpu headless rendering, skins, skeleton overlay, GPU/CPU reference comparison | Not a deferred RAGE renderer |
| Atmosphere | Shared viewport/reflection/probe atmosphere controls with validated scattering estimates | No volumetric GPU pass, cloud simulation, or visual-parity claim |
| Animation | Original clip sampling, skeleton evaluation, skinning, locomotion clip selection | YCD compressed sequences unsupported |
| Animal locomotion | Original gait/temperament and stop-match intent for authored animal clips | No horse AI, foot IK, motion matching, or retail data |
| Simulation | Capsule/AABB character, arcade vehicles, directed roads, traffic yielding, weather, clock, task/locomotion hosts | Not a production physics or AI suite |
| Character response | Original hit zones, armor/health, active-balance intent, ragdoll/recovery state, and AI task handoff | No articulated solver, IK, Euphoria, gore, or retail-ped parity |
| Native physics | Optional, pinned Bullet source build behind `bullet-backend` | Minimal sphere-world bridge; no private-engine wrapper claim |
| Cinematic director | Idle/manual cinematic policy, shot validation hooks, letterbox/HUD output, auto-cruise intent | No renderer, HUD, road graph, or proprietary camera implementation |
| Live edit | Local typed tuning registry, validation, snapshots, debug-overlay state | No remote UI, game attachment, or asset-authoring suite |
| Vehicle damage | Original zone deformation, glass state, detachable-part, and debris-handoff controls | No vertex deformation, metadata parsing, or retail crash parity |
| Scripting | Synthetic IR VM, cooperative mission programs, typed native boundary, OpenScript compiler | Not a `.ysc` runtime or validator |
| Audio | Adaptive stem control, engine-loop parameters, optional one-source virtual voice plan | No playback, AWC/REL decoder, or spatial mixer |

The canonical source of implementation confidence is the relevant record under
[`orkb/records/`](orkb/records/), not this summary table.

## Architecture

```text
                         ┌───────────────────────────┐
                         │        Tools & CLIs        │
                         │ inspect · viewer · research│
                         └─────────────┬─────────────┘
                                       │
┌──────────────────────────────────────▼─────────────────────────────────────┐
│                            openrage-runtime                                 │
│  explicit frame scheduling: script-owned work  →  game-owned simulation     │
└─────┬─────────────┬────────────┬──────────────┬──────────────┬─────────────┘
      │             │            │              │              │
┌─────▼────┐ ┌──────▼─────┐ ┌────▼─────┐ ┌──────▼─────┐ ┌──────▼─────┐
│ scripting│ │ animation  │ │ physics  │ │ streaming  │ │ audio ctrl  │
│ IR / DSL │ │ skin / gait│ │ sim host │ │ residency  │ │ mix values  │
└─────┬────┘ └──────┬─────┘ └────┬─────┘ └──────┬─────┘ └──────┬─────┘
      │             │            │              │              │
      └─────────────┴────────────┴───────┬──────┴──────────────┘
                                          │
                  ┌──────────────────────▼──────────────────────┐
                  │ core · VFS · RPF · RSC · assets · world · KB │
                  └─────────────────────────────────────────────┘
```

The runtime explicitly exposes `tick_scripts()` and `tick_gameplay()`. Scripts
operate through a typed host surface; they do not own renderer, audio, archive, or
simulation state directly. This makes scheduling and permission boundaries clear
for future editor, server, and test harness frontends.

The cinematic director follows the same boundary. A frontend supplies input,
context, target state, and a collision-query implementation to
`Engine::tick_cinematic()`; it receives declarative camera, HUD, letterbox, and
optional auto-cruise output. No host scene or player controller is mutated by the
runtime without the frontend choosing to consume that output.

## Workspace map

```text
OpenRage/
├── crates/
│   ├── openrage-assets/       Resource and normalized asset work
│   ├── openrage-animation/    Skeletons, clips, skinning, locomotion presentation
│   ├── openrage-audio/        Backend-neutral adaptive and engine audio controls
│   ├── openrage-ai/           Task and move-blend-ratio hosts
│   ├── openrage-render/       wgpu-oriented rendering support
│   ├── openrage-runtime/      Explicit system composition and frame scheduling
│   ├── openrage-script/       IR VM, typed native host, internal OpenScript compiler
│   ├── openrage-streaming/    LOD, sectors, budgets, loading lifecycle
│   └── ...                    Core formats, VFS, physics, world, interop, ORKB
├── docs/                      Product, research, design, audit, and safety docs
├── orkb/                      Evidence records and source provenance
├── research/                  Specifications, compatibility notes, synthetic fixtures
├── tests/fixtures/            Project-authored test inputs only
└── tools/                     `openrage-*` command-line applications
```

## Quick start

### Prerequisites

- Rust **1.85** or later (the workspace uses the Rust 2024 edition)
- A supported graphics environment for interactive viewer use; headless tests are
  still useful on systems without a discrete GPU
- No commercial game installation is required for the synthetic workflows below

### Clone and verify

```bash
git clone https://github.com/theworker02/OpenRage.git
cd OpenRage
cargo build --locked
cargo run --locked -p openrage-inspect -- --help
```

The default build produces the inspector and research CLI. It needs a native
C/C++ toolchain for bundled SQLite. On Windows use Visual Studio Build Tools
with Desktop development with C++. The default build skips the optional
Bullet submodule. Once dependencies are cached, add `--offline` to Cargo commands.

### Verify your checkout

```bash
python tests/half_vertices.py
cargo test --locked --workspace -- --test-threads=1
cargo run -p openrage-research -- validate
cargo run -p openrage-research -- evidence-check
```

### Explore the research catalog

```bash
cargo run -p openrage-research -- index
cargo run -p openrage-research -- search rsc7
cargo run -p openrage-research -- show sys.script-vm
cargo run -p openrage-research -- show sys.audio-control
```

### Generate or inspect synthetic assets

```bash
cargo run -p gen-fixtures
cargo run -p openrage-viewer -- --headless-png out.png
cargo run -p openrage-viewer -- --demo skin --skin-gpu --headless-png docs/images/viewer-gpu-skin.png
cargo run -p openrage-viewer -- --demo skin --skin-gpu --animation-time 0.5 --headless-png docs/images/viewer-animation-sample.png
cargo run -p openrage-inspect -- export-gltf --demo skin -o skin.glb
cargo run -p openrage-inspect -- resolve-world tests/fixtures/world/openrage_block.json
```

Import `skin.glb` in Blender, Unreal, or Unity through the documented
[glTF interoperability path](docs/INTEROP.md). The generated content is synthetic.

### Start the read-only knowledge MCP server

```bash
cargo run -p openrage-mcp -- --orkb orkb
```

It exposes research and specification data only. It does not grant arbitrary file,
process, or game access.

## Installation and everyday use

### Choose an entry point

OpenRage has three practical entry points. Choose the one that matches your job;
they operate over the same versioned source tree and ORKB records.

| If you need to… | Start with | Why |
| --- | --- | --- |
| inspect a fixture, resource header, world manifest, or authored script | `openrage-inspect` | stable CLI output for local investigation |
| query research evidence from an AI client or editor | `openrage-mcp` | local stdio MCP server with narrowly scoped tools |
| query records from a browser, service, or automation | `openrage-api` | read-only HTTP/JSON surface |
| experiment with runtime policy | `openrage-runtime` and `openrage-inspect` | original engine systems with synthetic tests |

### Build the tools

```bash
# Build the normal developer surface.
cargo build -p openrage-inspect -p openrage-research -p openrage-mcp -p openrage-api

# See a tool’s available commands and options.
cargo run -p openrage-inspect -- --help
cargo run -p openrage-research -- --help
cargo run -p openrage-api -- --help
```

Rust 1.85 or later is required because the workspace uses the 2024 edition. The
first build downloads Rust dependencies. No game installation, account, executable,
or external game data is needed or requested.

### A normal research session

```bash
# 1. Validate the evidence store before relying on it.
cargo run -p openrage-research -- validate
cargo run -p openrage-research -- evidence-check

# 2. Search a topic and inspect the record behind a result.
cargo run -p openrage-research -- search cinematic
cargo run -p openrage-research -- show sys.cinematic-director

# 3. Exercise a documented original system with synthetic inputs.
cargo run -p openrage-inspect -- sim-cinematic --idle-seconds 1 --seconds 2
```

### Run a native 3D intersection

![OpenRage native traffic scene with patrol cars and pedestrians at a red light](docs/images/traffic-city.png)

```sh
cargo run --locked -p openrage-viewer -- --traffic tests/fixtures/world/traffic_city.json --wanted 3
```

Watch the walkers clear the zebra crossings, the patrol activate after five seconds and eastbound traffic leave on green. Press **Space** to pause, **Tab** to switch cars, **C** to clear wanted status and **Esc** to quit. Hold the right mouse button to orbit and scroll to zoom. Omit `--wanted 3` to compare ordinary traffic.

### Drive the pursuit target

```sh
cargo run --locked -p openrage-viewer -- --traffic tests/fixtures/world/traffic_city.json --drive --wanted 3 --distance 18
```

Use **W/S** for throttle and brake/reverse, **A/D** to steer. The player starts in the white car. The lead patrol follows its live movement after dispatch and backup tracks the lead. **C** releases the patrol while you keep driving. Ten sidewalk pedestrians plan paths around the block alongside the two signal-controlled walkers. The storefront walls and other cars stop your vehicle on contact. Street furniture remains decorative.

Try parking across the south sidewalk between the two western corners. Walkers can turn back and use the path through the grass. Move the car to reopen the sidewalk. The native viewer also draws moving sun shadows, rotating wheels, sky reflections and textured pavement.

### Watch an overtake and a police pursuit

```sh
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_pursuit.json --seconds 12 --html pursuit.html
```

Open the new `pursuit.html` locally and press **Play**. Follow car 2 as it passes car 1, or switch to backup 12 to watch two units settle into formation behind target 10. Scrub the timeline to inspect speeds, lane changes and completed passes. Choose a fresh filename for each export.

### Drive a synthetic intersection

Two vehicles approach the same junction. One yields, the other turns, and both reach their destinations. Close node 2 to send car 10 along the northern bypass and leave car 20 without a route.

```sh
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_crossing.json --seconds 20
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_crossing.json --seconds 0 --close 2
```

The [road and traffic guide](research/specifications/road-traffic.md) explains the scene format, movement rules and limitations. This headless replay uses project-authored data.

### Dispatch responders

Run a [responder simulation](research/specifications/incidents.md) using only synthetic data. The first responder travels 28 units and stops two units short of its destination. The second encounters a solid box near x = 0.5. The CLI prints the live entity's final position and remaining distance.

```sh
cargo run -p openrage-inspect -- sim-incident
cargo run -p openrage-inspect -- sim-incident --start 0,2,0.5 --target 4,2,0.5 --radius 0 --bounds tests/fixtures/world/openrage_block_bounds.json
```

Add `--detour` to the second command to let the patrol route around the box.
Use `--speed 1 --seconds 1` to inspect the first turn. At five seconds the same
patrol reaches the target. The [routing guide](research/specifications/incidents.md#static-detours)
explains the limits and route states.

Inspect a [wanted report](research/specifications/wanted-dispatch.md) with no game assets. The first run shows a roadblock request waiting. The second shows it ready for a host to consume. This simulator does not spawn responders.

```sh
cargo run -p openrage-inspect -- sim-wanted --level 4 --service 8 --delayed --seconds 14
cargo run -p openrage-inspect -- sim-wanted --level 4 --service 8 --delayed --seconds 15
```

Try the [clock and weather simulator](research/specifications/weather-time.md) without game assets. This crosses midnight by one second, freezes the new time and fades into thunder over three real seconds.

```sh
cargo run -p openrage-inspect -- sim-weather --hour 23 --minute 59 --second 59 --add-seconds 2 --paused --weather THUNDER --blend-seconds 3 --seconds 3
```

When changing code, read the linked ORKB record and specification first. If the
record says a behavior or binary detail is unknown, leave it unsupported until
public evidence and an original, bounded implementation exist.

### Configure a local editor or AI client

`openrage-mcp` uses newline-delimited JSON-RPC on standard input/output. A typical
client command is:

```text
openrage-mcp --orkb /absolute/path/to/OpenRage/orkb
```

The MCP server is read-only. It accepts structured knowledge queries and does not
provide shell execution, filesystem browsing, HTTP fetches, asset extraction, or
live-game attachment. See the tool's `--help` output and the ORKB records for the
available query vocabulary.

## Public knowledge API

OpenRage includes a public, read-only HTTP API for ORKB consumers. It exposes the
project’s own research catalog—not a remote-control API for a game engine.

```bash
# Local by default: listens on http://127.0.0.1:8080
cargo run -p openrage-api -- --orkb orkb

# In a second terminal:
curl http://127.0.0.1:8080/healthz
curl "http://127.0.0.1:8080/v1/search?q=audio&limit=5"
curl http://127.0.0.1:8080/v1/records/sys.cinematic-director
```

The supported endpoints are `/healthz`, `/v1/search`, `/v1/records/{id}`,
`/v1/sources/{id}`, and `/openapi.json`. Requests are bounded: query text is
limited to 200 characters, result limits are capped at 50, and record IDs accept a
small ASCII character set. Every response is JSON and errors use a stable
`error.code` / `error.message` envelope.

For self-hosting, build or pull the `openrage-api` container from GitHub Container
Registry after a release. A GitHub Package is a distributable container image, not
a hosted public endpoint; deploy it behind your own TLS, rate-limit, monitoring,
and update policy. Full endpoint, container, and deployment guidance is in
[`docs/HTTP_API.md`](docs/HTTP_API.md).

## Common workflows

### Check a change before committing

```bash
cargo fmt --check
cargo test --locked --workspace -- --test-threads=1
cargo run -p openrage-research -- validate
cargo run -p openrage-research -- evidence-check
```

Run targeted tests while iterating:

```bash
cargo test -p openrage-animation
cargo test -p openrage-audio
cargo test -p openrage-script
cargo test -p openrage-runtime
```

### Investigate an evidence record

```bash
cargo run -p openrage-research -- show beh.locomotion
cargo run -p openrage-research -- show fmt.ycd.legacy.gta5
```

Before changing an existing subsystem, read its record, its `depends_on` chain, its
sources, and its linked specification. The AGENTS guide makes this a repository
rule, not a suggestion.

### Run a synthetic script fixture

```bash
cargo run -p openrage-inspect -- run-script tests/fixtures/scripts/mbr_demo.json --seconds 1
```

Script fixtures use OpenRage’s synthetic IR. They do not represent a decoded retail
script format.

### Compile an authored OpenScript program

```bash
cargo run -p openrage-inspect -- compile-script tests/fixtures/scripts/pace.ors
cargo run -p openrage-inspect -- compile-script tests/fixtures/scripts/pace.ors --run --seconds 1
```

This command reads only the OpenRage-authored source file, validates calls against
the pinned signature snapshot, and emits or runs synthetic IR locally.

### Inspect bounded vehicle metadata and fragment anchors

```bash
cargo run -p openrage-inspect -- import-vehicle-meta tests/fixtures/metadata/openrage_vehicles.meta
cargo run -p openrage-inspect -- import-yft tests/fixtures/legacy_frag.yft --archetype or_vehicle
```

`import-vehicle-meta` accepts a small, documented XML field set and keeps unknown
flag text opaque. `import-yft` reuses the legacy YFT reader only to create original
OpenRage `bone_tag_<number>` attachment anchors. Neither command is a general
metadata importer or a claim of commercial-game compatibility.

### Exercise cinematic policy without a renderer

```bash
# Enter idle cinematic mode after one simulated second.
cargo run -p openrage-inspect -- sim-cinematic --idle-seconds 1 --seconds 2

# Request manual cinematic mode and observe the host-owned auto-cruise intent.
cargo run -p openrage-inspect -- sim-cinematic --manual --on-path --seconds 0.1

# Aim from beside the crate. The wide shot stops before its near face.
cargo run -p openrage-inspect -- sim-cinematic --manual --seconds 1 --anchor=-1,2,0.5 --bounds tests/fixtures/world/openrage_block_bounds.json
```

Without bounds the scene is empty. With the fixture above, the camera stops
near x = 0.15 instead of x = 8. Move the anchor inside the crate with
`--anchor=1,2,0.5` to see the director restore gameplay. The inspector accepts
4 to 1000 Hz and up to one million steps. See the [camera specification](research/specifications/cinematic-director.md)
for the collision approximation and host responsibilities.

## OpenScript: internal authored scripting

**OpenScript** is a compact, deliberately non-stable language for programs authored
inside OpenRage. It compiles into `ScriptProgram`, the existing synthetic VM IR.
It gives contributors a readable authoring surface while preserving an explicit
boundary between authored behaviour and the engine’s typed host APIs.

```text
program pace

push ped 1
push float 1.0
call SET_PED_DESIRED_MOVE_BLEND_RATIO
wait 50
halt
```

OpenScript currently supports:

- `program <name>` declarations;
- typed literal pushes: `int`, `float`, `bool`, `ped`, `entity`, `hash`, `string`;
- `call <NATIVE_NAME>` with static arity and type checks against the pinned registry;
- `wait <milliseconds>` cooperative yielding;
- `halt` program completion; and
- `#` comments.

It rejects unknown instructions, unknown native names, stack underflow, and typed
call mismatches before a program reaches the VM. That is validation of
**OpenRage-authored source code against OpenRage’s documented native contracts**.
It is not a validator, decompiler, compiler, or compatibility layer for Rockstar
script bytecode.

The detailed grammar and boundary are documented in
[`research/specifications/openscript.md`](research/specifications/openscript.md).

## Animation, locomotion, and vehicles

OpenRage separates simulation intent from presentation:

1. The AI host tracks a per-ped desired/current move-blend ratio (MBR).
2. The runtime can map an MBR band into a semantic locomotion state.
3. The animation layer advances a normalized gait phase and selects an
   OpenRage-authored idle, walk, run, or sprint clip.
4. A renderer or viewer may sample the selected clip against a compatible skeleton.

The selector is **rig-agnostic**. A biped, horse, or other animal can bind its own
authored clips to those semantic slots. This shares an original state-machine
abstraction; it does not claim that any retail character, horse, or animation graph
uses the same data structures or thresholds.

The current presentation slice supports one selected actor at a time. Multi-actor
blend graphs, foot planting, slope adaptation, turn-in-place, root motion, animal
gait semantics, and authored transition graphs remain future work.

Vehicle simulation currently remains an arcade/AABB-oriented foundation. It is not
a recreation of commercial handling, tire, suspension, drivetrain, or collision
systems.

## Audio-control foundation

`openrage-audio` is intentionally backend-neutral. It emits deterministic control
values; it does not decode, mix, spatialize, or output sound yet.

### Adaptive score controls

An `AdaptiveScore` owns named stems with current and target gains. The enabled audio
host moves those gains using configurable attack and release ramps. A future mixer
can consume that state without allowing audio-thread timing to alter gameplay.

### Engine loop controls

`EngineLoopProfile` turns a finite RPM/throttle input into normalized idle, cruise,
and redline gains plus a pitch multiplier. `EngineVoicePlan` can optionally derive
three virtual playback voices from **one OpenRage-authored source identifier**.
That design is useful when an application wants layered rev behaviour without
requiring three source files.

This is an original implementation option. It makes no claim about the number of
sources, buffers, slices, DSP stages, or mixing strategy used by any commercial
engine. There is no AWC/REL parsing, output backend, ambient-zone system,
occlusion model, beat grid, or spatial mixer in scope yet.

## Research and clean-room practice

OpenRage is not a “reimplement whatever looks plausible” project. It uses a small
evidence protocol to keep research useful and legally/technically honest.

### ORKB

Each relevant capability has an ORKB YAML record with fields such as:

| Field | Purpose |
| --- | --- |
| `status` | Draft, implemented, tested, research, or another scoped state |
| `confidence` | Evidence quality—not a measure of code completeness |
| `sources` | Public sources and their lineage |
| `depends_on` | Prerequisite records to inspect before extending behaviour |
| `impl_paths` | Exact local implementation files |
| `limitations` | Explicit unsupported or unverified boundaries |

The checker fails when claims, implementation paths, tests, specs, or confidence
rules drift apart. Run it with:

```bash
cargo run -p openrage-research -- evidence-check
```

### Contribution rules

Before implementing a meaningful change:

1. Read the applicable ORKB record and source records.
2. Follow the dependency chain and verify whether prerequisites are actually ready.
3. Avoid filling format gaps with invented offsets, flags, or behavioural constants.
4. Build the smallest testable vertical slice with original/synthetic fixtures.
5. Update records, specifications, limitations, and relevant tests together.

The complete rules are in [`AGENTS.md`](AGENTS.md) and the project-wide policy in
[`docs/CLEANROOM.md`](docs/CLEANROOM.md).

### Asset policy

Keep this repository free from:

- proprietary models, textures, animations, audio, scripts, keys, and archives;
- decrypted or otherwise access-controlled data;
- executable patches, hooks, process-memory readers, or multiplayer targeting;
- copied source code from tools whose license does not permit reuse.

When testing user-owned local data becomes appropriate, it must be an explicit,
opt-in, read-only workflow documented outside the repository’s committed fixtures.

## Compatibility language

OpenRage documentation uses careful terms.

| Phrase | Meaning |
| --- | --- |
| **Independent design** | An original OpenRage choice; it may solve a similar class of problem but is not a parity claim |
| **Implemented** | Code exists for the narrow, documented scope |
| **Tested** | Automated tests cover the documented implementation, usually with synthetic fixtures |
| **Publicly documented** | Public material describes an interface or concept; it may still be unimplemented here |
| **Unknown** | No adequate evidence or supported implementation exists |
| **Compatibility verified** | Authorized differential validation against an original target—currently no blanket claims |

If a document seems stronger than its ORKB record, the ORKB record wins. Please file
an issue with the record ID and the conflicting text.

## Testing and quality gates

The project’s test strategy aims to catch real integration drift without pretending
that fixtures are a commercial-engine oracle.

| Layer | Examples |
| --- | --- |
| Unit tests | animation sampling, skinning, audio control ramps, VM/DSL validation |
| Integration tests | synthetic script fixtures, VFS/RPF/RSC paths, asset normalization |
| Vertex conformance | [65,536 independent input cases](tests/README.md) across the Half2 and Half4 decoder paths, using Python 3.9+ |
| Reference tests | CPU/GPU skinning comparison and deterministic fixture expectations |
| Knowledge checks | ORKB validation and evidence consistency rules |
| Manual smoke checks | viewer output and explicit, lawful local workflows when enabled |

The current focused command set is:

```bash
cargo test -p openrage-animation
cargo test -p openrage-audio
cargo test -p openrage-script
cargo test -p openrage-runtime
cargo run -p openrage-research -- evidence-check
```

Global formatting may surface pre-existing drift in a developing worktree. Format
only the files you intentionally change unless undertaking a separately reviewed
formatting sweep.

## Documentation guide

| Need | Read |
| --- | --- |
| Project rules and clean-room constraints | [`AGENTS.md`](AGENTS.md), [`docs/CLEANROOM.md`](docs/CLEANROOM.md) |
| Current implementation order | [`docs/RAGE_IMPLEMENTATION_ORDER.md`](docs/RAGE_IMPLEMENTATION_ORDER.md) |
| Milestones | [`docs/ROADMAP.md`](docs/ROADMAP.md) |
| Current evidence gaps | [`docs/PHASE4_FIDELITY_AUDIT.md`](docs/PHASE4_FIDELITY_AUDIT.md), [`docs/PHASE4_BLOCKERS.md`](docs/PHASE4_BLOCKERS.md) |
| Public compatibility boundary | [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) |
| Interchange with DCC/game tools | [`docs/INTEROP.md`](docs/INTEROP.md) |
| Script source language | [`research/specifications/openscript.md`](research/specifications/openscript.md) |
| Audio-control scope | [`research/specifications/audio-control.md`](research/specifications/audio-control.md) |
| Brand and writing direction | [`docs/BRAND.md`](docs/BRAND.md) |
| HTTP knowledge-query API | [`docs/HTTP_API.md`](docs/HTTP_API.md) |
| Maintainer release process | [`docs/RELEASING.md`](docs/RELEASING.md) |
| Release history | [`CHANGELOG.md`](CHANGELOG.md) |
| Vulnerability reporting | [`SECURITY.md`](SECURITY.md) |

## Contributing

Contributions are welcome when they preserve the project’s evidence standard.

1. Fork and create a focused branch.
2. Read the record(s) affected by your change.
3. Keep format research, original implementation, fixtures, tests, and docs in sync.
4. Add or update an ORKB limitation for material uncertainty.
5. Run the applicable test and evidence commands.
6. Describe what was implemented, what was tested, and what remains unsupported.

Avoid large unrelated refactors, unsupported format guesses, commercial assets, and
claims that a subsystem “works like” a particular commercial game. Good issues and
pull requests name the subsystem and ORKB ID they affect.

## Security and responsible use

OpenRage is intended for original projects, lawful research, and user-controlled
local tooling. Security-sensitive boundaries are designed conservatively:

- parsers should validate untrusted input before allocating or indexing;
- archive and asset workflows should not decrypt or bypass access controls;
- scripting is typed and capability-limited by the host surface;
- future connectors or editors should ask for approval before destructive actions;
- logs and fixtures must not contain secrets, keys, tokens, or private assets.

Please report a suspected vulnerability privately to the repository owner rather
than opening a public exploit issue. See the future `SECURITY.md` process once it is
established; until then, use GitHub’s private vulnerability reporting if enabled.

## Releases

OpenRage releases are tagged source/tooling snapshots with explicit scope—not claims
of compatibility parity. Release notes identify original systems, public API and CLI
changes, the verification commands run, and known limitations. See
[`CHANGELOG.md`](CHANGELOG.md) for release history and
[`docs/RELEASING.md`](docs/RELEASING.md) for the maintainer checklist.

The read-only knowledge API container is published on a release tag to GitHub
Container Registry as `ghcr.io/theworker02/openrage-api:<tag>`. Package visibility
is configured in GitHub; a container image is downloadable distribution, not a
hosted service or a promise of public uptime.

## Roadmap

The project roadmap is a sequence of evidence-gated capabilities, not a release
promise. Current themes include:

1. strengthen resource and normalized-asset tooling;
2. deepen world streaming and scene reconstruction with synthetic fixtures;
3. bind authored animation clips to multiple presentation actors;
4. grow the OpenScript compiler and VM without becoming a retail bytecode tool;
5. add a pluggable, original audio output backend after control semantics are stable;
6. explore AWC/REL only when independently supported by public format evidence;
7. improve original-world authoring and glTF interchange.

See [`docs/ROADMAP.md`](docs/ROADMAP.md) for milestone detail and
[`docs/RAGE_IMPLEMENTATION_ORDER.md`](docs/RAGE_IMPLEMENTATION_ORDER.md) for the
research constraints behind the sequence.

## Citation

If you use OpenRage in research, cite **OpenRage contributors, OpenRage**
and include the release or commit you used. See [CITATION.cff](CITATION.cff)
for machine-readable metadata. Cite upstream research separately using the
sources linked from each [knowledge record](orkb/records).

## License

OpenRage is dual-licensed under **MIT OR Apache-2.0**. See
[`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE).

External research sources retain their own licenses and terms. Citation in ORKB does
not grant permission to copy, redistribute, or embed their implementation.
