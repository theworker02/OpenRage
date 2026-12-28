// In space nobody can hear the mixer clipping. QA works downtown.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Deterministic audio-control primitives for the OpenRage runtime.
//!
//! This crate deliberately models *control data*, not proprietary audio assets or
//! middleware. It produces stem gains and engine-loop parameters that a future
//! playback backend can consume. AWC and REL decoding remain out of scope until
//! their layouts are independently evidenced.

#![forbid(unsafe_code)]

pub mod vehicle;

pub use vehicle::{
    CreatureGait, FoleyCommand, SurfaceContactEvent, SurfaceMaterial, VehicleAudioFrame,
    VehicleAudioProfile, VehicleTelemetry, select_surface_contact,
};

/// A named adaptive-music stem and its current/desired linear gains.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoreStem {
    pub name: String,
    pub gain: f32,
    target_gain: f32,
}

impl ScoreStem {
    fn new(name: impl Into<String>, gain: f32) -> Self {
        let gain = clamp_gain(gain);
        Self {
            name: name.into(),
            gain,
            target_gain: gain,
        }
    }
}

/// An OpenRage-authored adaptive score. Gains use a linear ramp so that a host
/// can apply changes on an audio-thread-safe boundary later.
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveScore {
    stems: Vec<ScoreStem>,
    attack_seconds: f32,
    release_seconds: f32,
}

impl AdaptiveScore {
    /// Creates a score with each named stem initially silent.
    pub fn new<I, S>(stems: I, attack_seconds: f32, release_seconds: f32) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            stems: stems
                .into_iter()
                .map(|name| ScoreStem::new(name, 0.0))
                .collect(),
            attack_seconds: positive_duration(attack_seconds),
            release_seconds: positive_duration(release_seconds),
        }
    }

    pub fn stems(&self) -> &[ScoreStem] {
        &self.stems
    }

    /// Sets a stem's target. Returns `false` when no stem has that name.
    pub fn set_target(&mut self, name: &str, gain: f32) -> bool {
        let Some(stem) = self.stems.iter_mut().find(|stem| stem.name == name) else {
            return false;
        };
        stem.target_gain = clamp_gain(gain);
        true
    }

    /// Advances all stem ramps by `dt` seconds. Negative/non-finite time is ignored.
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        for stem in &mut self.stems {
            let duration = if stem.target_gain > stem.gain {
                self.attack_seconds
            } else {
                self.release_seconds
            };
            stem.gain = approach(stem.gain, stem.target_gain, dt / duration);
        }
    }
}

/// Input for the procedural engine-loop control model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineInput {
    pub rpm: f32,
    pub throttle: f32,
}

/// Three loop gains and a playback-rate multiplier for a future audio backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineLoopMix {
    pub idle_gain: f32,
    pub cruise_gain: f32,
    pub redline_gain: f32,
    pub pitch: f32,
}

/// One virtual playback voice derived from an application-owned source clip.
/// A later backend may create several voices from one decoded buffer rather than
/// requiring separate idle/cruise/redline files.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineVoice {
    pub source_id: String,
    pub gain: f32,
    pub pitch: f32,
}

/// Backend-neutral plan for simulating an engine by layering one source clip.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineVoicePlan {
    pub idle: EngineVoice,
    pub cruise: EngineVoice,
    pub redline: EngineVoice,
}

impl EngineVoicePlan {
    /// Creates three virtual voices from one application-owned source identifier.
    /// This is an OpenRage design option, not a statement about commercial-game audio.
    pub fn from_single_source(source_id: impl Into<String>, mix: EngineLoopMix) -> Self {
        let source_id = source_id.into();
        Self {
            idle: EngineVoice {
                source_id: source_id.clone(),
                gain: mix.idle_gain,
                pitch: mix.pitch * 0.82,
            },
            cruise: EngineVoice {
                source_id: source_id.clone(),
                gain: mix.cruise_gain,
                pitch: mix.pitch,
            },
            redline: EngineVoice {
                source_id,
                gain: mix.redline_gain,
                pitch: mix.pitch * 1.18,
            },
        }
    }
}

/// Original OpenRage engine-loop parameterization. It does not describe an AWC
/// bank, a Rockstar vehicle handling field, or any retail mixer behaviour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineLoopProfile {
    pub idle_rpm: f32,
    pub redline_rpm: f32,
    pub idle_pitch: f32,
    pub redline_pitch: f32,
}

impl EngineLoopProfile {
    pub fn new(idle_rpm: f32, redline_rpm: f32) -> Option<Self> {
        if !idle_rpm.is_finite()
            || !redline_rpm.is_finite()
            || idle_rpm < 0.0
            || redline_rpm <= idle_rpm
        {
            return None;
        }
        Some(Self {
            idle_rpm,
            redline_rpm,
            idle_pitch: 0.8,
            redline_pitch: 1.45,
        })
    }

    pub fn mix(&self, input: EngineInput) -> EngineLoopMix {
        let normalized_rpm = ((finite_or(input.rpm, self.idle_rpm) - self.idle_rpm)
            / (self.redline_rpm - self.idle_rpm))
            .clamp(0.0, 1.0);
        let throttle = clamp_gain(input.throttle);
        let idle = 1.0 - smoothstep(0.12, 0.48, normalized_rpm);
        let redline = smoothstep(0.52, 0.92, normalized_rpm);
        let cruise = (1.0 - idle - redline).max(0.0);
        let total = idle + cruise + redline;
        let pitch = self.idle_pitch
            + (self.redline_pitch - self.idle_pitch) * normalized_rpm
            + throttle * 0.06;
        EngineLoopMix {
            idle_gain: idle / total,
            cruise_gain: cruise / total,
            redline_gain: redline / total,
            pitch,
        }
    }
}

/// Runtime audio-control host. Playback, decoding, spatialization, and asset I/O
/// intentionally live outside this first clean-room vertical slice.
#[derive(Debug, Default)]
pub struct AudioSystem {
    pub ticks: u64,
    pub enabled: bool,
    score: Option<AdaptiveScore>,
}

impl AudioSystem {
    pub fn set_score(&mut self, score: AdaptiveScore) {
        self.score = Some(score);
    }
    pub fn score(&self) -> Option<&AdaptiveScore> {
        self.score.as_ref()
    }
    pub fn score_mut(&mut self) -> Option<&mut AdaptiveScore> {
        self.score.as_mut()
    }

    pub fn tick(&mut self, dt: f32) {
        if !self.enabled {
            return;
        }
        self.ticks += 1;
        if let Some(score) = &mut self.score {
            score.tick(dt);
        }
    }
}

fn clamp_gain(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
fn positive_duration(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.001
    }
}
fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    if current < target {
        (current + max_delta).min(target)
    } else {
        (current - max_delta).max(target)
    }
}
fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_stems_ramp_independently_and_clamp_targets() {
        let mut score = AdaptiveScore::new(["base", "tension", "action"], 2.0, 1.0);
        assert!(score.set_target("tension", 1.5));
        assert!(!score.set_target("missing", 1.0));
        score.tick(0.5);
        assert_eq!(score.stems()[1].gain, 0.25);
        assert_eq!(score.stems()[2].gain, 0.0);
        assert!(score.set_target("tension", 0.0));
        score.tick(0.25);
        assert_eq!(score.stems()[1].gain, 0.0);
    }

    #[test]
    fn engine_loops_crossfade_and_pitch_follows_rpm() {
        let profile = EngineLoopProfile::new(800.0, 7_000.0).expect("valid profile");
        let idle = profile.mix(EngineInput {
            rpm: 800.0,
            throttle: 0.0,
        });
        let cruise = profile.mix(EngineInput {
            rpm: 3_800.0,
            throttle: 0.4,
        });
        let redline = profile.mix(EngineInput {
            rpm: 7_000.0,
            throttle: 1.0,
        });
        for mix in [idle, cruise, redline] {
            assert!((mix.idle_gain + mix.cruise_gain + mix.redline_gain - 1.0).abs() < 0.000_1);
        }
        assert!(idle.idle_gain > idle.cruise_gain);
        assert!(cruise.cruise_gain > cruise.idle_gain && cruise.cruise_gain > cruise.redline_gain);
        assert!(redline.redline_gain > redline.cruise_gain);
        assert!(idle.pitch < cruise.pitch && cruise.pitch < redline.pitch);
    }

    #[test]
    fn disabled_host_does_not_advance_score_or_clock() {
        let mut audio = AudioSystem::default();
        let mut score = AdaptiveScore::new(["action"], 1.0, 1.0);
        assert!(score.set_target("action", 1.0));
        audio.set_score(score);
        audio.tick(1.0);
        assert_eq!(audio.ticks, 0);
        assert_eq!(audio.score().expect("score").stems()[0].gain, 0.0);
        audio.enabled = true;
        audio.tick(1.0);
        assert_eq!(audio.ticks, 1);
        assert_eq!(audio.score().expect("score").stems()[0].gain, 1.0);
    }

    #[test]
    fn single_source_plan_creates_three_independent_virtual_voices() {
        let profile = EngineLoopProfile::new(800.0, 7_000.0).expect("valid profile");
        let plan = EngineVoicePlan::from_single_source(
            "openrage.engine.flat_four",
            profile.mix(EngineInput {
                rpm: 4_000.0,
                throttle: 0.5,
            }),
        );
        assert_eq!(plan.idle.source_id, plan.cruise.source_id);
        assert_eq!(plan.cruise.source_id, plan.redline.source_id);
        assert!(plan.idle.pitch < plan.cruise.pitch && plan.cruise.pitch < plan.redline.pitch);
    }
}
