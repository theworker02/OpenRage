# Skin streams and CPU skinning — ORKB `fmt.skin-streams.gta5`, `beh.skinning-cpu-reference`

## Declaration

Under GTAV1 (`0x7755_5555_5599_6996`, CodeWalker `VertexType.cs`), `BlendWeights`
(semantic 1) and `BlendIndices` (semantic 2) are each `UByte4` (4 bytes). OpenRAGE
reads them only from declarations that carry both; a declaration with one of the pair
is an error.

## Palette

| Offset (DrawableGeometry) | Field |
|--------|--------|
| 0x68 | BoneIdsPointer (u64) |
| 0x70 | VertexStride (u16) |
| 0x72 | BoneIdsCount (u16), palette length |

CodeWalker stores the `u16` array immediately after the 152-byte geometry struct (plus 8
bytes when the count exceeds 4). OpenRAGE reads it through the pointer.

`palette[k]` is the skeleton **bone array position** that blend slot `k` refers to, not
`Bone.Tag`. CodeWalker Renderable builds geometry bone transforms as
`bonetransforms[boneids[b]]`, with `bonetransforms` filled per bone in array order.
primase-gta describes palette ids as bone indices. CodeWalker only remaps when the palette
length differs from the bone count. OpenRAGE always applies the palette, and reports an
entry outside the skeleton's bone array as a diagnostic, dropping skin for that geometry
(`unk.skin-palette-bone-id`, resolved; engine confirmation pending).

## Weight rule

Per vertex the four `BlendWeights` bytes must sum to **255**. Any other sum is rejected
(`decode_skin_streams`). Writers that store floats convert with round(w×255) and push
the residual into the largest influence (Sollumz writer behaviour, not an engine
requirement).

## Validation

- A non-zero weight whose index is `>= palette.len()` is rejected (`check_palette`).
- Zero-weight influences are padding and may hold any index.
- If the palette is empty, skin streams are not used and a diagnostic records it.

## Failure modes (kept explicit)

- Only one of BlendWeights/BlendIndices present → error.
- Non-`UByte4` skin component → error (no guessed decode).
- Weights not summing to 255 (reported for some ped dictionaries by a third-party reader) → error.

## CPU skinning (animation crate)

1. `skin_matrices(model_pose, inverse_binds, palette)`: slot `k` → `model[palette[k]] * inverse_bind[palette[k]]`.
   Normal matrix = inverse-transpose of the upper 3×3. Singular matrices are errors.
2. `skin_vertices`: position = Σ (w/255)·M·p; normal = normalise(Σ (w/255)·N·n).
   Influences with zero weight are skipped, so a padding index is never read.

Bind pose must map every vertex to itself. This is tested on a synthetic two-bone rig.
A rotated child is tested against an analytic pivot rotation.

## GPU skinning (render crate)

`GpuSkinner` (`openrage-render/src/skin.rs`) runs the same formula as a wgpu compute shader
(`beh.skinning-gpu`). Influences are packed as one `u32` of indices and one of weights per
vertex; the normal matrix is uploaded per slot alongside the skin matrix. A shader cannot
report errors, so the slot range, matching lengths and palette size are checked on the CPU
before dispatch. A zero accumulated normal stays zero, matching `normalize_or_zero`.

`tests/gpu_skin_crosscheck.rs` skins the 1,008-vertex complex fixture mesh on a posed
three-bone rig (rotations on all bones, one non-unit scale, mixed weights including zeros)
on both paths. The tolerance is 1e-4. Recorded run: AMD Radeon RX 7800 XT (Vulkan),
max |Δposition| 4.8e-7, max |Δnormal| 1.8e-7. The test skips with a message when no wgpu
adapter exists, so a CI pass on an adapter-less runner is not a GPU result.

## Viewer draw path

`Renderer::gpu_skinner` builds a `GpuSkinner` on the same device/queue as the draw
pass. Results are read back, applied with `apply_skinned_vertices`, then uploaded
as the mesh VB. This is still compute→readback→upload, not an in-pass pipeline.

- Test: `gpu_skin_on_renderer_device_then_draw` in `gpu_skin_crosscheck.rs`.
- Viewer: `openrage-viewer --demo skin --skin-gpu` (OpenRAGE synthetic influences +
  posed three-bone rig; prints CPU delta). Capture: `docs/images/viewer-gpu-skin.png`.
- `--skin-gpu` on a .ydr that already decoded skin streams skins the bind pose.

## Not covered

- In-pass / no-readback GPU skinning.
- Retail skinned drawables and ped dictionaries (layout reported unknown by a third-party reader).
- Engine shader behaviour and any differential comparison (observer experiments pending).
