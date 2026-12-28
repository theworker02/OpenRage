// Walking is a controlled fall with excellent public relations.
//! OpenRage ped move-blend-ratio host — ORKB `beh.locomotion`.
//!
//! **independent_design.** Band thresholds, lerp rate, and how min/max/desired/override
//! combine are OpenRage choices. They are **not** Rockstar engine constants
//! (`unk.locomotion-move-network`). Script-visible native *names* come from the pinned
//! ped/anim/task signature snapshot.

use crate::task::PedId;
use std::collections::BTreeMap;

/// Classifier band for `IS_MOVE_BLEND_RATIO_*` (OpenRage thresholds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveBlendBand {
    Still,
    Walking,
    Running,
    Sprinting,
}

/// OpenRage band edges on the **effective** scalar MBR (after clamps × rate override).
/// Not sourced from the engine — see `research/specifications/locomotion.md`.
pub mod thresholds {
    pub const STILL_MAX: f32 = 0.1;
    pub const WALK_MAX: f32 = 1.5;
    pub const RUN_MAX: f32 = 2.5;
    /// Approach rate toward desired (units of MBR per second).
    pub const APPROACH_PER_SEC: f32 = 4.0;
    pub const DEFAULT_MIN: f32 = 0.0;
    pub const DEFAULT_MAX: f32 = 3.0;
    pub const DEFAULT_RATE: f32 = 1.0;
}

#[derive(Debug, Clone)]
pub struct PedLocomotion {
    pub desired: f32,
    pub current: f32,
    /// Planar components for a future `GET_PED_CURRENT_MOVE_BLEND_RATIO` host (forward, strafe).
    pub current_xy: [f32; 2],
    pub min: f32,
    pub max: f32,
    /// Multiplier applied when reading effective MBR. Cleared unless re-applied (OpenRage).
    pub rate_override: f32,
    pub rate_override_fresh: bool,
}

impl Default for PedLocomotion {
    fn default() -> Self {
        Self {
            desired: 0.0,
            current: 0.0,
            current_xy: [0.0, 0.0],
            min: thresholds::DEFAULT_MIN,
            max: thresholds::DEFAULT_MAX,
            rate_override: thresholds::DEFAULT_RATE,
            rate_override_fresh: false,
        }
    }
}

impl PedLocomotion {
    pub fn clamped_desired(&self) -> f32 {
        self.desired.clamp(self.min, self.max)
    }

    /// Scalar used for band classifiers and reporting.
    pub fn effective(&self) -> f32 {
        let rate = if self.rate_override_fresh {
            self.rate_override
        } else {
            thresholds::DEFAULT_RATE
        };
        (self.current * rate).clamp(self.min, self.max)
    }

    pub fn band(&self) -> MoveBlendBand {
        band_of(self.effective())
    }

    pub fn tick(&mut self, dt_sec: f32) {
        let target = self.clamped_desired();
        let max_step = thresholds::APPROACH_PER_SEC * dt_sec.max(0.0);
        let delta = target - self.current;
        if delta.abs() <= max_step {
            self.current = target;
        } else {
            self.current += max_step.copysign(delta);
        }
        // Forward-only planar stub: X = effective forward, Y = 0 strafe.
        let eff = self.effective();
        self.current_xy = [eff, 0.0];
        // Rate override must be re-applied each frame (OpenRage policy mirroring community notes).
        self.rate_override_fresh = false;
    }
}

pub fn band_of(mbr: f32) -> MoveBlendBand {
    let a = mbr.abs();
    if a < thresholds::STILL_MAX {
        MoveBlendBand::Still
    } else if a < thresholds::WALK_MAX {
        MoveBlendBand::Walking
    } else if a < thresholds::RUN_MAX {
        MoveBlendBand::Running
    } else {
        MoveBlendBand::Sprinting
    }
}

#[derive(Debug, Default)]
pub struct LocomotionSystem {
    peds: BTreeMap<PedId, PedLocomotion>,
}

impl LocomotionSystem {
    pub fn ped_mut(&mut self, ped: PedId) -> &mut PedLocomotion {
        self.peds.entry(ped).or_default()
    }

    pub fn ped(&self, ped: PedId) -> Option<&PedLocomotion> {
        self.peds.get(&ped)
    }

    pub fn set_desired(&mut self, ped: PedId, value: f32) {
        self.ped_mut(ped).desired = value;
    }

    pub fn desired(&self, ped: PedId) -> f32 {
        self.ped(ped).map(|p| p.desired).unwrap_or(0.0)
    }

    pub fn set_min(&mut self, ped: PedId, value: f32) {
        let p = self.ped_mut(ped);
        p.min = value;
        if p.max < p.min {
            p.max = p.min;
        }
    }

    pub fn set_max(&mut self, ped: PedId, value: f32) {
        let p = self.ped_mut(ped);
        p.max = value;
        if p.min > p.max {
            p.min = p.max;
        }
    }

    pub fn set_rate_override(&mut self, ped: PedId, value: f32) {
        let p = self.ped_mut(ped);
        p.rate_override = value.max(0.0);
        p.rate_override_fresh = true;
    }

    pub fn tick(&mut self, dt_sec: f32) {
        for p in self.peds.values_mut() {
            p.tick(dt_sec);
        }
    }

    pub fn band(&self, ped: PedId) -> MoveBlendBand {
        self.ped(ped)
            .map(PedLocomotion::band)
            .unwrap_or(MoveBlendBand::Still)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_use_openrage_thresholds() {
        assert_eq!(band_of(0.0), MoveBlendBand::Still);
        assert_eq!(band_of(1.0), MoveBlendBand::Walking);
        assert_eq!(band_of(2.0), MoveBlendBand::Running);
        assert_eq!(band_of(3.0), MoveBlendBand::Sprinting);
    }

    #[test]
    fn approaches_desired_and_classifies() {
        let mut sys = LocomotionSystem::default();
        let ped = PedId(1);
        sys.set_desired(ped, 2.0);
        for _ in 0..30 {
            sys.tick(1.0 / 60.0);
        }
        assert!(sys.ped(ped).unwrap().current > 1.5);
        assert_eq!(sys.band(ped), MoveBlendBand::Running);
    }

    #[test]
    fn rate_override_expires_without_refresh() {
        let mut sys = LocomotionSystem::default();
        let ped = PedId(2);
        sys.set_desired(ped, 1.0);
        sys.ped_mut(ped).current = 1.0;
        sys.set_rate_override(ped, 3.0);
        assert_eq!(sys.band(ped), MoveBlendBand::Sprinting);
        sys.tick(0.0);
        assert_eq!(sys.band(ped), MoveBlendBand::Walking);
    }
}
