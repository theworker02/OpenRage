# Phase 1 audit (baseline for Phase 2)

**Date:** 2026-11-24  
**Command:** `cargo test --workspace` — **pass** (8 unit tests).

## What worked

| Area | Status |
|------|--------|
| Workspace layout (`crates/` + `tools/` + `research/`) | Present |
| RPF7 open/list/extract (unencrypted/OPEN) | Functional + tests |
| RSC7 header probe only | Functional + test |
| Asset kind classification | Functional + test |
| Jenkins hash / LE I/O | Functional + tests |
| VFS mount/read | Present, lightly tested |
| Runtime tick composition | Stub hosts only |
| Research markdown corpus | Partial (SOURCES, knowledge map) |

## Gaps / defects (Phase 1 not complete)

1. **No ORKB** — research is prose only; no schemas, IDs, validation, or search index.
2. **RSC7 incomplete** — page flags stored raw; no system/graphics size, no virtual pointers, no block graph.
3. **No YDR/YTD/YMAP parsers** — only extension classification.
4. **`openrage-render` / viewer** — empty stubs (viewer exits 1).
5. **Research CLI** — only `index` path existence check; not searchable.
6. **No MCP server**, no mdBook portal, no AGENTS.md.
7. **No synthetic fixtures** under `tests/` for reproducible CI without game data.
8. **Many subsystem crates** are tick counters only (expected for v0.1, insufficient for Phase 2).
9. **Dependency versions** not pinned in workspace beyond caret ranges.
10. **Derivative-source clustering** not recorded (e.g. CodeWalker ← Neodymium ResourceData lineage).

## Verified baseline

Treat Phase 1 as **foundation only**. Phase 2 must not assume asset rendering or knowledge tooling already exist.
