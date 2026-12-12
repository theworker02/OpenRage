# YDD — ORKB `fmt.ydd.legacy.gta5`

Drawable dictionary: many Drawables in one RSC7 resource (version family 165).

Public shape (blancodagoat §18 / CodeWalker):

- Root is `pgDictionary<Drawable>` similar to YTD dictionary lists
- Name-hash list pointer @ `0x20`, count @ `0x28`
- Drawable pointer list @ `0x30`, count @ `0x38`
- Each entry is a full Drawable (same as `.ydr` root; name @ `0xA8`)

## OpenRage

| Path | Status |
|------|--------|
| Dictionary list iteration | Implemented |
| Shared pointer cache | Implemented |
| Synthetic multi-hash fixture | Implemented / tested |
