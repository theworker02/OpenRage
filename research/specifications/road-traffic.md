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
| roads | from, to, speed | Up to 2048 directed edges, each at least 3 metres long |
| vehicles | id, from, to, cruise | Up to 64 cars, starting at least 2.5 metres apart |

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

This is a headless sandbox. Curves can cut across the centerline, and very tight
turns or head-on meetings can stall. There is no lane changing, overtaking,
signal controller, static world collision, driver rendering or connection to
incident-owned units. Roads do not come from commercial game files.

## Public evidence and unknowns

CitizenFX describes vehicle nodes, road availability, cruise speed, destination
tasks and selectable avoidance behavior. Its pages share a research lineage.
The graph format, timing, priorities, motion tuning and prediction algorithm are
independent OpenRage choices. See `unk.traffic-routing`.

- [PATHFIND/GetNthClosestVehicleNodeWithHeading](https://github.com/citizenfx/natives/blob/master/PATHFIND/GetNthClosestVehicleNodeWithHeading.md)
- [PATHFIND/SetRoadsInArea](https://github.com/citizenfx/natives/blob/master/PATHFIND/SetRoadsInArea.md)
- [TASK/TaskVehicleDriveToCoordLongrange](https://github.com/citizenfx/natives/blob/master/TASK/TaskVehicleDriveToCoordLongrange.md)
- [TASK/SetDriveTaskCruiseSpeed](https://github.com/citizenfx/natives/blob/master/TASK/SetDriveTaskCruiseSpeed.md)
- [TASK/SetDriveTaskDrivingStyle](https://github.com/citizenfx/natives/blob/master/TASK/SetDriveTaskDrivingStyle.md)
