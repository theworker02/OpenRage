// Four feet, one gait, absolutely no insurance.
//! Original animal gait and temperament selector for authored animation clips.
//!
//! This is a semantic controller that selects a gait and playback intent. It does
//! not implement Rockstar motion matching, horse AI, or retail animation data.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimalGait {
    Stand,
    Walk,
    Trot,
    Canter,
    Gallop,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimalMotionInput {
    pub speed: f32,
    pub requested_speed: f32,
    pub turn_rate: f32,
    pub agitation: f32,
    pub obstacle_distance: Option<f32>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimalGaitOutput {
    pub gait: AnimalGait,
    pub playback_rate: f32,
    pub should_stop_match: bool,
    pub control_scale: f32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimalGaitProfile {
    pub walk_speed: f32,
    pub trot_speed: f32,
    pub canter_speed: f32,
    pub gallop_speed: f32,
    pub stop_distance: f32,
}
impl Default for AnimalGaitProfile {
    fn default() -> Self {
        Self {
            walk_speed: 0.2,
            trot_speed: 2.0,
            canter_speed: 4.5,
            gallop_speed: 7.0,
            stop_distance: 2.0,
        }
    }
}

impl AnimalGaitProfile {
    pub fn select(self, input: AnimalMotionInput) -> AnimalGaitOutput {
        let speed = finite(input.speed).max(finite(input.requested_speed) * 0.35);
        let agitation = finite(input.agitation).clamp(0.0, 1.0);
        let gait = if speed < self.walk_speed {
            AnimalGait::Stand
        } else if speed < self.trot_speed {
            AnimalGait::Walk
        } else if speed < self.canter_speed {
            AnimalGait::Trot
        } else if speed < self.gallop_speed || agitation < 0.55 {
            AnimalGait::Canter
        } else {
            AnimalGait::Gallop
        };
        let stop = input.obstacle_distance.is_some_and(|distance| {
            distance.is_finite()
                && distance >= 0.0
                && distance <= self.stop_distance * (1.0 + speed * 0.15)
        });
        // Left turns count too. The fence doesn't care which way you hit it.
        let turning_penalty = (finite(input.turn_rate.abs()) / 3.0).clamp(0.0, 0.45);
        // If the wall wins, give the statue the standing gait's rate.
        let gait = if stop { AnimalGait::Stand } else { gait };
        AnimalGaitOutput {
            gait,
            playback_rate: gait_rate(gait) * (1.0 - turning_penalty),
            should_stop_match: stop,
            control_scale: (1.0 - agitation * 0.20 - turning_penalty).clamp(0.35, 1.0),
        }
    }
}
fn gait_rate(gait: AnimalGait) -> f32 {
    match gait {
        AnimalGait::Stand => 1.0,
        AnimalGait::Walk => 0.9,
        AnimalGait::Trot => 1.05,
        AnimalGait::Canter => 1.2,
        AnimalGait::Gallop => 1.35,
    }
}
fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn high_agitation_allows_gallop() {
        let output = AnimalGaitProfile::default().select(AnimalMotionInput {
            speed: 8.0,
            requested_speed: 8.0,
            turn_rate: 0.0,
            agitation: 0.8,
            obstacle_distance: None,
        });
        assert_eq!(output.gait, AnimalGait::Gallop);
    }
    #[test]
    fn obstacle_requests_authored_stop_match() {
        let output = AnimalGaitProfile::default().select(AnimalMotionInput {
            speed: 5.0,
            requested_speed: 5.0,
            turn_rate: 0.0,
            agitation: 0.0,
            obstacle_distance: Some(1.0),
        });
        assert!(output.should_stop_match);
        assert_eq!(output.gait, AnimalGait::Stand);
        assert_eq!(output.playback_rate, gait_rate(AnimalGait::Stand));
    }
    #[test]
    fn turns_are_symmetric() {
        let profile = AnimalGaitProfile::default();
        let input = AnimalMotionInput {
            speed: 4.0,
            requested_speed: 4.0,
            turn_rate: 1.0,
            agitation: 0.0,
            obstacle_distance: None,
        };
        let right = profile.select(input);
        let left = profile.select(AnimalMotionInput { turn_rate: -1.0, ..input });
        let straight = profile.select(AnimalMotionInput { turn_rate: 0.0, ..input });
        assert_eq!(left.playback_rate, right.playback_rate);
        assert_eq!(left.control_scale, right.control_scale);
        assert!(left.playback_rate < straight.playback_rate);
    }
}
