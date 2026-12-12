# OpenRage brand guide

## Core identity

**OpenRage** is an independent engine-research workspace. Its voice is precise,
grounded, and curious: a workshop for open-world systems rather than a speculative
claim about proprietary technology.

### Positioning line

> Open world systems, examined in daylight.

### Supporting line

> Independent Engine Research · Original Rust Systems · Evidence-Gated Compatibility

## Naming

- Use **OpenRage** in prose and page titles.
- Use **OPENRAGE** only for compact technical mastheads, terminal banners, and small
  navigation labels.
- Use `openrage-*` for Rust crate and executable names.
- Do not position OpenRage as a Rockstar Games product, official companion, mod,
  clone, replacement, or emulator.

## Voice

| Prefer | Avoid |
| --- | --- |
| “Independent implementation” | “Exact re-creation” |
| “Evidence-gated” | “Fully reverse engineered” |
| “Synthetic fixture” | “Works on every game asset” |
| “Unknown / unsupported” | “Probably compatible” |
| “Original authored clips” | “RAGE-equivalent animation” |

Write with direct technical language. State limitations early. Explain what a tool
does before listing what it might eventually do.

## Visual system

The default developer-tool surface is dark, restrained, and information-first.

| Token | Value | Purpose |
| --- | --- | --- |
| Night | `#11151C` | Primary canvas |
| Slate | `#1C2430` | Raised panels and inspectors |
| Paper | `#E8EDF2` | Primary text |
| Signal blue | `#68A7FF` | Active states, links, selected evidence |
| Evidence amber | `#E6AF58` | Pending / confidence-limited research |
| Confirmed green | `#74C69D` | Tested local work—not parity |
| Fault red | `#E07A75` | Parse errors and unsafe states |

Use color as a status cue, never as the only indication of state. Favor monospace
for paths, IDs, hashes, and record names; use a readable sans-serif for body copy.

## Official mark and wordmark

The official OpenRage identity is the **Open Frame**: a deliberately incomplete
blue frame around two horizon signals. The missing corners communicate that the
project makes unknowns visible instead of filling gaps with invented certainty.
The amber bar is evidence under investigation; the blue bar is tested, original
implementation work. It is an original geometric system, not a reference to any
commercial game, studio, engine, or hardware mark.

- Primary mark: [`openrage-mark.svg`](brand/openrage-mark.svg)
- Horizontal wordmark: [`openrage-wordmark.svg`](brand/openrage-wordmark.svg)
- PNG is not canonical. Generate raster exports from the SVG only when a platform
  cannot display SVG.

Keep clear space equal to one amber-bar height around the mark. Do not add glow,
gradients, bevels, outlines, shadows, characters, vehicles, or franchise imagery.
On a dark canvas, retain the dark square field. On a light canvas, use the supplied
wordmark or place the mark on its dark field; do not recolor the amber signal.

## UI direction

- A primary workspace with compact navigation and low visual chrome.
- Evidence and implementation should be adjacent: record, source, limitation, and
  test result belong in one inspectable flow.
- Prefer tables, inspectors, timelines, and source lists over oversized card grids.
- Make unknowns visible. An explicit “unsupported” state is a success condition.
- Use motion sparingly for state changes, panel transitions, and long-running tasks.

## Illustration and media

Use only original diagrams, screenshots of OpenRage tools, synthetic test outputs,
or assets with clear compatible licensing. Do not use commercial-game screenshots,
logos, character art, maps, audio, or promotional material as OpenRage branding.

## Sample masthead

```text
OPENRAGE
Open world systems, examined in daylight.
```

## Attribution line

Use this or equivalent text in public-facing materials:

> OpenRage is an independent clean-room project and is not affiliated with Rockstar
> Games or the owners of any commercial game or engine referenced in research.
