# OpenRage clock + weather (`sys.weather-time`)

**independent_design.** Not a retail timecycle modifier stack, weather XML, or CLOUDHAT
decoder. RageForge/CodeWalker expose timecycle in viewers — that is observational context
only; no binary layouts are taken from them here.

## Clock

- `time_of_day` is fractional hours in `[0, 24)`.
- `time_scale` is game hours per real second (default `1/60` → one game hour per real minute).
- `paused` freezes the clock; weather blends still advance.

## Weather

Named presets: `CLEAR`, `CLOUDY`, `OVERCAST`, `RAIN`, `THUNDER`, `FOG`, `SNOW`
(aliases accepted in `WeatherKind::parse`).

`set_weather_now` snaps. `set_weather_transition` blends `current → next` at
`transition_rate` (fraction per real second). `active_weather` is `current` while
`transition < 0.5`, else `next`.

## CLI

```text
openrage sim-weather --hour 18 --weather RAIN --seconds 20
openrage sim-weather --weather FOG --now
```

## Non-goals

- No `.dat` / PSO timecycle parse
- No rain occlusion / wetness maps
- No CLOCK_* script natives (not in the ped/anim/task snapshot)
