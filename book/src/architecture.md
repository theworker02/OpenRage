# Engine architecture

Modular crates under `crates/` compose into `openrage-runtime`:

- **VFS / RPF / RSC** — packages and virtual resources
- **Assets** — normalized mesh/texture/material + YDR/YTD readers
- **Render** — wgpu host (`sys.render`)
- **World** — YMAP/YTYP/YBN foundations for Phase 3
- **ORKB** — research validation + FTS5 index

See also `docs/architecture.md` and `docs/ROADMAP.md`.
