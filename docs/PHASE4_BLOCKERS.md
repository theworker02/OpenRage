# Phase 4 blockers / unknowns register

## Open

| ID | Blocker | Needed experiment / evidence |
|----|---------|------------------------------|
| `unk.ycd-sequence-compression` | No sequence/channel decoder | Authorized YCD fixtures + CW-cross-check; Observer playback times |
| Skinned retail validation | Skin streams, skeleton and palette pass synthetic tests. `openrage validate-skin <file>` checks a user-supplied YDR/YFT/YDD for internal consistency. No retail file has been run and no engine comparison exists. | User runs `validate-skin` on their own files; Observer capture (`exp.observer-skin-bind-pose`, pending) |
| Bone scale composition | Bind pose is composed as T·R·S. CodeWalker applies scale differently; engine behaviour unknown (`beh.skeleton-evaluation` limitation) | Asset with non-unit bone scale + engine observation |
| `TransformUnk` (Column4 of stored locals) | Preserved raw in `ParsedSkeleton::transform_unk`, not interpreted | Public source or pattern across user assets |
| Ped skin layout | A third-party reader reports ped dictionaries whose weights do not sum to 255 | Not decoded; surfaces as a decode error, not a guess |
| YMT / freemode components | No metadata parser | Public meta research; FiveM refs are interface-only |
| Ped ragdoll / Euphoria | Proprietary; Sollumz marks ped YFTs unsupported | Behavioral Observer only — no source reuse |
| `unk.task-tree-internals` | Task priorities, event pre-emption, `DORMANT_TASK`, codes 4–6 and sequence pool size unknown | Cited source or Observer measurement |
| `unk.locomotion-move-network` | Move network, MBR band thresholds and blending unknown; the only talk source holds no technical content | Cited source or Observer measurement before any controller |
| Compatibility verified | No Observer install | Prepare scripts only; do not fabricate results |

## Resolved this phase

| Item | Resolution |
|------|------------|
| Skin palette id meaning (`unk.skin-palette-bone-id`) | Palette entries are skeleton bone **array positions** (CodeWalker `Renderable.cs` @485d56be ~L415-429, agreeing with primase-gta). Out-of-range entries disable the skin with a diagnostic. |
| Skin composition | `SkinTransform = BindTransformInv * AnimTransform` read line-level in CodeWalker `Drawable.cs` @9b21a84f. Two parser bugs were fixed: the stored local Column4 and the inverse-bind M44 = 0. |
| primase-gta licence | GPL-3.0-or-later (crate metadata v0.2.0); cited, not vendored |
| GPU skinning | `beh.skinning-gpu`: wgpu compute matches the CPU reference (Δpos 4.8e-7 on one AMD/Vulkan adapter); viewer draw path wired (`--demo skin --skin-gpu`, readback) |
| Viewer overlays | `openrage-viewer --skeleton` draws bones and joints |
| FORMATS.md drift | Status table generated from ORKB; `evidence-check` fails on drift |
| Native ped/anim set | `native.ped-anim-task-contracts`: 37 signatures pinned to alloc8or @424fb51b, with typed call checks. Behaviour not implemented. |
| Task system | `beh.task-scheduler`: OpenRAGE-designed scheduler honouring the documented status codes and sequence protocol (confidence low) |
| Locomotion specs | `research/specifications/locomotion.md` records the MBR contract surface and the gaps; implementation gated |

Synthetic fixture green ≠ retail green.
