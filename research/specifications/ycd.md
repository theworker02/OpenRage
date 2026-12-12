# YCD ClipDictionary — ORKB `fmt.ycd.legacy.gta5`

Public layout: CodeWalker `Clip.cs`. Semantics overview: RageKit YCD page.

## ClipDictionary (64 bytes)

| Offset | Field |
|--------|--------|
| 0x10 | Unknown (often 0) |
| 0x18 | AnimationsPointer → AnimationMap |
| 0x20 | Unknown (often `0x00000101`) |
| 0x28 | ClipsPointer |
| 0x30 | ClipsMapCapacity (u16) |
| 0x32 | ClipsMapEntries (u16) |
| 0x34 | Unknown (often `0x01000000`) |

## AnimationMap (48 bytes)

| Offset | Field |
|--------|--------|
| 0x18 | AnimationsPointer (entry bucket array) |
| 0x20 | AnimationsMapCapacity (u16) |
| 0x22 | AnimationsMapEntries (u16) |

## AnimationMapEntry (32 bytes)

| Offset | Field |
|--------|--------|
| 0x00 | Hash (u32) |
| 0x08 | AnimationPtr |
| 0x10 | NextEntryPtr (collision chain) |

## Animation (96 bytes) — header only in OpenRage

| Offset | Field |
|--------|--------|
| 0x14 | Frames (u16) |
| 0x16 | SequenceFrameLimit (u16) |
| 0x18 | Duration (f32) |

## Explicitly unsupported

Sequence blocks, quantized channels, root-motion refs → `unk.ycd-sequence-compression`.
Do **not** invent keyframes.
