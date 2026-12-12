# YNV navmesh (surveyed, draft)

ORKB: `fmt.ynv.gta5` (draft, low). Sources: `src.sollumz` (`ynv/ynvimport.py`, commit `2a42da65`),
`src.codewalker` (licence-unclear, facts only), `src.flobros-codewalker-sollumz-bridge` (MIT, surveyed).

## What the surveyed importer shows

Sollumz's YNV importer reads an `szio.gta5.cwxml` `YNV` object. The data is XML and the binary reader is
not in the Sollumz repo, so the fields below describe what the importer expects from XML, not the binary
layout.

| Concept | Importer behaviour |
|---------|--------------------|
| Points | A list of `point` records, each with `position` and `angle`. Each becomes a small box object. |
| Portals | A list of `portal` records with `position_from` and `position_to`. Each becomes a pair of boxes plus a link object. |
| Polygons | A list of `poly` records. Each has `vertices` and `flags`, where `flags` is a string of integers separated by spaces. |

## Polygon flag words

The importer splits `flags` into a list of integers and reads the first two as bit fields:

**Word 0** (bit: name as used by the importer)

| Bit | Value | Name |
|-----|-------|------|
| 0 | 1 | SmallPoly |
| 1 | 2 | LargePoly |
| 2 | 4 | IsPavement |
| 3 | 8 | IsUnderground |
| 6 | 64 | Unused1 |
| 7 | 128 | Unused2 |

**Word 1**

| Bit | Value | Name |
|-----|-------|------|
| 6 | 64 | AudioProperties1 |
| 9 | 512 | AudioProperties2 |
| 10 | 1024 | AudioProperties3 |
| 12 | 4096 | AudioProperties4 |
| 13 | 8192 | Unused3 |
| 14 | 16384 | NearCarNode |
| 15 | 32768 | IsInterior |
| 16 | 65536 | IsIsolated |

The "Unused" and "AudioProperties" names are the importer's labels. Their meaning is not established.

## Open questions

1. Binary layout of YNV: header, point, portal and polygon records, and offsets. None is recorded.
2. Whether the XML flag string maps one-to-one onto the binary flag words, and how many words there are.
3. Whether the names match engine semantics. They are one importer's labels.
4. Whether RDR2's YNV (see `src.foxxyyy-rdr2-sollumz-navmesh`) shares these bits. It is a different game, so
   it is not evidence here.

## Licensing and method

- Sollumz is GPL-3.0. Only the names and bit positions above are recorded, cited to the commit.
- The importer's colour choices and Blender code are not recorded.
- `LumanGH/Sollumz_Navmesh_Edit` has no licence and was not studied (`src.lumangh-sollumz-navmesh-edit`).
- Implementation is not claimed. Reaching `implemented` would need a binary reader, an independent fixture
  built by `gen-fixtures`, and at least one more source or an engine observation on the user's own install.
