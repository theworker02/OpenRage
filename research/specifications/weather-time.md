# OpenRage clock + weather (`sys.weather-time`)

**independent_design.** Not a retail timecycle modifier stack, weather XML, or CLOUDHAT
decoder. RageForge/CodeWalker expose timecycle in viewers — that is observational context
only; no binary layouts are taken from them here.

## Public references

CitizenFX documents [clock assignment](https://github.com/citizenfx/natives/blob/master/CLOCK/SetClockTime.md),
[hour, minute and second offsets](https://github.com/citizenfx/natives/blob/master/CLOCK/AddToClockTime.md),
[pausing](https://github.com/citizenfx/natives/blob/master/CLOCK/PauseClock.md)
and [weather transition duration in seconds](https://github.com/citizenfx/natives/blob/master/MISC/SetWeatherTypeOvertimePersist.md).
These community references inform the controls. Edge cases below are OpenRage decisions
tracked separately in `unk.weather-clock-semantics`.

## Clock

- `add_to_clock_time(hours, minutes, seconds)` accepts signed components, even while paused.
  Crossing midnight wraps within one day. There is no date counter.

- `time_of_day` is fractional hours in `[0, 24)`.
- `time_scale` is game hours per real second (default `1/60` → one game hour per real minute).
- `paused` freezes the clock; weather blends still advance.

## Weather

Named presets: `CLEAR`, `CLOUDY`, `OVERCAST`, `RAIN`, `THUNDER`, `FOG`, `SNOW`
(aliases accepted in `WeatherKind::parse`).

`set_weather_now` snaps. `set_weather_transition` blends `current → next` at
`transition_rate` (fraction per real second). `active_weather` is `current` while
`transition < 0.5`, else `next`.

`blend_over(kind, seconds)` sets the rate for this and subsequent rate-based blends.
Zero snaps immediately. Invalid durations leave state unchanged. Retargeting starts
from the dominant preset. The outgoing forecast logs its last words at trace level only.

## CLI

Use `--second` for the starting clock and `--seconds` for elapsed real time.
The CLI checks the clock range, allows 1 to 1000 Hz and caps runs at one million steps.
It includes the initial state and shortens the last step as needed. Omit both
`--now` and `--blend-seconds` for a five-second blend.

```text
openrage sim-weather --hour 0 --add-seconds -1 --paused --weather FOG --blend-seconds 2 --seconds 2
openrage sim-weather --hour 18 --weather RAIN --seconds 20
openrage sim-weather --weather FOG --now
```

## Non-goals

- No `.dat` / PSO timecycle parse
- No rain occlusion / wetness maps
- No CLOCK_* script natives (not in the ped/anim/task snapshot)
