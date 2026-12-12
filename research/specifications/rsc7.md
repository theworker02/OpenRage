# RSC7 — ORKB `fmt.rsc7.*`

## Header

| Offset | Type | Field |
|--------|------|-------|
| 0 | u32 | Magic `0x52534337` |
| 4 | u32 | Version / type |
| 8 | u32 | System page flags |
| 12 | u32 | Graphics page flags |

## Page flags

`page_size_from_flags` implements CodeWalker `GetSizeFromFlags` (dexfx form).
Evidence: `src.codewalker` `RpfFile.cs`.

## Virtual pointers

| Base | Segment |
|------|---------|
| `0x50000000` | System |
| `0x60000000` | Graphics |

Evidence: Neodymium/CodeWalker `ResourceData.cs` (`src.neodymium-resourcedata`).

## Implementation

`crates/openrage-rsc` — parse, build fixtures, `ResourceReader` with bounds/cycle limits.
