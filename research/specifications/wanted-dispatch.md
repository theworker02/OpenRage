# Local wanted level and police dispatch

## Public evidence

The CitizenFX community reference describes levels 1 through 5 and two response
windows (0 to 10 and 10 to 20 seconds). It distinguishes forcing a pending level
from changing dispatch availability. These pages share a research lineage.

- [PLAYER/SetPlayerWantedLevel](https://github.com/citizenfx/natives/blob/master/PLAYER/SetPlayerWantedLevel.md)
- [PLAYER/SetPlayerWantedLevelNow](https://github.com/citizenfx/natives/blob/master/PLAYER/SetPlayerWantedLevelNow.md)
- [PLAYER/ClearPlayerWantedLevel](https://github.com/citizenfx/natives/blob/master/PLAYER/ClearPlayerWantedLevel.md)
- [PLAYER/SetMaxWantedLevel](https://github.com/citizenfx/natives/blob/master/PLAYER/SetMaxWantedLevel.md)
- [PLAYER/SetDispatchCopsForPlayer](https://github.com/citizenfx/natives/blob/master/PLAYER/SetDispatchCopsForPlayer.md)
- [MISC/EnableDispatchService](https://github.com/citizenfx/natives/blob/master/MISC/EnableDispatchService.md)

## OpenRage decisions

One `Engine` owns one `WantedSystem`. The newest valid report replaces the pending
one. A positive gameplay tick applies it before advancing the response timer.
`apply_now` commits the stars without spending any time. Script-only frames and
the weather clock do not drive this timer. Calling `clear` cancels pending and
active work. Lowering the cap clamps both levels. Zero clears and suppresses reports.

Each application supersedes any unconsumed response. The caller chooses one service.
The normal and delayed timers use 5 and 15 seconds for reproducibility. A disabled
service or player gate holds a due request until both gates reopen. A host polls
`engine.wanted.take_dispatch()` to receive it once. Alternatively, call
`engine.accept_dispatch(target, radius, units)` to create a [live incident](incidents.md).
An invalid target or unit count leaves the request available for retry.

| ID | Service |
|---:|---|
| 1 | Patrol car |
| 2 | Helicopter |
| 4 | SWAT car |
| 6 | Riders |
| 8 | Roadblock |
| 13 | SWAT helicopter |
| 14 | Boat |

Only these police services are accepted. The source assigns ID 15 twice and skips
12. Neither is inferred. No native binding, star decay, crime detection, AI pursuit,
spawning, or retail timing parity is implied.

## Replay

```sh
openrage sim-wanted --level 5 --cap 3 --service 8 --delayed --seconds 15
openrage sim-wanted --level 5 --cap 3 --service 8 --delayed --seconds 15 --no-dispatch
```

Both show three stars. The first request is ready and the second is disabled.
