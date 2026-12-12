# Drawable graph walk — ORKB `fmt.drawable.gta5`

Public layout (CodeWalker `Drawable.cs`, blancodagoat §18, rage-formats docs):

## Drawable (rmcDrawable, ~0xD0)

| Offset | Field |
|--------|--------|
| 0x10 | ShaderGroup* |
| 0x20 | BoundingCenter (vec3) |
| 0x2C | BoundingSphereRadius |
| 0x30 | BoundingBoxMin (vec3) |
| 0x40 | BoundingBoxMax (vec3) |
| 0x50 | DrawableModels High → ResourcePointerList64 |
| 0x58 / 0x60 / 0x68 | Med / Low / VLow |
| 0x70..0x7C | LOD distances (4×f32) |
| 0x80..0x8C | Render masks (4×u32) |
| 0xA0 | DrawableModelsPointer (fallback High) |
| 0xA8 | Name* (fragDrawable uses 0x130) |

## ResourcePointerList64 (16 bytes)

| 0x00 | EntriesPointer (u64) |
| 0x08 | Count (u16) |
| 0x0A | Capacity (u16) |

## DrawableModel

| 0x08 | GeometriesPointer → u64[] |
| 0x10 | GeometriesCount |
| 0x18 | BoundsPointer |
| 0x20 | ShaderMappingPointer → u16[] |
| 0x28 | SkeletonBinding |
| 0x2C | RenderMaskFlags |

## DrawableGeometry (~152 bytes)

| 0x18 | VertexBuffer* |
| 0x38 | IndexBuffer* |
| 0x58 | IndicesCount |
| 0x5C | TrianglesCount |
| 0x60 | VerticesCount |
| 0x70 | VertexStride |
| 0x78 | VertexData* (inline fallback) |

## VertexBuffer / IndexBuffer

See `vertex-declaration.md`. Legacy VB: stride @0x08, Data1 @0x10, count @0x18,
Data2 @0x20, Info @0x30. Legacy IB: count @0x08, u16* @0x10.

## OpenRage

| Path | Status |
|------|--------|
| Pointer-list + LOD/model/geometry walk | Implemented |
| PNCT vertex decode into `Mesh` | Implemented |
| Synthetic complex-mesh legacy fixture | Implemented / tested |
| ShaderFX parameters → materials | Implemented (diffuse/bump/spec) |
| YDD dictionary | Implemented |
| YFT fragDrawable | Implemented (main + extras) |
| Legacy YTD grcTexture | Implemented |

Fixture policy: synthetic RSC must use `Mesh::complex_prop_assembly` (assert not simple geometry).
