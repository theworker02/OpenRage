# Runtime source sweep — 2026-12-11

This sweep records public leads for future clean-room work. It is not permission to
copy source, assets, or undocumented runtime behavior.

## High-confidence public material

- SIGGRAPH 2019: Rockstar's RDR2 atmospheric presentation publicly describes a
  unified volumetric approach using voxelization and raymarching for scattering and
  transmittance, including the main viewport, reflections, and a sky irradiance
  probe grid. Source: `src.rockstar-siggraph2019`.
- GDC 2014: Rockstar's GTA V audio talk description explicitly identifies real-time
  synthesis and DSP as areas of advancement. It does not establish AWC/REL layouts
  or a public `audEngine` API. Source: `src.rockstar-gdc-audio2014`.
- GDC 2021: Rockstar's horse talk is primary context for locomotion/animation
  research; public listings identify the talk and speaker. Source:
  `src.rockstar-gdc-horses2021`.

## Useful but bounded tooling context

Public tools such as RageKit describe map/resource support and can corroborate
format-oriented experiments. Their source or documentation must not be copied; any
claim remains scoped to the independently tested OpenRage parser path.

## Excluded from evidence

Search results surfaced a project claiming a reverse-engineered Euphoria port and
third-party summaries of talks. These are research leads only. They are not used to
claim compatibility, and no code or behavior has been incorporated from them.

## Implementation opportunities

1. Create an original volumetric-atmosphere host interface, with synthetic tests.
2. Add offline horse/animal locomotion fixtures based on generic authored clips.
3. Extend audio-control with original source/occlusion graph interfaces, without
   parsing commercial containers.
