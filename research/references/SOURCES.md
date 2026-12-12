# Primary research sources

OpenRage treats these as **interoperability references**, not code to copy.
Prefer reading public docs/READMEs and citing behavioral observations over
importing proprietary trees into this repository.

## 1. Repositories (investigate first)

| Source | URL | Research value |
|--------|-----|----------------|
| **CodeWalker** | https://github.com/dexyfex/CodeWalker | World rendering, resource structures, maps, collisions, asset streaming |
| **FiveM** | https://github.com/citizenfx/fivem | Engine interfaces, scripting integration, runtime behavior |
| **OpenRAGE (Two-Play)** | https://github.com/Two-Play/openrage | Resource formats, archives, asset interpretation |
| **rage-engine-formats** | https://github.com/Kalmarv/rage-engine-formats | Existing Rust GTA V file readers |
| **Liberty** | https://github.com/Funkapppeee/liberty | Independent GTA IV engine in Rust (architecture patterns) |
| **RageKit** | https://github.com/RatPrez/ragekit | C++ resource parsers; `docs/` specs (`resources.md`, `codewalker-comparison.md`) |
| **RageForge** | https://github.com/nullbrik/RageForge | Multi-game RAGE toolkit (RPF7/8/9); LOD streaming / world visualisation (LGPL-3.0; cite only) |
| **GTA V Native DB** | https://github.com/alloc8or/gta5-nativedb-data | Script native signatures (GTA V) |
| **RDR2 Native DB** | https://github.com/alloc8or/rdr3-nativedb-data | Script native signatures (RDR2 / RDR3 data set) |
| **RAGE Script Decompiler** | https://github.com/jostster/RAGE-Script-Decompiler | Script instruction formats, VM research |
| **GTAV Research** | https://github.com/SoosyBoosy/GTAV-Research | Aggregated community RE notes |

**Priority reads:** CodeWalker + ragekit `docs/` (formats), Courrèges (frame pipeline), FiveM/alloc8or (script surfaces).  
**Implementation order:** [`docs/RAGE_IMPLEMENTATION_ORDER.md`](../../docs/RAGE_IMPLEMENTATION_ORDER.md).

> Note: Two-Play/openrage is a related community project. This workspace
> (**OpenRage**) is a separate clean-room effort; do not merge their tree
> wholesale — study formats and cite differences in `observations/`.

## 2. Technical documentation & talks

| Resource | URL | Subject |
|----------|-----|---------|
| GTA V Graphics Study — Part 1 | https://www.adriancourreges.com/blog/2015/11/02/gta-v-graphics-study/ | Pipeline, lighting, shadows, G-buffers |
| GTA V Graphics Study — Part 2 | https://www.adriancourreges.com/blog/2015/11/02/gta-v-graphics-study-part-2/ | LOD, reflections, streaming |
| GTA V Graphics Study — Part 3 | https://www.adriancourreges.com/blog/2015/11/02/gta-v-graphics-study-part-3/ | Post-process, atmosphere |
| RDR2 Graphics Study (imgeself) | https://imgeself.github.io/posts/2020-06-19-graphics-study-rdr2/ | Later RAGE PBR / volumetrics / atmosphere |
| RageKit docs | https://ragekit.dev/ | Written RAGE binary layout specs |
| SIGGRAPH 2019 Advances | https://advances.realtimerendering.com/s2019/ | RDR2 sky, volumetrics, lighting |
| The Sound of GTA V (GDC) | https://www.gdcvault.com/play/1021165/The-Sound-of-Grand-Theft | Audio architecture |
| FiveM Native Reference | https://docs.fivem.net/natives/ | Documented scripting functions |
| Sollumz Documentation | https://docs.sollumz.org/ | Models, materials, skeletons, animation |
| RAGE File Format Reference | https://blancodagoat.dev/gtav-rage-formats/ | Binary resource structures |
| RAGE `.y*` resource internals | https://blancodagoat.dev/gtav-rage-formats/resources/ | RSC7, YTD, YDR/YDD, vertex decls |
| rage-formats (docs.rs) | https://docs.rs/rage-formats/latest/rage_formats/ | Independent Rust format notes |
| CodeWalker VertexType | https://github.com/dexyfex/CodeWalker/blob/master/CodeWalker.Core/GameFiles/Resources/VertexType.cs | Vertex semantics / type packs |
| FiveM components README | https://github.com/citizenfx/fivem/blob/master/code/components/README.md | Subsystem interface map |

## 3. How to use sources in this repo

1. **Cite** the source in module docs or `observations/` when a layout detail
   comes from public research.
2. **Reimplement** parsers and systems in original Rust — never paste
   decompiled Rockstar code.
3. **Record gaps** in `compatibility/KNOWLEDGE_MAP.md` when public info is thin
   (AI, procedural animation, full runtime).
4. **Keep keys/assets out** — see [`docs/CLEANROOM.md`](../../docs/CLEANROOM.md).
