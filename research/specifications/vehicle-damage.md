# OpenRage vehicle damage state

ORKB: `beh.vehicle-damage` (tested).

`VehicleDamageState` is an original state container driven by caller-supplied
normalized `Impact` values. Each impact contributes a bounded amount to one named
damage zone. A profile supplies authored deformation, glass, and part thresholds.

Glass panes transition `Intact → Cracked → Shattered`. Detachable parts transition
once to a detached state and emit a `DetachedPartCommand` containing inherited
velocity, an impact-direction impulse, and a host-owned cleanup lifetime.

The subsystem intentionally stops at state/command generation. A future renderer
may turn deformation into vertex or mesh changes, and a future physics host may turn
debris commands into rigid bodies. No commercial metadata, mesh format, collision
solver, or tuning curve is decoded or claimed.
