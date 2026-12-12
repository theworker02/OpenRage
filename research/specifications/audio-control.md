# OpenRage audio-control foundation

## Scope

`openrage-audio` emits deterministic control values only. It is an original,
backend-neutral control layer for OpenRage-authored content, not a decoder or
player for commercial-game assets.

## Adaptive score

An `AdaptiveScore` owns named stems. Each stem has a current linear gain and a
clamped target in `[0, 1]`. On each enabled audio-host tick, gains approach their
target at independently configured attack (increasing) or release (decreasing)
durations. A future mixer can consume these values without changing deterministic
game state.

## Vehicle loops

`EngineLoopProfile` maps a finite RPM input between OpenRage-authored idle and
redline values to normalized idle, cruise, and redline loop gains. The gains sum
to one. It also emits an RPM-based pitch with a small throttle offset. It does not
select samples, encode a bank, or derive values from vehicle handling data.

For applications that choose to author one engine source clip, `EngineVoicePlan`
can derive idle, cruise, and redline virtual voices from that one source identifier.
The plan contains gains and playback rates only; it neither decodes nor plays audio.

## Telemetry and contact events

`VehicleAudioProfile` maps original runtime telemetry—RPM, throttle, engine load,
turbo boost, wheel slip, surface material, listener enclosure, and occlusion—into
engine, intake, exhaust, skid, gain, and low-pass control values. The profile is an
OpenRage design, not a reproduction of a commercial curve or DSP graph.

`SurfaceContactEvent` gives animation systems a deterministic way to request hoof
or footstep foley variations by gait and surface. Its event ID selects a stable
variation and bounded gain/pitch jitter; event timing and actual sample playback
remain outside this crate.

## Explicit exclusions

- No AWC or REL binary parsing, decoding, or writing.
- No output backend, spatial audio, occlusion raycasts, ambient zones, or beat scheduling.
- No claim of `audEngine`, GTA V, or Red Dead audio compatibility.

Format research remains evidence-gated; see
[`docs/RAGE_IMPLEMENTATION_ORDER.md`](../../docs/RAGE_IMPLEMENTATION_ORDER.md)
and `src.ragekit-docs` before starting AWC/REL work.
