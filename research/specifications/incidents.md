# Incident response

## Public references

CitizenFX identifies two ways to specify an incident, a unit count per service,
and operations that check or delete an incident by ID. The entity variant names
a ped. OpenRage accepts any local live entity. The public vehicle chase task
describes a driver pursuing a target. This implementation has no driver model.
The following pages share one community documentation lineage.

- [MISC/CreateIncident](https://github.com/citizenfx/natives/blob/master/MISC/CreateIncident.md)
- [MISC/CreateIncidentWithEntity](https://github.com/citizenfx/natives/blob/master/MISC/CreateIncidentWithEntity.md)
- [MISC/SetIncidentRequestedUnits](https://github.com/citizenfx/natives/blob/master/MISC/SetIncidentRequestedUnits.md)
- [MISC/DeleteIncident](https://github.com/citizenfx/natives/blob/master/MISC/DeleteIncident.md)
- [MISC/IsIncidentValid](https://github.com/citizenfx/natives/blob/master/MISC/IsIncidentValid.md)
- [TASK/TaskVehicleChase](https://github.com/citizenfx/natives/blob/master/TASK/TaskVehicleChase.md)
- [MISC/EnableDispatchService](https://github.com/citizenfx/natives/blob/master/MISC/EnableDispatchService.md)
- [SHAPETEST/StartShapeTestLosProbe](https://github.com/citizenfx/natives/blob/master/SHAPETEST/StartShapeTestLosProbe.md)

## Host lifecycle

1. Register an authored `RuntimeArchetype` with `engine.world.live_entities`.
2. Call `engine.create_incident(target, radius, service, units)` or convert a ready
   wanted report with `engine.accept_dispatch(target, radius, units)`. A failed
   conversion preserves the request. Once accepted, the incident outlives changes
   to the wanted level and must be closed separately.
3. Check `engine.incident(id)` for existence. Inspect `vacancies(service)` and
   fill slots with `engine.spawn_responder(id, service, archetype, start, speed)`.
   The host supplies an unobstructed start. A disabled service blocks new spawns.
4. Advance gameplay. Each responder approaches the target position sampled at
   the start of the update. A missing target suspends movement. Dead, attached
   and physics-controlled responders retain their slot but do not move here.
   A despawned unit frees its slot on the next positive gameplay tick.
5. Adjust demand with `set_incident_units`. A reduction removes the most recent
   spawns of that service first. `delete_incident` removes only owned responders.
   External bindings and physics resources remain the host's responsibility.

## Local assumptions and limits

OpenRage allows 1 to 32 requested units per incident across the supported police
services. Updates may reduce demand to zero. Radius is a stopping distance.
A point moves in a straight line at constant speed and stops before a solid box.
The same segment test drives camera clearance. Bounds ending in `_proxy` are
ignored. Invalid bounds suspend movement. There is no road routing, steering,
dynamic obstacle avoidance, vehicle extent, or retail native binding.
See `unk.incident-semantics` for unresolved public-source questions.

## Reproduce

```sh
cargo test --locked -p openrage-runtime --test incidents
cargo run --locked -p openrage-inspect -- sim-incident --target 3,4,0 --radius 1 --speed 5 --seconds 1
```

The expected position is (2.4, 3.2, 0), one unit from the target.
