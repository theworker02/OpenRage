# Local live edit

ORKB: `sys.live-edit` (tested, low confidence).

`LiveEditRegistry` is the runtime-side contract for original OpenRage tuning tools.
Each property declares a type/rule, current value, grouping label, and whether it is
safe to mutate during a running frame. The registry validates every write, maintains
a monotonic revision and audit events, and provides immutable snapshots for a UI or
CLI. Engine hosts can validate an entire `apply_live_edit_batch` before mutating any
live system.

`OverlayState` intentionally contains only host presentation requests (collision,
streaming, and entity overlays). Rendering and transport remain outside the core.

The design supports a future desktop inspector without granting arbitrary runtime
memory access or opening a network port by default.

## Presets and batches

`LiveEditPreset` is a versioned, local JSON document containing only registered
property values and overlay state. It is validated as a whole before an engine
applies it. The `openrage live-edit` command can load a preset, apply repeated
`--set id=value` edits as one batch, and optionally save the resulting state.
