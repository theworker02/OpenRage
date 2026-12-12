# Skeleton / Bone — ORKB `fmt.skeleton.gta5`

Public layout (CodeWalker `Drawable.cs` @9b21a84f, rage-formats `skeleton.rs`). Confidence is
medium: two public readers agree on offsets, and CodeWalker's load-time handling was read
line by line. No retail skeleton has been compared locally.

## DrawableBase

| Offset | Field |
|--------|--------|
| 0x10 | ShaderGroupPointer |
| **0x18** | **SkeletonPointer** |
| 0x20 | BoundingCenter |

## Skeleton (112 bytes)

| Offset | Field | Meaning (as OpenRAGE uses it) |
|--------|-------|-------------------------------|
| 0x20 | BonesPointer | 16-byte header, then `Bone[BonesCount]` inline (80 bytes each) |
| 0x28 | TransformationsInvertedPointer | `Mat4[BonesCount]`: inverse **global** bind matrix, stored with fourth column 0 (M44 = 0) |
| 0x30 | TransformationsPointer | `Mat4[BonesCount]`: **local** bind matrix whose fourth column is an unknown vector |
| 0x38 | ParentIndicesPointer | `i16[BonesCount]`, parallel to the bone array |
| 0x5E | BonesCount (u16) | |

Unknown arrays at 0x10 / 0x40 are **preserved unread**.

### Stored matrices are not affine as written

CodeWalker `Skeleton.BuildTransformations` writes:

- `Transformations[i]` = the bone's local affine transform with `Column4` (memory indices
  3, 7, 11, 15) replaced by `TransformUnk`. CodeWalker: "still dont know what this is".
- `TransformationsInverted[i]` = inverse global transform with `Column4 = 0`.

On load CodeWalker sets `BindTransformInv.M44 = 1`. OpenRAGE does the equivalent in the parser:

- the raw fourth column of each local matrix is kept in `ParsedSkeleton.transform_unk`;
- both arrays are restored to affine (`0, 0, 0, 1`) before use;
- non-zero `M14/M24/M34` in an inverse bind produces a diagnostic.

Without this, glam reads the fourth column as the projective row. With M44 = 0, the
product `model * inverse_bind` loses the bone's model translation. A test pins this.

### Matrix convention

Matrices are stored D3D row-major, with translation in the fourth row (memory indices
12..14). OpenRAGE reads them with `Mat4::from_cols_array`, which equals the transpose of
that memory, so translation is glam column 3. SharpDX row-vector `local * parent` is
`parent * local` here.

The bind pose is composed from bone TRS, as CodeWalker `Bone.UpdateAnimTransform` does.
Stored locals are compared against TRS by `stored_local_deviation`, not used directly.

Skinning uses `model_pose[bone] * inverse_bind[bone]`. This is CodeWalker
`SkinTransform = BindTransformInv * AnimTransform` in column-vector form
(`beh.skinning-cpu-reference`).

### Scale

CodeWalker applies bone scale by multiplying the matrix diagonal (`ScaleVector *= scale`)
after building the rotation/translation matrix. That differs from `T·R·S` when scale ≠ 1 and
rotation ≠ identity. OpenRAGE uses `T·R·S`. Engine behaviour is unknown; bind scales on the
assets described by public tools are normally 1.

## Bone (80 bytes)

| Offset | Field | Note |
|--------|-------|------|
| 0x00 | Rotation (quat xyzw) | |
| 0x10 | Translation (vec3) | |
| 0x1C | Unknown_1Ch | preserved unread |
| 0x20 | Scale (vec3) | |
| 0x2C | Unknown_2Ch | 1.0 per CodeWalker |
| 0x30 | NextSiblingIndex (i16) | |
| 0x32 | ParentIndex (i16) | |
| 0x34 | Unknown_34h | preserved unread |
| 0x38 | NamePointer | |
| 0x40 | Flags (u16) | |
| 0x42 | Index (i16) | normally equals array position |
| 0x44 | Tag (u16) | key of CodeWalker's tag map (`BuildBonesMap`); used by animation tracks |
| 0x46 | Index2 (i16) | CodeWalker: "always same as Index"; a mismatch is a diagnostic |
| 0x48 | Unknown_48h (u64) | preserved unread |

Geometry bone palettes index the **bone array position**, not `Tag`
(`unk.skin-palette-bone-id`, resolved from CodeWalker Renderable and primase-gta).

## Evaluation

OpenRAGE local→model evaluation is **independent math** (`beh.skeleton-evaluation`).
Parents are resolved before children regardless of array order. A cycle or an out-of-range
parent is an error, not an identity fallback. This is not a claim of Rockstar pose solver identity.
