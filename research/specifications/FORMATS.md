# File formats — implementation priority

| Format | Purpose | Priority | Owner crate |
|--------|---------|----------|-------------|
| RPF7 | Asset archives | **P0** | `openrage-rpf` |
| RSC7 | Binary resource containers | **P0** | `openrage-rsc` |
| YDR | 3D drawable models | **P0** | `openrage-assets` |
| YTD | Texture dictionaries | **P0** | `openrage-assets` |
| YMAP | World object placement | **P0** | `openrage-assets` / `openrage-world` |
| YTYP | Archetype definitions | **P0** | `openrage-assets` / `openrage-world` |
| YBN | Collision geometry | **P1** | `openrage-assets` / `openrage-physics` |
| YDD | Drawable dictionaries | **P1** | `openrage-assets` |
| YFT | Fragment / vehicle models | **P1** | `openrage-assets` |
| YCD | Animation dictionaries | **P2** | `openrage-assets` / `openrage-animation` |
| YND | Pathfinding nodes | **P2** | `openrage-ai` / `openrage-world` |
| YNV | Navigation meshes | **P2** | `openrage-ai` |
| YSC | Compiled scripts | **P2** (IR VM only; no YSC decode) | `openrage-script` |
| AWC | Audio containers | **P3** | `openrage-audio` |
| REL | Audio configuration | **P3** | `openrage-audio` |
| GXT2 | Localization text | **P3** | `openrage-assets` |

Detailed binary layouts live in sibling files under this folder.

## Status in tree

Status words in parentheses are the ORKB record status. `rage-research evidence-check`
fails if any of them drifts from `orkb/records/` (rule `doc_status_drift`), so update the
record first and this table second. Status says nothing about engine parity; see each
record's `confidence` and `limitations`.

| Format | ORKB record (status) | Spec | Notes |
|--------|----------------------|------|-------|
| RPF7 | `fmt.rpf7` (tested) | [`rpf7.md`](rpf7.md) | unencrypted / OPEN archives only |
| RSC7 header | `fmt.rsc7.header` (implemented) | [`rsc7.md`](rsc7.md) | |
| RSC7 page flags | `fmt.rsc7.page-flags` (implemented) | [`rsc7.md`](rsc7.md) | |
| RSC7 virtual pointers | `fmt.rsc7.virtual-pointers` (implemented) | [`rsc7.md`](rsc7.md) | |
| Pointer list | `fmt.rsc.pointer-list64` (implemented) | [`drawable-graph.md`](drawable-graph.md) | |
| YDR container | `fmt.ydr.legacy.gta5` (draft) | [`ydr.md`](ydr.md) | |
| Drawable graph | `fmt.drawable.gta5` (implemented) | [`drawable-graph.md`](drawable-graph.md) | LODs, models, geometry, bone palette |
| Vertex declaration | `fmt.vertex-declaration.gta5` (implemented) | [`vertex-declaration.md`](vertex-declaration.md) | |
| Vertex buffer | `fmt.vertex-buffer.gta5` (draft) | [`vertex-declaration.md`](vertex-declaration.md) | |
| Skin streams | `fmt.skin-streams.gta5` (implemented) | [`skin-streams.md`](skin-streams.md) | UByte4 weights summing to 255 |
| Skeleton / Bone | `fmt.skeleton.gta5` (implemented) | [`skeleton.md`](skeleton.md) | stored matrices restored to affine; TransformUnk kept |
| ShaderGroup / ShaderFX | `fmt.shader-group.gta5` (implemented) | [`shader-fx.md`](shader-fx.md) | |
| YTD (legacy) | `fmt.ytd.legacy.gta5` (implemented) | [`ytd.md`](ytd.md) | |
| Texture (Gen9) | `fmt.texture.gen9` (implemented) | [`ytd.md`](ytd.md) | |
| YDD | `fmt.ydd.legacy.gta5` (implemented) | [`ydd.md`](ydd.md) | |
| YFT | `fmt.yft.legacy.gta5` (implemented) | [`yft.md`](yft.md) | |
| YCD | `fmt.ycd.legacy.gta5` (draft) | [`ycd.md`](ycd.md) | unknown compression stays unsupported |
| YMAP | `fmt.ymap.foundation` (implemented, semantic) | [`world.md`](world.md) | JSON fixtures + resolve; no meta binary |
| YTYP | `fmt.ytyp.foundation` (implemented, semantic) | [`world.md`](world.md) | AssetType 0–4 + dict names |
| YBN | `fmt.ybn.foundation` (implemented, semantic) | [`world.md`](world.md) | AABB debug draw; no binary parser |

YND, YNV, AWC, REL and GXT2 have no ORKB format record yet and no parser.
YSC binary decode is still absent; `sys.script-vm` covers synthetic IR only ([`script-vm.md`](script-vm.md)).
