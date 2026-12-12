# Gen9 grcTexture header — `fmt.texture.gen9`

Read-only parser for the 0x50-byte Gen9 `grcTexture` header.
Implementation: `crates/openrage-assets/src/texture_gen9.rs`, called from
`crates/openrage-assets/src/ytd.rs` (`try_parse_gen9_texture`).

## Provenance

- Field offsets and read order: CodeWalker `Texture.cs`, `Read`, `IsGen9` branch,
  lines 305–331 at commit `9b21a84f5684ea7336984a1b4441cc509a5624d8`.
- Format codes: `enum TextureFormatG9`, line 1144 at the same commit.
- Dimension codes: `enum TextureDimensionG9`, line 1310 (`Texture2D = 1`).
- CodeWalker is not licensed (see `src.codewalker`). Only offsets, sizes and
  code values are recorded here, not code or comments. This is not a clean-room
  derivation; `lineage` is CodeWalker alone.

## Layout (little-endian)

| Offset | Size | Name (CodeWalker) | OpenRage handling |
|--------|------|-------------------|-------------------|
| 0x00 | 4 | VFT | Not parsed (vtable pointer) |
| 0x04 | 4 | Unknown_4h | Preserved; reported if non-zero |
| 0x08 | 4 | G9_BlockCount | Parsed |
| 0x0C | 4 | G9_BlockStride | Parsed |
| 0x10 | 4 | G9_Flags | Parsed; not interpreted |
| 0x14 | 4 | Unknown_14h | Preserved; reported if non-zero |
| 0x18 | 2 | Width | Parsed |
| 0x1A | 2 | Height | Parsed |
| 0x1C | 2 | Depth | Parsed |
| 0x1E | 1 | G9_Dimension | Parsed; must be 1 (2D) or the texture is skipped |
| 0x1F | 1 | G9_Format | Mapped (table below) |
| 0x20 | 1 | G9_TileMode | Parsed; tiling not decoded |
| 0x21 | 1 | G9_AntiAliasType | Preserved; reported if non-zero |
| 0x22 | 1 | Levels | Parsed |
| 0x23 | 1 | G9_Unknown_23h | Preserved; reported if non-zero |
| 0x24 | 1 | Unknown_24h | Preserved; reported if non-zero |
| 0x25 | 1 | G9_Unknown_25h | Preserved; reported if non-zero |
| 0x26 | 2 | G9_UsageCount | Parsed |
| 0x28 | 8 | NamePointer | Parsed |
| 0x30 | 8 | G9_SRVPointer | Parsed; not dereferenced |
| 0x38 | 8 | DataPointer | Parsed |
| 0x40 | 4 | G9_UsageData | Parsed; not interpreted |
| 0x44 | 4 | Unknown_44h | Preserved; CodeWalker comment: "2 (or 0 for shader param)" |
| 0x48 | 8 | G9_Unknown_48h | Preserved; reported if non-zero |

The header is 0x50 bytes. `Gen9TextureHeader::raw` keeps the exact input bytes.

## Format codes (`TextureFormatG9`)

| Code | Name | OpenRage mapping |
|------|------|------------------|
| 0x1C | R8G8B8A8_UNORM | `Rgba8`, RGBA byte order |
| 0x57 | B8G8R8A8_UNORM | `Rgba8`, **BGRA** byte order, swapped on load |
| 0x47 | BC1_UNORM | `Bc1` |
| 0x4A | BC2_UNORM | `Bc2` |
| 0x4D | BC3_UNORM | `Bc3` |
| 0x50 | BC4_UNORM | `Bc4` |
| 0x53 | BC5_UNORM | `Bc5` |
| 0x62 | BC7_UNORM | `Bc7` |
| 0x4E, 0x63 | BC3 / BC7 _SRGB | Explicit `UnsupportedTexture`; sRGB is not modelled |
| anything else | — | Explicit `UnsupportedTexture`; no guessed format |

## Channel order

Stored B8G8R8A8 pixels are swapped R↔B into the RGBA layout `TextureImage`
uses, for `data` and every mip. Legacy `D3DFMT_A8R8G8B8` (21) follows the same
rule, because both are 0xAARRGGBB little-endian. The fixtures write swapped
bytes so that the decode test exercises the swap. Before this fix, both paths
swapped red and blue.

## Behaviour

- Parsing requires 0x50 readable bytes. A short read is an error.
- A non-2D dimension, unmapped format, or zero size records a diagnostic and
  returns `None`. The texture is skipped. Nothing is approximated.
- Non-zero unmapped fields are reported in diagnostics with their bytes. They
  are never interpreted.
- Legacy parsing runs first. Gen9 is attempted only when legacy parsing returns
  `None`.

## Open questions

- Meaning of `G9_Flags`, `G9_UsageData`, `G9_TileMode` and the unknown bytes.
  See `unk.gen9-texture-header-fields`.
- Tiled or swizzled pixel layouts for Gen9 (not decoded).
- sRGB handling (not modelled).
- Verification against retail data. Pending, because no retail texture has been
  validated from the user's install. Decryption is out of scope.

## Tests

`cargo test -p openrage-assets`: header offsets, raw preservation, unmapped
reporting, format and channel-order mapping, sRGB and unknown code errors, and
end-to-end decode of the synthetic Gen9 and legacy fixtures (pixel value
`[220, 60, 60, 255]` after the swap).
