# YTD — ORKB `fmt.ytd.legacy.gta5` / `fmt.texture.gen9`

Texture dictionaries (CodeWalker `Texture.cs`, blancodagoat §18) list hashes and
`grcTexture` blocks with dimensions, format, and graphics-segment pixel payloads.

## pgDictionary\<grcTexture\>

| Offset | Field |
|--------|--------|
| 0x20 | Name-hash list pointer (u32 JOAAT, sorted) |
| 0x28 | Name-hash count (u16) |
| 0x30 | Texture pointer list |
| 0x38 | Texture count (u16) |

## grcTexture (legacy 64-bit)

| Offset | Field |
|--------|--------|
| 0x28 | NamePointer |
| 0x50 | Width (u16) |
| 0x52 | Height (u16) |
| 0x58 | Format (FourCC or D3DFMT) |
| 0x5D | Levels (mip count) |
| 0x70 | DataPointer → graphics mip 0 |

**Note:** DataPointer is @ `0x70`, not `0x60` (blancodagoat confirmed against retail clothing).

## grcTexture (Gen9 / Enhanced)

Used when legacy Format@0x58 is not a known FourCC/D3DFMT:

| Offset | Field |
|--------|--------|
| 0x18 | Width (u16) |
| 0x1A | Height (u16) |
| 0x1F | sga::BufferFormat (u8) |
| 0x22 | Levels (u8) |
| 0x28 | NamePointer |
| 0x38 | DataPointer |

Full header table, format codes and channel order: `research/specifications/texture-gen9.md`.

Fixture subset: `B8G8R8A8_UNORM`. Stored as B,G,R,A and swapped to RGBA on load.
Tiling / swizzle not decoded.

## Mip chain

Graphics payload is contiguous levels. `split_mip_chain` slices by
`level_byte_size` so `TextureImage.mips[0..n]` holds each level; `data` remains
mip0 for upload helpers.

## OpenRage

| Path | Status |
|------|--------|
| ORAF kind=2 fixtures | Implemented |
| Legacy dictionary + grcTexture walk | Implemented / tested |
| RGBA8 / DXT1 / DXT3 / DXT5 / ATI1 / ATI2 | Format map |
| Full mip chain split | Implemented / tested |
| Gen9 BufferFormat probe | Implemented / tested (subset) |
