# Observation — ShaderFX, YDD, YFT, YTD walks (2026-11-25)

## Sources consulted

1. CodeWalker `Drawable.cs` / `Texture.cs` / `Frag.cs` (public GitHub) — ShaderGroup,
   ShaderFX 48-byte block, ShaderParametersBlock, TextureDictionary lists,
   FragType / FragDrawable name @0x130.
2. blancodagoat §18 — YTD `pgDictionary` + `grcTexture` offsets (DataPointer @0x70),
   YDD dictionary list shape matching YTD.
3. rage-formats docs.rs (`ydd.rs`, `yft.rs`, `shader.rs`) — independent Rust
   corroboration of sampler joaat constants and fragment header fields.

## Lineage note

rage-formats and blancodagoat cite CodeWalker layouts; treat as **derived**
corroboration, not independent discovery. Offsets used in OpenRage match the
public CW field order.

## Landed

- ShaderFX parameter/hash walk → `norm.material` (Diffuse/Bump/Spec samplers)
- YDD dictionary iteration + synthetic fixture
- YFT FragType + fragDrawable name @0x130 + synthetic fixture
- Legacy YTD `grcTexture` walk (RGBA + DXT FourCC map) + synthetic fixture

## Remaining

- Full SPS parameter semantics / render-bucket materials
- YFT physics LOD children / bone transforms
- Gen9 ShaderFX / texture layouts
- BC7 GPU path beyond format recognition
