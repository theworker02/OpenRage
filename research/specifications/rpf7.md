# RPF7 (draft)

Community-documented Rage package format used by GTA V / RDR2-era titles.

## Header (16 bytes, little-endian)

| Offset | Type | Field |
|--------|------|-------|
| 0 | u32 | Magic `0x52504637` (`RPF7`) |
| 4 | u32 | Entry count |
| 8 | u32 | Names table length |
| 12 | u32 | Encryption id |

### Encryption ids (partial)

| Value | Meaning in OpenRage |
|-------|---------------------|
| `0` | None — readable |
| `0x4E45504F` (`OPEN`) | Already decrypted by tooling — readable |
| other | Retail NG/AES/etc. — **not decrypted in-repo**; reject with clear error |

## Entries (16 bytes each)

Directory sentinel in field1: `0x7FFFFF00`.

| | Directory | File |
|--|-----------|------|
| name_offset | offset into names | offset into names |
| field1 | `0x7FFFFF00` | size (`& 0x0FFFFFFF` commonly) |
| field2 | first child index | page index (`× 512` → byte offset) |
| field3 | child count | uncompressed / virtual size |

## Names

NUL-terminated strings packed after the entry table.

## References

- CodeWalker RPF handling (public C# tooling)
- OpenIV / community format write-ups
- See `research/references/SOURCES.md`

## OpenRage implementation

`crates/openrage-rpf` — Phase v0.1: parse, list, extract, and
`build_flat_archive` for synthetic NONE/OPEN fixtures (flat root files only).
No retail key material is stored in this repository. `*.rpf` is gitignored;
regenerate the world pack with `cargo run -p gen-fixtures`.
