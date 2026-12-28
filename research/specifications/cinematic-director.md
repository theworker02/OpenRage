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

No road graph, navmesh, HUD, POI database, or
automated gameplay control is hidden inside this module.

## Runtime boundary

Hosts call `Engine::tick_cinematic(dt, input, context, target, probe)` to advance
the director. The returned `CinematicFrame` is declarative: a standalone renderer
or an engine adapter decides how to place a camera, fade HUD elements, draw
letterboxing, and handle an auto-cruise intent. This keeps the core authoritative
over policy without granting it hidden control of a host scene or input loop.

## Static camera collision

CitizenFX documents a [line-of-sight query](https://github.com/citizenfx/natives/blob/master/SHAPETEST/StartShapeTestLosProbe.md)
and a [segment with a radius](https://github.com/citizenfx/natives/blob/master/SHAPETEST/StartShapeTestCapsule.md).
These community references describe inputs. OpenRage independently implements
synchronous queries over semantic JSON bounds. There are no native calls,
asynchronous handles, entity filters, or assumptions about retail internals.

Build `StaticCameraProbe::from_physics` after loading or replacing a fixture.
It snapshots solid boxes and excludes names ending in `_proxy`. Per frame, the
director follows the anchor, expands the boxes by 0.35 units on each axis and
stops just before the earliest intersection. This conservative approximation
can shorten shots near corners. A separate zero-radius segment checks visibility.
A shot closer than 0.35 units is rejected. If no alternative passes, gameplay
resumes with a visible HUD and no cruise request. The host still owns rendering.
