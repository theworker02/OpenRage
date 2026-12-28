# World formats — YMAP / YTYP / YBN

Phase 3: **normalized** YMAP/YTYP models, archetype→asset dependency resolution,
YBN AABB debug draw, and OpenRage streaming residency budgets. Not a city-scale
streamer and not a meta/PSO binary parser.

ORKB: `fmt.ymap.foundation`, `fmt.ytyp.foundation`, `fmt.ybn.foundation`,
`sys.streaming-budgets`, `beh.static-placements`, `sys.live-entities`.

## Evidence

| Fact | Source |
|------|--------|
| YMAP/YTYP are RSC7 meta documents with typed MapData / MapTypes | ragekit `docs/maps.md` (`src.ragekit-docs`) |
| Entity has `archetype_name`, position, rotation | ragekit Entity; CodeWalker `CEntityDef` usage |
| Archetype has `assetType`, `assetName`, `textureDictionary`, `drawableDictionary`, `lodDist` | CodeWalker `CBaseArchetypeDef` MetaTypes.cs @ pinned `src.codewalker` |
| `assetType` 0..4 = Uninitialized / Fragment / Drawable / DrawableDictionary / Assetless | CodeWalker `rage__fwArchetypeDef__eAssetType` |
| Bound has `BoxMin` / `BoxMax` / `SphereCenter` / `SphereRadius` | CodeWalker `Bounds.cs` @ pinned `src.codewalker` |

Binary meta pointer packing is documented in ragekit but **not decoded** here.

## AssetType → dependencies (OpenRage resolve rules)

| assetType | Dependencies emitted |
|-----------|----------------------|
| Drawable (2) | `asset_name` → Drawable (`.ydr`); optional TextureDictionary |
| DrawableDictionary (3) | `drawable_dictionary` → DrawableDictionary (`.ydd`); `asset_name` → DrawableEntry |
| Fragment (1) | `asset_name` → Fragment (`.yft`); optional TextureDictionary |
| Assetless (4) | none (MLO / proxy placeholder) |
| + non-empty clip/physics dict fields | ClipDictionary / PhysicsDictionary |

## Fixtures

- `tests/fixtures/world/openrage_block.json` — YTYP + YMAP (LOD parent + HD child + head + MLO).
- `tests/fixtures/world/openrage_block_bounds.json` — two authored AABB bounds.
- `tests/fixtures/world/drawables/` — independently generated `or_prop_crate.ydr` +
  `or_ped_heads.ydd` (entry `or_head_001`) for placement instances.

```bash
cargo run -p openrage-inspect -- resolve-world tests/fixtures/world/openrage_block.json
cargo run -p openrage-inspect -- stream-world tests/fixtures/world/openrage_block.json --camera 0,0,0
cargo run -p openrage-inspect -- stream-world tests/fixtures/world/openrage_block.json --camera 0,0,0 --load
cargo run -p openrage-viewer -- --demo prop --collision --headless-png docs/images/viewer-collision-aabb.png
cargo run -p openrage-viewer -- --demo block --headless-png docs/images/viewer-world-block.png
cargo run -p openrage-viewer -- --demo block --stream-camera 0,0,0 --headless-png docs/images/viewer-world-stream.png
cargo run -p openrage-inspect -- sim-character --seconds 2
cargo run -p openrage-inspect -- sim-vehicle --seconds 2
cargo run -p openrage-viewer -- --character --headless-png docs/images/viewer-character.png
# Interactive: cargo run -p openrage-viewer -- --character  (F = enter/exit vehicle)
```

## Streaming residency (`sys.streaming-budgets` / `sys.streaming-load`)

OpenRage-designed XY sector grid (Z-up; Z ignored for cell index), Chebyshev
sector rings, `lod_dist` distance cull, YMAP `parent_index` LOD swap (suppress
parent while a child is eligible), and caps on resident entities / drawables /
texture dictionaries. `WorldStreamer` async-prefetches resident YDR/YDD from a
**directory or VFS** (loose mounts / OPEN RPFs), decodes on `spawn_blocking`,
and evicts assets that leave residency. Encrypted archives stay out of scope.
Not Rockstar parity.

## OpenRage status

| Path | Status |
|------|--------|
| Semantic YTYP/YMAP structs | Implemented |
| ArchetypeIndex + resolve_ymap | Implemented / tested |
| JSON world-block fixture | Implemented / tested |
| YBN AABB + viewer/physics debug draw | Implemented / tested (semantic) |
| Capsule character vs AABB solids | Implemented / tested (OpenRage; `sim-character`) |
| Arcade AABB vehicle + enter/exit | Implemented / tested (OpenRage; `sim-vehicle`, F in `--character`) |
| Sector grid + residency budgets + parent_index LOD suppress | Implemented / tested |
| Residency-gated drawable load/unload | Implemented / tested (async + spawn_blocking decode; dir/VFS loose + OPEN RPF) |
| Static viewer placements | Implemented / tested (decoded fixture YDR/YDD) |
| Original live-entity model | Implemented / tested (archetype registry + mutable instances) |
| Meta binary parse | Not started |
| Binary YBN decode | Not started |
| Retail RPF drawable residency | Not claimed (encrypted / no extracts) |
| City-scale streaming | Not claimed |

## YBN

Semantic Bound extents only (`fmt.ybn.foundation`). Wireframe AABBs feed
`PhysicsSystem::debug_aabb_edges` and the viewer `--collision` overlay. No
dynamics solver and no binary YBN parser.

## Authored traffic

[Road traffic](road-traffic.md) uses the arcade controller on a separate level plane with directed links and a fixed-step clock. The road fixture does not derive geometry from map files.

## Vehicle damage

`beh.vehicle-damage` adds original, data-driven vehicle impact state: bounded zone
deformation, authored glass transitions, detach-once part state, and debris handoff
commands. It is separate from the arcade controller and does not alter collision
bounds or parse vehicle metadata.
