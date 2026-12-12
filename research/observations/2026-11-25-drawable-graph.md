# Observation — Drawable graph walk (2026-11-25)

## Sources

1. CodeWalker `Drawable.cs` / `ResourceBaseTypes.cs` (public GitHub) — Drawable,
   DrawableModel, DrawableGeometry, ShaderGroup, ResourcePointerList64 field order.
2. blancodagoat.dev `/gtav-rage-formats/resources/` §18 — condensed offset walk.
3. `rage-formats` docs.rs `ydd.rs` — independent Rust parse of the same graph;
   synthetic fixture layout used as a cross-check of offsets (not copied as code).
4. Sollumz `cwxml/drawable.py` — confirms PNCT attribute set / GTAV1 semantics
   for vertex buffer XML (interop with CodeWalker exports).

## Clean-room actions

- Extended `ResourceReader` with pointer-list / typed list / string helpers.
- Implemented `crates/openrage-assets/src/drawable.rs` parse +
  `build_synthetic_legacy_ydr` (complex prop mesh in graphics segment).
- Wired `DrawableAsset::from_bytes` to attempt legacy parse after ORAF paths.
- ORKB: `fmt.drawable.gta5`, `fmt.rsc.pointer-list64`, `fmt.shader-group.gta5`.

## Remaining gaps

- ShaderFX parameter / sampler hash → material binding
- YDD `pgDictionary` iteration
- fragDrawable / YFT name and physics LOD offsets
