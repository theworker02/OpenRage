# Phase 4 fidelity audit

**Date:** 2026-11-25  
**Scope:** Full workspace inventory for character/animation work.  
**Rule:** Evidence confidence ≠ implementation status. Nothing here claims retail compatibility.

## Classification legend

| Class | Meaning |
|-------|---------|
| Unknown | No usable public contract yet |
| Speculative | Structs/stubs without binary corroboration |
| Publicly documented | External docs/talks exist; OpenRage may not implement |
| Corroborated | ≥2 independent public sources or CW + corroborator |
| Independently implemented | Original OpenRage code matching a recorded contract |
| Reference-tested | Automated tests on synthetic/ORAF fixtures |
| Compatibility verified | Authorized differential vs original engine — **none yet** |

## Subsystem rollup

| Subsystem | Impl | Evidence class |
|-----------|------|----------------|
| RPF7 OPEN/NONE | Tested | Corroborated + Reference-tested |
| RSC7 header/pages/VA | Tested | Corroborated + Reference-tested |
| YDR/drawable graph | Functional (fixtures) | Corroborated + Independently implemented |
| YTD + Gen9 probe + mips | Functional | Corroborated + Reference-tested |
| YDD | Functional | Corroborated + Independently implemented |
| YFT bones/phys children | Functional | Corroborated + Independently implemented |
| ShaderFX SPS vectors | Functional | Corroborated + Independently implemented |
| Norm mesh/tex/mat + wgpu | Functional | Independently implemented + Reference-tested |
| VFS | Functional | Independently implemented |
| ORKB / rage-research / MCP | Functional | Independently implemented |
| YMAP/YTYP/YBN | Serde stubs | Speculative / Publicly documented |
| Streaming / physics | Tick stubs | Unknown |
| Script | Synthetic IR VM + typed host surface | Independently implemented + Reference-tested |
| Audio | Deterministic score/engine control values; no playback | Independently implemented + Reference-tested |
| Natives (ped/anim/task signatures) | Signature registry + call checks | Publicly documented (one community lineage) |
| AI script task scheduler | Independent design, tested | Publicly documented contracts only |
| Animation host | Was stub → Phase 4 slice | See below |
| Skeleton / YCD / skinning / tasks / locomotion | New Phase 4 research+impl | Partial |

## Character / animation gaps (start of Phase 4)

| Area | Before | Phase 4 start |
|------|--------|----------------|
| Drawable `SkeletonPointer` @0x18 | Ignored | Parser + fixture |
| Bone hierarchy / bind poses | Absent | Spec + parse |
| YCD ClipDictionary | Extension only | Header map walk (no sequence decode) |
| Skinning weights | Absent | Decoded beside Mesh (`fmt.skin-streams.gta5`, medium); palette meaning unresolved |
| Clip sequence compression | Absent | Explicit unsupported |
| Ped tasks / natives | Empty registry | Research contracts only |
| Locomotion / Euphoria | Absent | Research specs; no claim |

## Debt / inaccuracy to correct

1. `fmt.drawable.gta5` listed frag name `@0x130` as unimplemented — **false**; YFT uses it.
2. Docs still say “Phase 2” while YDD/YFT/shader work landed.
3. Runtime hosts beyond VFS are counters — must not be presented as engine fidelity.
4. Gen9 ShaderFX ParamInfos deferred — do not imply material parity.
5. No Compatibility verified rows until Observer + authorized install exist.

## Evidence enforcement (added after the first audit)

`rage-research evidence-check` enforces the AGENTS.md rules as errors. It fails on:
implemented or tested records without impl files, spec files or limitations;
`tested` records without a `#[test]`; placeholder macros in implementation files;
`high` or `corroborated` confidence without two distinct lineage roots; unknown records
marked implemented; and parity phrases in titles or summaries.

The first run found seven problems, all fixed in ORKB rather than by relaxing the rule:
`compat.profiles` (implemented with no code; now draft), `norm.mesh` and `norm.texture`
(high, no limitations; now medium with limitations), and `fmt.rsc7.page-flags` and
`fmt.rsc7.virtual-pointers` (high with one lineage; now medium).

Confidence was also lowered for `fmt.ycd.legacy.gta5` and `fmt.skeleton.gta5`
(high → medium), because the evidence is one public reader plus synthetic fixtures.

## Phase 4 continuation status

| Item | State |
|------|-------|
| Skin streams + palette (`fmt.skin-streams.gta5`) | Implemented; medium; synthetic tests only |
| CPU skinning reference (`beh.skinning-cpu-reference`) | Implemented; medium |
| Skeleton evaluation (topological, cycle-checked) | Tested |
| Differential verification scaffold (`exp.observer-skin-bind-pose`) | Scaffold implemented; observer comparison **pending** |
| Benchmarks | Recorded in `docs/BENCHMARKS.md` (one run, one machine) |
| Evidence gate in CI | Workflow runs tests, validate and evidence-check |
| Palette meaning (`unk.skin-palette-bone-id`) | Resolved: bone array position (CodeWalker line-level + primase-gta); out-of-range disables the skin |
| Skeleton stored matrices | Parser fixed: local Column4 kept as `transform_unk`, inverse-bind M44 restored; bind pose composed from TRS |
| User-file validation | `openrage validate-skin <ydr/yft/ydd>`: internal consistency only; engine comparison **pending** |
| GPU skinning (`beh.skinning-gpu`) | Tested vs CPU reference; viewer path via `--demo skin --skin-gpu` (compute→readback→upload; synthetic demo) |
| Viewer skeleton overlay | `--skeleton`; screenshot `docs/images/viewer-skeleton-overlay.png` (synthetic rig) |
| FORMATS.md | Status table from ORKB; drift is an evidence-check error |
| Natives (`native.ped-anim-task-contracts`) | 37 pinned signatures + typed call checks; no behaviour |
| Tasks (`beh.task-scheduler`) | Independent design honouring documented status/sequence contracts; confidence low |
| Locomotion (`beh.locomotion`) | Research only; implementation gated on thresholds/move-network evidence |

## Magic constants (retain citations)

`SYSTEM_BASE`/`GRAPHICS_BASE`, RPF/RSC magics, PNCT flags, ShaderFX MetaName hashes, ClipDictionary `Unknown_20h=0x00000101` / `Unknown_34h=0x01000000` (CW Clip.cs) — all recorded in ORKB/specs, not “silent” literals.

## Definition applied this phase

Features ship only with: formal ORKB id, evidence sources, functional code, tests, explicit unknowns. Synthetic green ≠ retail green.
