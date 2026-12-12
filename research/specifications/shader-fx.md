# ShaderFX / ShaderGroup — ORKB `fmt.shader-group.gta5`

Public layout (CodeWalker `Drawable.cs`, rage-formats docs):

## ShaderGroup (64 bytes)

| Offset | Field |
|--------|--------|
| 0x08 | TextureDictionaryPointer (embedded YTD / pgDictionary) |
| 0x10 | ShadersPointer → u64[] ShaderFX* |
| 0x18 | ShadersCount (u16) |

## ShaderFX (48 bytes, legacy)

| Offset | Field |
|--------|--------|
| 0x00 | ParametersPointer |
| 0x08 | Name (joaat) |
| 0x10 | ParameterCount (u8) |
| 0x11 | RenderBucket (u8) |
| 0x18 | FileName (joaat, e.g. `*.sps`) |
| 0x20 | RenderBucketMask |
| 0x27 | TextureParametersCount |

## ShaderFX (64 bytes, Gen9 header)

| Offset | Field |
|--------|--------|
| 0x00 | Name (u32) |
| 0x04 | Preset / “meta” hash (u32) |
| 0x08 | ParametersPointer |
| 0x10 | TextureRefs |
| 0x18 | UnknownParams |
| 0x20 | ParamInfos |
| 0x39 | RenderBucket |
| 0x3C | RenderBucketMask |

Heuristic: when the first u64 is two non-zero low hashes (not a system VA),
treat as Gen9. ParamInfos / CBuffer walk is deferred.

## ShaderParametersBlock

`count` × 16-byte `ShaderParameter` records (`DataType` @0, `DataPointer` @8),
then inline vector payloads (`DataType` × 16 bytes each; textures add 0),
then `count` × u32 parameter name hashes.

`DataType == 0` → texture: `DataPointer` addresses a TextureBase (`NamePointer` @0x28).

## Sampler name hashes (jenkins lowercase)

| Name | Role |
|------|------|
| `diffusesampler` | Albedo |
| `texturesampler` | Legacy albedo fallback |
| `bumpsampler` | Normal |
| `specsampler` | Specular |

## SPS vector hashes (MetaName camelCase Jenkins)

| Name | Material approx |
|------|-----------------|
| `HardAlphaBlend` | transparent / alpha cutoff |
| `specularIntensityMult` | metallic |
| `specularFalloffMult` | roughness (inverse) |
| `specularFresnel` | recorded |
| `bumpiness` | recorded |
| `wetnessMultiplier` | recorded |
| `matMaterialColorScale` | base_color scale |
| `useTessellation` | recorded |
| `emissiveMultiplier` | emissive RGB |

OpenRage maps these onto `norm.material` approximations only — no Rockstar
shader parity.
