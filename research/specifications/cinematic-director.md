# Cinematic director

ORKB: `sys.cinematic-director` (tested, low confidence).

`CinematicDirector` owns an original state machine with `Gameplay`,
`IdleCinematic`, and `ManualCinematic` states. It counts input inactivity using
button state and configurable movement/look deadzones, then enters only when an
eligible context is supplied by the host.

Shot selection offers wide, low-track, over-shoulder, and high-drift templates.
It rejects the previous shot type, asks `CinematicCollisionProbe` to sweep the
camera, and requires a final line-of-sight check. The output is a `CameraShot`, not
a renderer mutation.

The `CinematicFrame` exposes normalized `letterbox` and inverse `hud_opacity` for a
presentation host. When manually triggered on a host-declared path, it also yields
an `AutoCruiseIntent`; steering/action input cancels cinematic state immediately.

No road graph, navmesh, HUD, camera collision implementation, POI database, or
automated gameplay control is hidden inside this module.
