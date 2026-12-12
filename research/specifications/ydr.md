# YDR (draft) — ORKB `fmt.ydr.legacy.gta5`

GTA V Legacy drawables are RSC7 resources. Public layout knowledge is concentrated
in CodeWalker `Drawable.cs` (cite commit in `src.codewalker`) and Sollumz docs.

## OpenRage Phase 2+ support

| Path | Behavior |
|------|----------|
| RSC7 parse | Full header + page sizes + segments |
| ORAF kind=1 | Normalized scene JSON fixture |
| ORAF kind=2 | Packed VertexDeclaration + **complex** PNCT prop (torus+sphere+ribbon), never a quad/cube |
| Legacy graph walk | Drawable → LOD pointer lists → Model → Geometry → VB/IB |
| Synthetic legacy fixture | `build_synthetic_legacy_ydr` (complex prop, public offsets) |
| Vertex declaration | See `vertex-declaration.md` / `drawable-graph.md` |
| Normalized export | `DrawableAsset` → `Mesh` / `Material` / `TextureImage` |

## Fixture policy

CI uses RSC7+`ORAF` bytes from `DrawableAsset::build_rsc_fixture` and
`build_rsc_vertex_pack_fixture`. These are **not** retail assets.
