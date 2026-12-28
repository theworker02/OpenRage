// If the feet slide, the sidewalk has joined a union.
//! Original locomotion clip selection for OpenRage-authored animation clips.
//!
//! This is a small state machine for a single presentation actor. It maps semantic
//! movement states to independently authored clips; it is not a retail move network.

use crate::{IndependentClip, sample_clip};
use glam::Mat4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocomotionState {
    Idle,
    Walk,
    Run,
    Sprint,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocomotionPlayback {
    pub state: LocomotionState,
    /// Normalized looping phase in `[0, 1)`.
    pub phase: f32,
    pub playback_rate: f32,
}

impl Default for LocomotionPlayback {
    fn default() -> Self {
        Self {
            state: LocomotionState::Idle,
            phase: 0.0,
            playback_rate: 1.0,
        }
    }
}

impl LocomotionPlayback {
    /// Default cadence, same phase: changing speed shouldn't give the legs whiplash.
    pub fn tick(&mut self, dt: f32, state: LocomotionState) {
        let playback_rate = match state {
            LocomotionState::Idle => 1.0,
            LocomotionState::Walk => 0.9,
            LocomotionState::Run => 1.15,
            LocomotionState::Sprint => 1.35,
        };
        self.tick_with_rate(dt, state, playback_rate);
    }

    /// Set cycles per second: negative flees backwards; zero plays dead.
    /// Negative rates reverse the loop; zero pauses it.
    /// The state is always updated. Non-finite rates leave rate and phase unchanged;
    /// nonpositive or non-finite dt, or a non-finite phase, leaves phase unchanged.
    pub fn tick_with_rate(&mut self, dt: f32, state: LocomotionState, playback_rate: f32) {
        self.state = state;
        // NaN is not a speed, no matter what the crash report says.
        if !playback_rate.is_finite() {
            return;
        }
        self.playback_rate = playback_rate;
        if dt.is_finite() && dt > 0.0 && self.phase.is_finite() {
            // f64 keeps huge ticks finite. The pedestrian isn't so lucky.
            let advance = f64::from(dt) * f64::from(playback_rate);
            let phase = (f64::from(self.phase) + advance).rem_euclid(1.0) as f32;
            // Rounding can produce 1.0: that's 0.0 wearing a fake moustache.
            self.phase = if phase >= 1.0 {
                0.0
            } else {
                phase
            };
        }
    }
}

/// Authored clips for a presentation actor. The state machine is rig-agnostic:
/// a biped may bind walk/run/sprint clips while a horse or other animal can bind
/// species-specific gait clips to those same semantic slots. All clips are optional
/// so an application can ship only the states it currently owns.
#[derive(Debug, Clone, Default)]
pub struct LocomotionClips {
    pub idle: Option<IndependentClip>,
    pub walk: Option<IndependentClip>,
    pub run: Option<IndependentClip>,
    pub sprint: Option<IndependentClip>,
}

impl LocomotionClips {
    pub fn clip_for(&self, state: LocomotionState) -> Option<&IndependentClip> {
        match state {
            LocomotionState::Idle => self.idle.as_ref(),
            LocomotionState::Walk => self.walk.as_ref(),
            LocomotionState::Run => self.run.as_ref(),
            LocomotionState::Sprint => self.sprint.as_ref(),
        }
    }

    pub fn sample(&self, playback: LocomotionPlayback) -> Option<Vec<Mat4>> {
        let clip = self.clip_for(playback.state)?;
        Some(sample_clip(clip, playback.phase * clip.duration))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrsKey;

    fn clip(name: &str, x: f32) -> IndependentClip {
        IndependentClip {
            name: name.into(),
            duration: 1.0,
            tracks: vec![vec![TrsKey {
                time: 0.0,
                translation: [x, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            }]],
        }
    }

    #[test]
    fn walking_selects_its_authored_clip_and_advances_phase() {
        let clips = LocomotionClips {
            walk: Some(clip("walk", 2.0)),
            ..Default::default()
        };
        let mut playback = LocomotionPlayback::default();
        playback.tick(0.5, LocomotionState::Walk);

        assert_eq!(playback.state, LocomotionState::Walk);
        assert!((playback.phase - 0.45).abs() < 0.0001);
        let pose = clips.sample(playback).expect("walk clip");
        assert!((pose[0].w_axis.x - 2.0).abs() < 0.0001);
    }

    #[test]
    fn missing_state_clip_is_an_explicit_empty_result() {
        let clips = LocomotionClips::default();
        assert!(clips.sample(LocomotionPlayback::default()).is_none());
    }

    #[test]
    fn custom_cadence_can_pause_and_reverse() {
        let mut playback = LocomotionPlayback::default();
        playback.tick_with_rate(0.25, LocomotionState::Walk, 2.0);
        assert_eq!(playback.phase, 0.5);
        assert_eq!(playback.playback_rate, 2.0);
        playback.tick_with_rate(1.0, LocomotionState::Run, 0.0);
        assert_eq!(playback.state, LocomotionState::Run);
        assert_eq!(playback.phase, 0.5);
        playback.tick_with_rate(0.75, LocomotionState::Sprint, -1.0);
        assert_eq!(playback.phase, 0.75);
        assert_eq!(playback.playback_rate, -1.0);
    }

    #[test]
    fn invalid_inputs_and_large_ticks_do_not_poison_phase() {
        let mut playback = LocomotionPlayback::default();
        playback.tick_with_rate(1.0, LocomotionState::Walk, f32::NAN);
        assert_eq!(playback.state, LocomotionState::Walk);
        assert_eq!(playback.playback_rate, 1.0);
        assert_eq!(playback.phase, 0.0);
        playback.tick_with_rate(f32::NAN, LocomotionState::Run, 2.0);
        assert_eq!(playback.state, LocomotionState::Run);
        assert_eq!(playback.playback_rate, 2.0);
        assert_eq!(playback.phase, 0.0);
        playback.tick_with_rate(f32::MAX, LocomotionState::Sprint, f32::MAX);
        assert!((0.0..1.0).contains(&playback.phase));
        playback.phase = 0.0;
        playback.tick_with_rate(f32::MIN_POSITIVE, LocomotionState::Walk, -1.0);
        assert!((0.0..1.0).contains(&playback.phase));
    }
}
