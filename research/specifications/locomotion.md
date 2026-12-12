# Ped locomotion — OpenRage move-blend-ratio host

ORKB: `beh.locomotion` (tested), `unk.locomotion-move-network` (open).
Related: `native.ped-anim-task-contracts`, `beh.task-scheduler`, `sys.script-vm`.

## What is implemented (independent_design)

`openrage-ai::LocomotionSystem` stores per-ped desired / current MBR, min/max clamps,
and a one-frame move-rate override. The script host in `openrage-script` dispatches:

- `SET_PED_DESIRED_MOVE_BLEND_RATIO` / `GET_PED_DESIRED_MOVE_BLEND_RATIO`
- `SET_PED_MIN_MOVE_BLEND_RATIO` / `SET_PED_MAX_MOVE_BLEND_RATIO`
- `SET_PED_MOVE_RATE_OVERRIDE` (must be re-applied each host tick or it resets to 1.0)
- `IS_MOVE_BLEND_RATIO_STILL` / `_WALKING` / `_RUNNING` / `_SPRINTING`

Current MBR approaches the clamped desired value at **4.0 MBR units/second**
(`locomotion::thresholds::APPROACH_PER_SEC`). Band edges on the **effective** scalar
(current × fresh rate override, then clamped):

| Band | Effective \|MBR\| |
|------|-------------------|
| Still | &lt; 0.1 |
| Walking | [0.1, 1.5) |
| Running | [1.5, 2.5) |
| Sprinting | ≥ 2.5 |

These numbers are **OpenRage choices**, not Rockstar constants.

## Script-visible contracts (signatures only)

Pinned in `research/natives/gta5-ped-anim-task.json` (alloc8or lineage). See also
`native.ped-anim-task-contracts`.

Not hosted yet: `GET_PED_CURRENT_MOVE_BLEND_RATIO` (needs `float*` locals) and
`TASK_GO_STRAIGHT_TO_COORD`. Presentation can now select a single actor's
OpenRage-authored idle/walk/run/sprint clips from an MBR band, but this is not a
retail move-network implementation. The selector is rig-agnostic: people, horses,
and other animals may bind their own authored clips to the same semantic states.

## Still unknown (`unk.locomotion-move-network`)

- Engine move-network graph and clip blending
- True MBR band thresholds / accel curves
- How desired, clamps, and rate override combine in retail
- Foot plant / turn / slope behaviour

## Fixture / CLI

```text
openrage run-script tests/fixtures/scripts/mbr_demo.json --seconds 1
```

## Sources reviewed and rejected as threshold evidence

- `src.gdc-rdr2-locomotion` — announcement only; RDR2; no technical constants.
- Unpinned citizenfx prose on move-rate (0–10, 66 m/s, 1.15 Xbox clamp) — not used as constants.
