// The crumple zone has tendered its resignation in several pieces.
//! Original data-driven vehicle damage state.
//!
//! Collision code supplies normalized impact information; this module produces
//! deformation, glass, detachable-part, and debris-handoff state. It is not a
//! finite-element solver or a parser for handling/fragment metadata.

use openrage_math::Vec3;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DamageZone {
    Front,
    Rear,
    Left,
    Right,
    Roof,
    Undercarriage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassState {
    Intact,
    Cracked,
    Shattered,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    pub zone: DamageZone,
    /// Application-supplied normalized impulse magnitude.
    pub impulse: f32,
    pub direction: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetachablePartProfile {
    pub id: String,
    pub zone: DamageZone,
    pub detach_impulse: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDamageProfile {
    pub deformation_multiplier: f32,
    pub deformation_limit: f32,
    pub crack_impulse: f32,
    pub shatter_impulse: f32,
    pub parts: Vec<DetachablePartProfile>,
}

impl Default for VehicleDamageProfile {
    fn default() -> Self {
        Self {
            deformation_multiplier: 0.1,
            deformation_limit: 1.0,
            crack_impulse: 2.0,
            shatter_impulse: 5.0,
            parts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetachedPartCommand {
    pub id: String,
    pub inherited_velocity: Vec3,
    pub impulse: Vec3,
    /// Cleanup eligibility, expressed as a host-owned lifetime budget.
    pub lifetime_seconds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageOutcome {
    pub zone_deformation: f32,
    pub glass: GlassState,
    pub detached: Vec<DetachedPartCommand>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDamageState {
    deformation: BTreeMap<DamageZone, f32>,
    glass: BTreeMap<String, GlassState>,
    detached_parts: BTreeMap<String, bool>,
}

impl Default for VehicleDamageState {
    fn default() -> Self {
        Self {
            deformation: BTreeMap::new(),
            glass: BTreeMap::new(),
            detached_parts: BTreeMap::new(),
        }
    }
}

impl VehicleDamageState {
    pub fn deformation(&self, zone: DamageZone) -> f32 {
        self.deformation.get(&zone).copied().unwrap_or(0.0)
    }
    pub fn glass(&self, pane: &str) -> GlassState {
        self.glass.get(pane).copied().unwrap_or(GlassState::Intact)
    }
    pub fn part_is_detached(&self, id: &str) -> bool {
        self.detached_parts.get(id).copied().unwrap_or(false)
    }

    /// Applies an impact. `pane` is an authored glass identifier; passing `None`
    /// leaves glass state unchanged. Velocity is forwarded only in debris commands.
    pub fn apply_impact(
        &mut self,
        profile: &VehicleDamageProfile,
        impact: Impact,
        pane: Option<&str>,
        inherited_velocity: Vec3,
    ) -> DamageOutcome {
        let impulse = finite_nonnegative(impact.impulse);
        let limit = finite_nonnegative(profile.deformation_limit);
        let current = self.deformation(impact.zone);
        let deformation =
            (current + impulse * finite_nonnegative(profile.deformation_multiplier)).min(limit);
        self.deformation.insert(impact.zone, deformation);

        let glass = pane.map_or(GlassState::Intact, |pane| {
            let next = if impulse >= finite_nonnegative(profile.shatter_impulse) {
                GlassState::Shattered
            } else if impulse >= finite_nonnegative(profile.crack_impulse)
                && self.glass(pane) == GlassState::Intact
            {
                GlassState::Cracked
            } else {
                self.glass(pane)
            };
            self.glass.insert(pane.to_string(), next);
            next
        });

        let direction = normalized_or_zero(impact.direction);
        let detached = profile
            .parts
            .iter()
            .filter_map(|part| {
                (part.zone == impact.zone
                    && impulse >= finite_nonnegative(part.detach_impulse)
                    && !self.part_is_detached(&part.id))
                .then(|| {
                    self.detached_parts.insert(part.id.clone(), true);
                    DetachedPartCommand {
                        id: part.id.clone(),
                        inherited_velocity,
                        impulse: Vec3::new(
                            direction.x * impulse,
                            direction.y * impulse,
                            direction.z * impulse,
                        ),
                        lifetime_seconds: 20.0,
                    }
                })
            })
            .collect();

        DamageOutcome {
            zone_deformation: deformation,
            glass,
            detached,
        }
    }
}

fn finite_nonnegative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
fn normalized_or_zero(value: Vec3) -> Vec3 {
    let length = (value.x * value.x + value.y * value.y + value.z * value.z).sqrt();
    if length.is_finite() && length > 0.0001 {
        Vec3::new(value.x / length, value.y / length, value.z / length)
    } else {
        Vec3::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> VehicleDamageProfile {
        VehicleDamageProfile {
            deformation_multiplier: 0.2,
            deformation_limit: 1.0,
            crack_impulse: 2.0,
            shatter_impulse: 5.0,
            parts: vec![DetachablePartProfile {
                id: "hood".into(),
                zone: DamageZone::Front,
                detach_impulse: 4.0,
            }],
        }
    }

    #[test]
    fn impacts_deform_crack_then_shatter_and_detach_once() {
        let mut state = VehicleDamageState::default();
        let velocity = Vec3::new(5.0, 0.0, 0.0);
        let cracked = state.apply_impact(
            &profile(),
            Impact {
                zone: DamageZone::Front,
                impulse: 3.0,
                direction: Vec3::new(1.0, 0.0, 0.0),
            },
            Some("windshield"),
            velocity,
        );
        assert_eq!(cracked.glass, GlassState::Cracked);
        assert!((cracked.zone_deformation - 0.6).abs() < 0.0001);
        assert!(cracked.detached.is_empty());

        let shattered = state.apply_impact(
            &profile(),
            Impact {
                zone: DamageZone::Front,
                impulse: 5.0,
                direction: Vec3::new(1.0, 0.0, 0.0),
            },
            Some("windshield"),
            velocity,
        );
        assert_eq!(shattered.glass, GlassState::Shattered);
        assert_eq!(shattered.detached.len(), 1);
        assert!(state.part_is_detached("hood"));
        let repeat = state.apply_impact(
            &profile(),
            Impact {
                zone: DamageZone::Front,
                impulse: 8.0,
                direction: Vec3::new(1.0, 0.0, 0.0),
            },
            Some("windshield"),
            velocity,
        );
        assert!(repeat.detached.is_empty());
    }
}
