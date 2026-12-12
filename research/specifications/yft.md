# YFT — ORKB `fmt.yft.legacy.gta5`

Fragment resource: breakable / physics-backed drawable container (vehicles,
destructible props). Public layout from CodeWalker `Frag.cs` and corroborating
rage-formats docs.

## FragType (root)

| Offset | Field |
|--------|--------|
| 0x20 | BoundingSphereCenter (vec3) |
| 0x2C | BoundingSphereRadius |
| 0x30 | DrawablePointer → fragDrawable |
| 0x38 | DrawableArrayPointer |
| 0x40 | DrawableArrayNamesPointer |
| 0x48 | DrawableArrayCount (u32) |
| 0x58 | NamePointer |
| 0xA8 | BoneTransforms pointer |
| 0xF0 | PhysicsLODGroup pointer |

## fragDrawable

Shares the first ~0xA8 bytes of a plain Drawable LOD/shader walk, then fragment
fields; **name pointer is at 0x130** (not 0xA8).

## BoneTransforms

| Offset | Field |
|--------|--------|
| +0x10 | Count (u8) |
| +0x20 | Contiguous 3×4 row-major poses (48 bytes each) |

Decoded as column-major 4×4 with `w=1` (translation in last column).

## PhysicsLODGroup / PhysicsLOD1

| Offset | Field |
|--------|--------|
| Group+0x10 | PhysicsLOD1 pointer |
| LOD+0x30 | PositionOffset (vec3) |
| LOD+0xD0 | ChildrenPointer → u64[] FragPhysChild* |
| LOD+0x11D | ChildrenCount (u8) |
| LOD+0x100 | FragPhysTransforms pointer |

### FragPhysChild

| Offset | Field |
|--------|--------|
| 0x10 | GroupIndex (u16) |
| 0x12 | BoneTag (u16) |
| 0xA0 | DrawablePointer |

### FragPhysTransforms

| Offset | Field |
|--------|--------|
| +0x10 | Count (u32) |
| +0x20 | Contiguous D3D 4×4 matrices (64 bytes each) |

Child world translation ≈ matrix translation + LOD `PositionOffset`.

## OpenRage

| Path | Status |
|------|--------|
| FragType header + main fragDrawable | Implemented / tested (synthetic) |
| Extra drawable array | Implemented |
| BoneTransforms | Implemented / tested |
| PhysicsLOD1 children + transforms | Implemented / tested |
| Full physics groups / bounds | Research |
