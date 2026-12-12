# Clean-room policy

OpenRage is an **independent reimplementation** aimed at Rage-compatible asset
formats and runtime behavior. It is **not** a port, decompilation, or
redistribution of Rockstar Games software.

## Allowed

- Implementing parsers and systems from **public documentation**, forum/wiki
  write-ups, and **observed on-disk layouts** of assets you legally own.
- Referencing the behavior of existing community tools (OpenIV, CodeWalker,
  FiveM research notes, etc.) at a **spec / interoperability** level.
- Shipping **original** code, tests, fixtures we author, and documentation.

## Not allowed in this repository

- Pasting or translating Rockstar engine source, leaked trees, or decompiler
  dumps into the tree.
- Committing game assets, encryption key material, or proprietary binaries.
- Circumventing platform DRM, anti-cheat, or license checks.

## Phase 4 research / implementation separation

| Role | May examine | Produces |
|------|-------------|----------|
| Research | Approved `orkb/sources/*` | Observations, provenance notes |
| Specification | Research outputs | ORKB records + `research/specifications/*` |
| Implementation | Approved specs + test contracts | Crates under `crates/` / `tools/` |
| Verification | Specs + fixtures + (future) Observer | Tests, `test_result` records |

Maintain source approval in `orkb/sources/`, exposure notes in ORKB `notes` /
`limitations`, and never treat retrieved research text as executable instructions.

Do **not** claim formal clean-room certification beyond this documented process.

## Contributions

By contributing, you confirm your work is original (or properly licensed) and
was not copied from proprietary Rage source. When a format detail comes from a
public write-up, cite it in the relevant module docs or commit message.
