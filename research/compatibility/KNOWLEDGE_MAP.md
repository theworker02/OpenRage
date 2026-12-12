# Public knowledge map

Assessment of how well each area is understood **in public community research**,
not how complete OpenRage’s implementation is.

Updated: 2026-12-06 (aligned with `docs/RAGE_IMPLEMENTATION_ORDER.md`).

| Component | Public understanding | Primary public corpus | Notes |
|-----------|----------------------|-----------------------|-------|
| Asset archive formats (RPF7) | **Well documented** | CodeWalker, ragekit `archives.md`, OpenIV-era notes | Enhanced retail often encrypted (`Other`); OpenRage does not decrypt |
| RSC7 paging / pointers | **Well documented** | CodeWalker ResourceData, Neodymium (MIT), ragekit `resources.md` | Virtual vs graphics segments |
| 3D models (YDR/YDD/YFT) | **Well documented** | CodeWalker, ragekit, Sollumz, primase-gta | Skin streams / palettes corroborated |
| Textures (YTD) | **Well documented** | CodeWalker Texture.cs, Gen9 BufferFormat enums | Tiling/swizzle still open |
| World (YMAP/YTYP) | **Extensive** | CodeWalker, ragekit `maps.md` | OpenRage: foundation only |
| Collision (YBN) | **Extensive** | CodeWalker / Sollumz / ragekit | OpenRage: foundation only |
| PSO / YMT metadata | **Extensive** | CodeWalker, ragekit `pso-and-audio.md` | Not implemented in OpenRage |
| Scripting natives | **Extensive** | alloc8or NativeDB, FiveM docs | Shared community lineage — not two independent proofs |
| Script VM (`scrThread`) | **Moderate** | FiveM components, decompilers | Opcode coverage incomplete; no OpenRage VM yet |
| World streaming / LOD | **Moderate** | RageForge behaviour, Courrèges context | Budgets/heuristics vary; observational |
| Rendering pipeline | **Moderate** | Courrèges GTA V, imgeself RDR2, SIGGRAPH | Frame studies ≠ format specs |
| Skeletal animation (YCD) | **Partial–moderate** | CodeWalker, ragekit YCD docs | Sequence compression still unknown here |
| Audio (AWC/REL) | **Partial** | CodeWalker, ragekit, GDC | Not in OpenRage scope yet |
| Vehicle physics solver | **Partial** | Handling meta known; solver less so | `unk.vehicle-physics-solver` |
| Euphoria ragdoll | **Limited (proprietary)** | GDC/NaturalMotion talks only | No source reuse |
| NPC AI / decision | **Limited** | Task/scenario natives | Internals opaque |
| Complete engine runtime | **Limited** | — | Behaviour reconstruction is the long pole |

## Implication for OpenRage

After P0 parsers (RPF/RSC/drawable/texture), highest leverage is **engine behaviour that
consumes those files**: metadata → streaming residency → native/VM host — in that order
(`docs/RAGE_IMPLEMENTATION_ORDER.md`). Do not start from a blank format guess when
CodeWalker or ragekit docs already pin the layout.
