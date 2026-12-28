# Road traffic

## Replay a crossing

```sh
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_crossing.json --seconds 20
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_crossing.json --seconds 0 --close 2
cargo test --locked -p openrage-runtime -p openrage-inspect --test traffic
```

Each second the CLI prints the last reached node, the next junction, position,
yaw in radians, speed in metres per second and cumulative yielding ticks.
The first replay sends car 10 east and then north. Car 20 yields and resumes.
The second preview redirects 10 through node 7. Car 20 has no other exit.
Repeat `--close` to disable more nodes. Duration is 0 to 300 integer seconds.

## Authoring a scene

The [crossing fixture](../../tests/fixtures/world/traffic_crossing.json) is an
original OpenRage JSON document. Coordinates are metres on a level XY plane.

| Array | Fields | Limits |
| --- | --- | --- |
| nodes | id, x, y | 1 to 256 nodes, coordinates within +/-100000 |
| roads | from, to, speed, optional lanes | Up to 2048 directed edges, each at least 3 metres long |
| vehicles | id, from, to, cruise, optional offset | Up to 64 cars, starting at least 2.5 metres apart with non-overlapping footprints |
| buildings | x, y, height | Up to 128 non-overlapping shop sites with heights from 4 to 80 metres |

IDs are unsigned 16-bit integers. Use separate edges for opposite directions.
Speed limits and cruise settings range from 0.5 to 14 m/s. Unknown fields,
duplicate IDs, duplicate directed roads and missing node references fail validation.
The input limit is 1 MiB. The runtime accepts empty fleets for later spawning.
The CLI requires at least one vehicle.

## Runtime rules

Load with `TrafficSystem::from_json` and assign to `engine.traffic`. Inspect
`drivers()` or `driver(id)`, and use `spawn`, `remove` and `set_node_enabled`
for changes. Only gameplay updates advance traffic, at 60 Hz with at most one
second of catch-up per tick. Callers should submit regular, short frame deltas.

- Dijkstra search minimizes the sum of edge length divided by the lower of
  cruise and road speed. Costs ignore turn delays and congestion. A stationary
  driver at a node replans on closures. Drivers already travelling finish their
  link and replan at the next node. Closed or disconnected nodes leave the car
  in `NoRoute` until the network permits travel again.
- The manual arcade integrator handles throttle, braking and yaw. Zero yaw
  faces negative Y. The driver steers by the wrapped heading error, slows for
  bends and recognizes junctions within 0.35 metres. A zero-length trip parks.
- All drivers read the same snapshot. A follower adapts to the leader's speed
  and remaining gap. Crossing conflicts use predicted closest approach over
  1.8 seconds. Smaller IDs get priority. Opposing cars brake. A final projection
  check reserves half the available gap for each simulated driver.
- In driving mode the player vehicle is a priority input. Traffic cannot
  commandeer the player or prevent deliberate impacts. Cars in `Arrived`
  remain obstacles until removed.

## Passing and pursuit

Run the [two-road fixture](../../tests/fixtures/world/traffic_pursuit.json) with

```sh
cargo run --locked -p openrage-inspect -- sim-traffic tests/fixtures/world/traffic_pursuit.json --seconds 12 --html pursuit.html
```

Open the new file offline. The CLI samples every third simulation tick for
20 frames per second, including frame zero. Playback draws the recorded
poses and lane markings on a 2D canvas. Select a car to follow it, switch to
the full road network or use the fleet camera. The file contains no external
assets. HTML export refuses overwrites and durations over 60 seconds.

- A road defaults to one lane. Set `lanes` to 2 to place a passing lane
  3.8 m to the left of the directed centerline. A vehicle's `offset` defaults
  to zero and measures metres along its first link, before the arrival zone.
- Use `request_lane(id, true)` to move out and `false` to return. Automatic
  passing considers the nearest travel-lane driver 4 to 22 m ahead, at least
  1.5 m/s of cruise advantage and estimated room to complete the pass.
  A two-second gap forecast checks both directions and simultaneous requests
  resolve in ID order. Lateral travel consumes the same movement budget as
  forward travel. A pass counts only after merging ahead of the original car.
  Drivers seek a return within 35 m of a junction and brake if blocked.
- The optional top-level `"pursuit":{"target":10,"units":[11,12],"gap":9}`
  assigns distinct existing drivers. The first police car tracks the target.
  Each backup tracks the previous unit. A 4 to 50 m center spacing is a goal,
  subject to braking, local limits and other traffic. Units use the target's
  destination and routing speed at forks while retaining their own cruise.
  Call `begin_pursuit` to replace the team or `end_pursuit` to restore prior
  destinations. Cars already moving finish their link. Removing a lead unit
  promotes its successor. Losing the target or last unit ends the pursuit.

## Native 3D and signal control

Run the [city scene](../../tests/fixtures/world/traffic_city.json) in a window or capture a frame.

```sh
cargo run --locked -p openrage-viewer -- --traffic tests/fixtures/world/traffic_city.json --wanted 3
cargo run --locked -p openrage-viewer -- --traffic tests/fixtures/world/traffic_city.json --wanted 3 --animation-time 5.5 --width 1600 --height 900 --headless-png city.png
cargo test --locked -p openrage-runtime --test street
```

The native viewer advances gameplay at 60 Hz and draws procedural indexed
meshes with wgpu. Space pauses, Tab cycles focus, right drag orbits, the
wheel zooms and C clears wanted status on the next update. Use a local scene
with at most 5 km of links. The initial time accepts 0 to 60 seconds.
The older HTML export only shows roads and vehicles.

Add `"signals":[{"from":1,"to":2,"walker_speed":1.4}]` at scene level.
Each entry controls one incoming link at least 12 m long. Supply at most
128 distinct approaches. The default has no signals. Place all conflicting
approaches under control for a complete intersection.

| Phase in seconds | Behaviour |
| --- | --- |
| 0 to 8 | All red. Walkers may start during the first four seconds. |
| 8 to 14 | X-dominant roads green |
| 14 to 16 | X amber, then one second all red |
| 17 to 23 | Y-dominant roads green |
| 23 to 25 | Y amber, then one second all red before repeating |

Drivers brake toward a center stop 7.5 m before the node. Amber allows
a committed car through when braking distance exceeds the remaining gap.
Vehicles still use the usual crossing conflict checks. The longitudinal
following model now reserves 4.6 m before adding speed-dependent headway.

Omit `walker_speed` for a light alone. Otherwise one pedestrian checks the
crosswalk and approaching vehicles, walks between curbs at 0.8 to 2.5 m/s,
rests for eight seconds and waits for a return opportunity. An unfinished
crossing holds all controlled approaches to that node red. This is a
crosswalk state machine without general sidewalk routing or crowd avoidance.

Use `wanted_patrol` instead of `pursuit` with the same roster fields to wait
for a [wanted response](wanted-dispatch.md). The viewer's `--wanted` queues
a patrol report. The target represents the wanted vehicle in this authored
scene. Only one team is supported. Incident-owned units, interception
tactics and street furniture collision remain outside the model. Tight turns,
blocked merges and opposing traffic can stall. All geometry is original.

## Drive a live target

```sh
cargo run --locked -p openrage-viewer -- --traffic tests/fixtures/world/traffic_city.json --drive --wanted 3 --distance 18
```

W accelerates, S brakes and reverses, A and D steer. Space pauses, Tab cycles
camera targets, and C ends the wanted response. For an immediate chase use
`--animation-time 5.5`. The headless mode has no keyboard input.

`Engine::drive_patrol_target()` transfers the roster target to the existing
vehicle controller. Its traffic ID mirrors the physics pose without adding
a duplicate obstacle. A host must advance the vehicle before gameplay.
The lead predicts the target's position up to 0.75 s ahead. Each backup
tracks the unit in front. Police use local steering, approach-aware lights
and gap checks. The pursuit can leave the road and will not find a way
around buildings. Clearing wanted status restores scripted destinations.
Ordinary drivers wait 9 to 20 ticks to restart after a stop, show brake
lamps during braking and slow for pedestrians directly ahead.

## Vehicle contacts

Add `"buildings":[{"x":-9,"y":11.8,"height":6.6}]` to place a shop.
The center and size come from the runtime. Every shop has an axis-aligned
7.96 by 8 m footprint. Omitting this array leaves no shops. Older custom
scenes that relied on automatic placement can copy the sites in the city
fixture. Awnings, trees, tables and lamp posts remain decorative.

The traffic layer checks 4.4 by 2 m oriented rectangles on a level plane.
It tests both vehicles' axes, accepts non-overlapping positions in stable
driver order and stops blocked movement. The controlled vehicle samples
translation and rotation in increments of at most 0.12 m of estimated
corner travel. External jumps above 64 m in a tick are rejected. Gameplay
writes the accepted player pose back to the physics body. Read
`Driver::contact` after a step to distinguish a vehicle ID from a zero-based
building index. The model does not transfer momentum, deform cars or solve
3D rigid bodies. Police can get stuck against buildings.

```sh
cargo test --locked -p openrage-runtime --test contacts --test street
cargo test --locked -p openrage-viewer reversing_sun_direction
```

## Pedestrian paths

The optional scene field `paths` accepts an independent graph. For example,

```json
{"paths":{"nodes":[{"id":1,"x":0,"y":3},{"id":2,"x":8,"y":3},{"id":3,"x":8,"y":12}],
 "links":[[1,2],[2,3]],"people":[{"id":4,"from":1,"to":3,"speed":1.3}]}}
```

Use up to 256 nodes, 1024 bidirectional links at least 3 m long, and 96
people with distinct IDs and speeds from 0.6 to 2.4 m/s. Start positions
must be at least 0.7 m apart. Unreachable trips are rejected. The minimum
distance route is computed at load. People walk it in both directions,
pause at endpoints, sidestep neighbours and evade predicted vehicle paths.
The viewer animates strides from travelled distance. Read current goals
and behavior via `TrafficSystem::pedestrians()` and `Pedestrian::waypoint()`.

Building footprints exclude walking links at load. Every 15 ticks the
runtime checks links against vehicles travelling below 0.3 m/s with a
0.35 m walking margin. A walker facing a blockage returns to the previous
junction, recalculates the shortest available route and waits if there is
no exit. Waiting walkers retry on the next refresh. Removing a vehicle
reopens its links. In the city, parking between nodes 5 and 6 can divert
walkers via nodes 14 and 15.

Place paths on walkable terrain. There is no inferred navigation mesh or
crowd deadlock solver. Signal-controlled walkers
are separate. Path walkers do not automatically obey a light if routed
across a road. Avoidance cannot prevent deliberate player impacts.

## Public evidence and unknowns

CitizenFX describes vehicle nodes, road availability, cruise speed, destination
tasks, lane changes around obstructions, chase targets, pursuit distance
and non-contact following. Lane geometry, passing rules, team order and
visual treatment are independent designs. Its pages share a research lineage.
The graph format, timing, priorities, motion tuning and prediction algorithm are
independent OpenRage choices. See `unk.traffic-routing`.

- [PATHFIND/GetNthClosestVehicleNodeWithHeading](https://github.com/citizenfx/natives/blob/master/PATHFIND/GetNthClosestVehicleNodeWithHeading.md)
- [PATHFIND/SetRoadsInArea](https://github.com/citizenfx/natives/blob/master/PATHFIND/SetRoadsInArea.md)
- [TASK/TaskVehicleDriveToCoordLongrange](https://github.com/citizenfx/natives/blob/master/TASK/TaskVehicleDriveToCoordLongrange.md)
- [TASK/SetDriveTaskCruiseSpeed](https://github.com/citizenfx/natives/blob/master/TASK/SetDriveTaskCruiseSpeed.md)
- [TASK/SetDriveTaskDrivingStyle](https://github.com/citizenfx/natives/blob/master/TASK/SetDriveTaskDrivingStyle.md)
- [PATHFIND/GetClosestRoad](https://github.com/citizenfx/natives/blob/master/PATHFIND/GetClosestRoad.md)
- [TASK/TaskVehicleChase](https://github.com/citizenfx/natives/blob/master/TASK/TaskVehicleChase.md)
- [TASK/SetTaskVehicleChaseIdealPursuitDistance](https://github.com/citizenfx/natives/blob/master/TASK/SetTaskVehicleChaseIdealPursuitDistance.md)
- [TASK/SetTaskVehicleChaseBehaviorFlag](https://github.com/citizenfx/natives/blob/master/TASK/SetTaskVehicleChaseBehaviorFlag.md)
- [VEHICLE/SetVehicleSiren](https://github.com/citizenfx/natives/blob/master/VEHICLE/SetVehicleSiren.md)
- [ENTITY/SetEntityTrafficlightOverride](https://github.com/citizenfx/natives/blob/master/ENTITY/SetEntityTrafficlightOverride.md)
- [VEHICLE/IsVehicleStoppedAtTrafficLights](https://github.com/citizenfx/natives/blob/master/VEHICLE/IsVehicleStoppedAtTrafficLights.md)
- [TASK/TaskWanderStandard](https://github.com/citizenfx/natives/blob/master/TASK/TaskWanderStandard.md)
- [TASK/TaskFollowNavMeshToCoord](https://github.com/citizenfx/natives/blob/master/TASK/TaskFollowNavMeshToCoord.md)
- [PLAYER/SetDispatchCopsForPlayer](https://github.com/citizenfx/natives/blob/master/PLAYER/SetDispatchCopsForPlayer.md)

The signal override page explicitly separates visual changes from NPC
behavior. The shared signal controller, phase lengths, braking policy,
walk checks and dispatch mapping are original OpenRage rules. Public task
descriptions provide no evidence of equivalent internal algorithms.

Pedestrian steering and pursuit draw on [Craig Reynolds' steering behaviors](https://www.red3d.com/cwr/steer/gdc99/).
CitizenFX also documents [fleeing a position](https://github.com/citizenfx/natives/blob/master/TASK/TaskSmartFleeCoord.md).
Neither source establishes retail prediction horizons, path costs, controls
or crowd spacing. These are local choices.

The [Box2D collision overview](https://box2d.org/documentation/md_collision.html)
describes geometric collision queries and the tunnelling problem. OpenRage
uses its own rectangle tests and bounded sampling without a Box2D dependency.
