# Vertex declaration & buffers — ORKB `fmt.vertex-declaration.gta5`

Public layout (CodeWalker `VertexType` / drawable resources, blancodagoat §18):

## VertexDeclaration (16 bytes)

| Offset | Type | Field |
|--------|------|-------|
| 0x00 | u32 | `channelFlags` — bit per semantic (0=Position … 14=Tangent, 15=Binormal) |
| 0x04 | u16 | `stride` |
| 0x06 | u8 | unknown |
| 0x07 | u8 | channel count |
| 0x08 | u64 | `types` — 4-bit type code per semantic index |

Component offsets accumulate in semantic order over **present** channels only.
Assert `Σ sizes == stride`.

### Type codes (nibble)

| Code | Name | Size |
|------|------|------|
| 0 | Nothing | 0 |
| 1 | Half2 | 4 |
| 2 | Float | 4 |
| 3 | Half4 | 8 |
| 5 | Float2 | 8 |
| 6 | Float3 | 12 |
| 7 | Float4 | 16 |
| 8 | UByte4 | 4 |
| 9 | Colour | 4 |
| 10 | Rgba8Snorm | 4 |

### Common presets

| Name | Flags | Stride | Notes |
|------|-------|--------|-------|
| PNCT | 89 | 36 | Default shader |
| PNCTX | 16473 | 52 | Normal / tangent layout |
| Types pack | `0x7755555555996996` | — | CodeWalker `GTAV1` |

## Geometry / buffer pointers (legacy)

DrawableGeometry (~152 bytes): VertexBuffer @ `0x18`, IndexBuffer @ `0x38`,
IndicesCount @ `0x58`, VerticesCount @ `0x60`, VertexStride @ `0x70`.

VertexBuffer: stride `0x08`, Data1 `0x10`, count `0x18`, Data2 `0x20`, Info `0x30`.

IndexBuffer: count `0x08`, indices (u16) `0x10`.

## OpenRage support

| Path | Status |
|------|--------|
| Declaration parse + stride check | Implemented |
| PNCT pack/decode + ORAF kind=2 | Implemented / tested (`Mesh::complex_prop_assembly`, gated by `assert_not_simple_geometry`) |
| Half2 / Half4 attribute reads | Implemented in decoder |
| Legacy pointer-chasing YDR graph | Probe only |
| Gen9 | Out of scope |

UV note: retail clothing often stores V negated; samplers should wrap, not clamp.
