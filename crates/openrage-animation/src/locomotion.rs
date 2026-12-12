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
    pub fn tick(&mut self, dt: f32, state: LocomotionState) {
        self.state = state;
        self.playback_rate = match state {
            LocomotionState::Idle => 1.0,
            LocomotionState::Walk => 0.9,
            LocomotionState::Run => 1.15,
            LocomotionState::Sprint => 1.35,
        };
        if dt.is_finite() && dt > 0.0 {
            self.phase = (self.phase + dt * self.playback_rate).rem_euclid(1.0);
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
}
