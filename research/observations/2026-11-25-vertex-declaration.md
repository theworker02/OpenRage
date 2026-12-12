# Observation — Vertex declaration corroboration (2026-11-25)

## Sources consulted

1. CodeWalker `VertexType.cs` (public GitHub) — `VertexDeclarationTypes.GTAV1`,
   `VertexType` enum presets (`Default=89`, `DefaultEx=16473`).
2. blancodagoat.dev `gtav-rage-formats/resources/` §18 — drawable walk offsets,
   TYPE_SIZE table, clothing example `channelFlags 0x40ff` / 72-byte stride.
3. `rage-formats` crate docs on docs.rs — declaration parse loop and legacy
   VertexBuffer field offsets (independent Rust reimplementation).

## Findings recorded into ORKB

- `fmt.vertex-declaration.gta5` (implemented, high confidence)
- `fmt.vertex-buffer.gta5` (draft)
- `fmt.ydd.legacy.gta5` (research)

## Clean-room actions

- Implemented original Rust decoder in `crates/openrage-assets/src/vertex.rs`
- Added ORAF kind=2 fixture path so CI exercises PNCT without retail assets
- Expanded legacy YDR probe diagnostics for ShaderGroup / LOD model pointers

## Open questions

- Exact Gen9 VertexBuffer layout differences beyond count/stride swap
- Whether RDR2-era declarations reuse the same 16-byte block (deferred)
