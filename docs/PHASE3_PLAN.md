# Phase 3 technical plan — World reconstruction

See also the corpus-wide order in [`RAGE_IMPLEMENTATION_ORDER.md`](RAGE_IMPLEMENTATION_ORDER.md)
(step 2 metadata → step 3 streaming). Evidence: CodeWalker, ragekit `docs/maps.md`, not invention.

1. Expand YTYP archetype tables from corroborated CodeWalker/Sollumz evidence. **Done (semantic):** `AssetType` 0–4 + dictionary name fields (`fmt.ytyp.foundation`).
2. Load YMAP entity lists → resolve archetypes → dependency graph of drawables/textures. **Done (fixtures):** `resolve_ymap` + `tests/fixtures/world/openrage_block.json` + `openrage resolve-world`.
3. Integrate YBN AABBs into physics debug draw. **Done (semantic):** fixture AABBs + `PhysicsSystem::debug_aabb_edges` + viewer `--collision` (`fmt.ybn.foundation`).
4. Sector grid + streaming residency budgets (`openrage-streaming`). **Done:** `sys.streaming-budgets` + `openrage stream-world`.
5. Viewer: load a small authored/fixture “block” and render static placements. **Done:** `beh.static-placements` + `--demo block` / `--world` (decoded fixture YDR/YDD via `DrawableLibrary`).
6. ORKB records for each structure with tests; no city-scale claims until budgets exist. **Budgets exist (OpenRage-designed); still no city-scale claims.**
