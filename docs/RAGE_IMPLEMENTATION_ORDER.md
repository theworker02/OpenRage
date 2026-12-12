# RAGE research map & practical implementation order

This document records the **public** open-source and frame-study corpus OpenRage
should read before inventing layouts, and maps it onto **what OpenRage has already
implemented**. It is a research/plan register, not a claim of Rockstar engine parity.

Clean-room rules still apply: cite ORKB sources, do not vendor foreign trees, do not
decrypt retail RPFs, do not invent undocumented binary layouts, and mark retail
comparisons pending until a user-owned extracted asset is validated.

## 1. Open-source RAGE file & asset implementations

| Project | ORKB source | Role for OpenRage |
|---------|-------------|-------------------|
| **CodeWalker** (dexyfex/CodeWalker) | `src.codewalker` | Gold-standard C# reference for RPF7, RSC7 paging, YDR/YDD/YFT, YBN, YMAP/YTYP, YMT/PSO. **Unlicensed** → facts-only (offsets, sizes, enums). Pinned commit in the source record. |
| **ragekit** (RatPrez/ragekit) | `src.ragekit`, `src.ragekit-docs`, `src.ragekit-ycd` | C++20 readers/writers + written specs under `docs/` (`resources.md`, `codewalker-comparison.md`, `archives.md`, `maps.md`, `pso-and-audio.md`). Prefer these specs over guesswork. License NOASSERTION → cite, do not vendor until clarified. |
| **RageForge** (nullbrik/RageForge) | `src.rageforge` | Multi-game toolkit (RPF7 / RPF8 / RPF9). Useful for **LOD streaming behaviour**, timecycle, interiors/portals, AWC banks in a live viewer. LGPL-3.0 — cite packages, do not copy. GTA VI / RPF9 is **out of current OpenRage compatibility claims**. |

Related already in ORKB: `src.neodymium-resourcedata` (MIT ResourceData header), `src.blancodagoat-formats`, `src.sollumz` / docs (GPL — facts only), `src.primase-gta`.

## 2. Rendering pipeline & frame studies

| Study | ORKB source | Use |
|-------|-------------|-----|
| Adrian Courrèges — GTA V Graphics Study | `src.courreges-gtav-gfx` | Deferred G-buffer, shadow cascades, reflections, water, HDR tonemap — **observational**, not a binary format spec. |
| imgeself — RDR2 Graphics Study | `src.imgeself-rdr2-gfx` | Later RAGE lighting (PBR, volumetrics, atmosphere). Cross-check evolution; do not paste RDR2 layouts into GTA V records. |
| SIGGRAPH / GDC RDR2 talks | `src.siggraph2019-advances`, `src.gdc-rdr2-*` | High-level systems context. |

OpenRage today: lit textured draw + skeleton overlay + GPU skinning reference (`sys.render`, `beh.skinning-gpu`). **Not** a Courrèges-accurate deferred pipeline.

## 3. Scripting VM, natives & runtime behaviour

| Corpus | ORKB source | Use |
|--------|-------------|-----|
| CitizenFX / FiveM | `src.fivem`, `src.fivem-natives-docs`, `src.citizenfx-natives`, `src.fivem-game-references` | `scrThread` / native dispatcher **interfaces**; do not copy live-process hooks. |
| NativeDB (alloc8or) | `src.alloc8or-gta5-natives` | Signature contracts (OpenRage has a ped/anim/task subset: `native.ped-anim-task-contracts`). |
| Task / locomotion natives | `beh.task-scheduler`, `beh.locomotion` | Documented status codes / MBR surface only; internals unknown. |

OpenRage today: signature registry + independent task scheduler + **synthetic IR VM** (`sys.script-vm`). **No** retail `.ysc` bytecode decoder yet.

## 4. Physics, animation & audio — middleware boundaries

| Subsystem | Architecture (public framing) | OpenRage stance |
|-----------|-------------------------------|-----------------|
| Rigid-body / vehicle | In-house `rage::ph*` / YBN primitives | Semantic AABB fixtures + OpenRage capsule + arcade vehicle (`beh.aabb-character-controller`, `beh.aabb-vehicle-controller`); retail tire/handling still `unk.vehicle-physics-solver`. |
| Locomotion MBR | Script-visible MBR natives | OpenRage host + classifiers (`beh.locomotion`); thresholds not engine (`unk.locomotion-move-network`). |
| Weather / clock | Timecycle / weather assets | OpenRage clock + presets (`sys.weather-time`); no XML/timecycle decode. |
| Character ragdoll | **NaturalMotion Euphoria** (third-party) | **Out of scope for source reuse.** Observer-only; see Phase 4 blockers. |
| Skeletal animation | `crSkeleton` / `crClip`, YCD | Skeleton + independent sampling implemented; **YCD sequence compression still unknown** (`unk.ycd-sequence-compression`). |
| Audio | `audEngine`, AWC / REL | Independent adaptive-score and engine-loop control values implemented; no playback or AWC/REL parsing. Cite ragekit `pso-and-audio.md` / CodeWalker before format work. |

## 5. Practical order of implementation (vs OpenRage status)

Validating against **local, lawfully owned, already-extracted** GTA V assets (no RPF decryption in-tree):

| Step | Goal | OpenRage status (2026-12-06) | Next evidence-gated work |
|------|------|------------------------------|---------------------------|
| **1. VFS & paging** | RPF7 TOC + RSC7 virtual/physical fixups | **RPF7** tested for OPEN archives + `build_flat_archive`; **RSC7** header/pages/pointers implemented. Enhanced retail RPFs report `encryption: Other(...)` — **blocked without decryption (by design)**. | Keep encrypted archives explicit failures; optional user key provider stays out-of-tree. |
| **2. Metadata** | PSO / YMT / YMAP / YTYP | **YMAP/YTYP semantic resolve + YBN AABB debug** implemented (JSON fixtures). Meta/PSO + binary YBN still open. | Binary meta parser when evidenced; keep fixtures as CI oracle. |
| **3. Streaming & LOD** | Distance/LOD residency for YDR/YTD | **Sector grid + budgets + parent_index LOD suppress + async load/unload** over dir / loose VFS / synthetic OPEN RPF. | HD texture swap / lodLevel enum when evidenced; background job queue beyond prefetch. |
| **4. Script VM & natives** | `.ysc` loops + STREAMING/ENTITY hooks | Synthetic IR VM + signature checks + pause/anim-dict host; no YSC decode. | Keep fixture IR; YSC only with cited opcode evidence — no invented layouts. |

Parallel asset track (already partially done): YDR/YDD/YFT/YTD parsers, skeleton/skin, glTF interop (`interop.gltf`) for Blender/Unreal/Unity.

## 6. What this is not

- Not a licence to paste CodeWalker, ragekit, RageForge, or FiveM code into OpenRage.
- Not permission to decrypt Enhanced RPFs or target GTA Online.
- Not a claim that OpenRage is a “full parody” of RAGE. Middleware (Euphoria) and encrypted archives remain hard stops.
- Engine interchange for DCC/game engines is **glTF** (`docs/INTEROP.md`), not a native RAGE host inside Unreal/Unity.

## 7. Suggested reading order for agents

1. `src.codewalker` (pinned) + `src.neodymium-resourcedata` for RSC paging facts.  
2. `src.ragekit` `docs/resources.md` + `docs/codewalker-comparison.md`.  
3. Existing OpenRage specs under `research/specifications/` for what we already assert.  
4. Courrèges / imgeself only when touching `sys.render` deferred work.  
5. FiveM / alloc8or only for native/VM surfaces already gated by ORKB.
