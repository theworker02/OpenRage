// Take the pulse between keyframes. The ones on either side have alibis.
//! Independent clip sampling — ORKB `beh.animation-sampling`.
//!
//! OpenRage-authored curves only. Not YCD sequence decode.

use glam::{Mat4, Quat, Vec3};

use crate::skeleton_eval::local_from_trs;

#[derive(Debug, Clone)]
pub struct TrsKey {
    pub time: f32,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct IndependentClip {
    pub name: String,
    pub duration: f32,
    /// Per-bone key lists (index = bone index).
    pub tracks: Vec<Vec<TrsKey>>,
}

#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub time: f32,
    pub rate: f32,
    pub looping: bool,
    pub finished: bool,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            time: 0.0,
            rate: 1.0,
            looping: true,
            finished: false,
        }
    }
}

impl PlaybackState {
    /// Advance by dt * rate, wrapping loops or clamping one-shot playback.
    /// For positive durations, loops never finish. For one-shots, a zero step
    /// preserves finished; a nonzero step checks the endpoint in its direction.
    /// Nonpositive or non-finite durations finish without advancing.
    pub fn advance(&mut self, dt: f32, duration: f32) {
        if !duration.is_finite() || duration <= 0.0 {
            self.finished = true;
            return;
        }
        let step = dt * self.rate;
        self.time += step;
        if self.looping {
            // Loops never die; they just wrap around, even in reverse.
            self.time = self.time.rem_euclid(duration);
            self.finished = false;
        } else {
            // The rewind button deserves a seatbelt too.
            self.time = self.time.clamp(0.0, duration);
            if step > 0.0 {
                self.finished = self.time >= duration;
            } else if step < 0.0 {
                self.finished = self.time <= 0.0;
            }
        }
    }
}

pub fn sample_clip(clip: &IndependentClip, time: f32) -> Vec<Mat4> {
    let mut locals = Vec::with_capacity(clip.tracks.len());
    for keys in &clip.tracks {
        locals.push(sample_track(keys, time, clip.duration));
    }
    locals
}

fn sample_track(keys: &[TrsKey], time: f32, duration: f32) -> Mat4 {
    if keys.is_empty() {
        return Mat4::IDENTITY;
    }
    if keys.len() == 1 {
        return local_from_trs(keys[0].rotation, keys[0].translation, keys[0].scale);
    }
    let t = if duration > 0.0 {
        time.clamp(0.0, duration)
    } else {
        time
    };
    let mut i = 0;
    while i + 1 < keys.len() && keys[i + 1].time < t {
        i += 1;
    }
    let a = &keys[i];
    let b = &keys[(i + 1).min(keys.len() - 1)];
    let span = (b.time - a.time).max(1e-6);
    let u = ((t - a.time) / span).clamp(0.0, 1.0);
    let ta = Vec3::from_array(a.translation);
    let tb = Vec3::from_array(b.translation);
    let qa =
        Quat::from_xyzw(a.rotation[0], a.rotation[1], a.rotation[2], a.rotation[3]).normalize();
    let qb =
        Quat::from_xyzw(b.rotation[0], b.rotation[1], b.rotation[2], b.rotation[3]).normalize();
    let sa = Vec3::from_array(a.scale);
    let sb = Vec3::from_array(b.scale);
    Mat4::from_scale_rotation_translation(sa.lerp(sb, u), qa.slerp(qb, u), ta.lerp(tb, u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_and_samples_midpoint() {
        let clip = IndependentClip {
            name: "wave".into(),
            duration: 1.0,
            tracks: vec![vec![
                TrsKey {
                    time: 0.0,
                    translation: [0.0, 0.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                },
                TrsKey {
                    time: 1.0,
                    translation: [0.0, 2.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                },
            ]],
        };
        let mut play = PlaybackState {
            looping: true,
            ..Default::default()
        };
        play.advance(0.5, clip.duration);
        let mats = sample_clip(&clip, play.time);
        let y = mats[0].to_scale_rotation_translation().2.y;
        assert!((y - 1.0).abs() < 1e-4, "got {y}");
    }

    #[test]
    fn one_shot_clamps_and_reverses() {
        let mut play = PlaybackState {
            time: 0.5,
            rate: -1.0,
            looping: false,
            finished: false,
        };
        play.advance(0.25, 1.0);
        assert_eq!(play.time, 0.25);
        assert!(!play.finished);
        play.advance(1.0, 1.0);
        assert_eq!(play.time, 0.0);
        assert!(play.finished);
        play.advance(0.0, 1.0);
        assert!(play.finished);
        play.rate = 1.0;
        play.advance(0.25, 1.0);
        assert_eq!(play.time, 0.25);
        assert!(!play.finished);
        play.advance(2.0, 1.0);
        assert_eq!(play.time, 1.0);
        assert!(play.finished);
        play.rate = -1.0;
        play.advance(0.5, 1.0);
        assert_eq!(play.time, 0.5);
        assert!(!play.finished);
    }

    #[test]
    fn looping_wraps_backwards() {
        let mut play = PlaybackState {
            time: 0.25,
            rate: -1.0,
            looping: true,
            finished: true,
        };
        play.advance(0.5, 1.0);
        assert_eq!(play.time, 0.75);
        assert!(!play.finished);
        play.advance(2.0, 1.0);
        assert_eq!(play.time, 0.75);
        assert!(!play.finished);
    }

    #[test]
    fn paused_one_shot_stays_unfinished() {
        let mut play = PlaybackState {
            rate: 0.0,
            looping: false,
            ..Default::default()
        };
        play.advance(1.0, 1.0);
        assert_eq!(play.time, 0.0);
        assert!(!play.finished);
        play.advance(1.0, 0.0);
        assert!(play.finished);
        play.finished = false;
        play.advance(1.0, f32::NAN);
        assert_eq!(play.time, 0.0);
        assert!(play.finished);
    }
}
