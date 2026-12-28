// The wall declined to move. Negotiations are now sideways.
//! Original character injury, balance, and ragdoll-response state.
//!
//! This module coordinates gameplay-facing state and host-facing requests. It is
//! not an articulated-body solver, a NaturalMotion implementation, or a claim of
//! compatibility with any commercial-game ped system.

use openrage_math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BodyPart {
    Head,
    Chest,
    Pelvis,
    UpperArmLeft,
    UpperArmRight,
    LowerArmLeft,
    LowerArmRight,
    HandLeft,
    HandRight,
    ThighLeft,
    ThighRight,
    CalfLeft,
    CalfRight,
    FootLeft,
    FootRight,
}

/// A stable, application-owned physical-rig description for backend adapters.
#[derive(Debug, Clone, PartialEq)]
pub struct ArticulatedRig {
    pub parts: Vec<BodyPart>,
}

impl Default for ArticulatedRig {
    fn default() -> Self {
        Self {
            parts: vec![
                BodyPart::Pelvis,
                BodyPart::Chest,
                BodyPart::Head,
                BodyPart::UpperArmLeft,
                BodyPart::UpperArmRight,
                BodyPart::LowerArmLeft,
                BodyPart::LowerArmRight,
                BodyPart::HandLeft,
                BodyPart::HandRight,
                BodyPart::ThighLeft,
                BodyPart::ThighRight,
                BodyPart::CalfLeft,
                BodyPart::CalfRight,
                BodyPart::FootLeft,
                BodyPart::FootRight,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageKind {
    Ballistic,
    Blunt,
    Explosion,
    Fire,
    Fall,
    Water,
    Electric,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterHit {
    pub part: BodyPart,
    pub kind: DamageKind,
    /// OpenRage application-supplied pre-multiplier damage.
    pub amount: f32,
    /// World-space knockback direction; normalized defensively.
    pub impulse: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseMode {
    Upright,
    Staggering,
    Bracing,
    Ragdoll,
    Recovering,
    Incapacitated,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionTask {
    None,
    Flinch,
    Stagger,
    Fall,
    Flee,
    Die,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterDamageProfile {
    pub max_health: f32,
    pub max_armor: f32,
    pub head_multiplier: f32,
    pub limb_multiplier: f32,
    pub explosive_multiplier: f32,
    pub fire_multiplier: f32,
    pub balance_impulse: f32,
    pub ragdoll_impulse: f32,
}

impl Default for CharacterDamageProfile {
    fn default() -> Self {
        Self {
            max_health: 100.0,
            max_armor: 50.0,
            head_multiplier: 2.5,
            limb_multiplier: 0.7,
            explosive_multiplier: 1.4,
            fire_multiplier: 1.2,
            balance_impulse: 8.0,
            ragdoll_impulse: 18.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageResult {
    pub applied_damage: f32,
    pub armor_absorbed: f32,
    pub health: f32,
    pub mode: ResponseMode,
    pub task: ReactionTask,
    pub impulse: Vec3,
}

/// Controlled state used by a physics backend, animator, AI scheduler, and script host.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterResponseState {
    pub rig: ArticulatedRig,
    pub health: f32,
    pub armor: f32,
    pub stamina: f32,
    pub mode: ResponseMode,
    pub physics_weight: f32,
    pub balance: f32,
    pub last_impulse: Vec3,
    pub pending_task: ReactionTask,
    invulnerable: bool,
    recovery_seconds: f32,
}

impl CharacterResponseState {
    pub fn new(profile: CharacterDamageProfile) -> Self {
        Self {
            rig: ArticulatedRig::default(),
            health: finite_nonnegative(profile.max_health),
            armor: finite_nonnegative(profile.max_armor),
            stamina: 100.0,
            mode: ResponseMode::Upright,
            physics_weight: 0.0,
            balance: 1.0,
            last_impulse: Vec3::ZERO,
            pending_task: ReactionTask::None,
            invulnerable: false,
            recovery_seconds: 0.0,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0.0 && self.mode != ResponseMode::Dead
    }

    pub fn set_invulnerable(&mut self, value: bool) {
        self.invulnerable = value;
    }

    pub fn apply_hit(
        &mut self,
        profile: CharacterDamageProfile,
        hit: CharacterHit,
    ) -> DamageResult {
        if !self.is_alive() || self.invulnerable {
            return self.result(0.0, 0.0);
        }
        let mut amount = finite_nonnegative(hit.amount) * body_multiplier(profile, hit.part);
        amount *= match hit.kind {
            DamageKind::Explosion => finite_nonnegative(profile.explosive_multiplier),
            DamageKind::Fire => finite_nonnegative(profile.fire_multiplier),
            _ => 1.0,
        };
        let armor_absorbed = self.armor.min(amount);
        self.armor -= armor_absorbed;
        let applied_damage = amount - armor_absorbed;
        self.health = (self.health - applied_damage).max(0.0);
        self.last_impulse = scale(
            normalized_or_zero(hit.impulse),
            impulse_scale(hit.kind, amount),
        );
        let impulse = length(self.last_impulse);
        if self.health <= 0.0 {
            self.mode = ResponseMode::Dead;
            self.physics_weight = 1.0;
            self.pending_task = ReactionTask::Die;
        } else if impulse >= finite_nonnegative(profile.ragdoll_impulse) {
            self.enter_ragdoll(ReactionTask::Fall);
        } else if impulse >= finite_nonnegative(profile.balance_impulse) {
            self.mode = ResponseMode::Bracing;
            self.physics_weight = 0.55;
            self.balance = (self.balance - impulse / 40.0).max(0.0);
            self.pending_task = ReactionTask::Stagger;
        } else {
            self.mode = ResponseMode::Staggering;
            self.physics_weight = 0.2;
            self.pending_task = ReactionTask::Flinch;
        }
        self.result(applied_damage, armor_absorbed)
    }

    pub fn force_ragdoll(&mut self, impulse: Vec3) {
        if self.is_alive() {
            self.last_impulse = impulse;
            self.enter_ragdoll(ReactionTask::Fall);
        }
    }

    pub fn tick(&mut self, dt: f32, grounded: bool) {
        let dt = finite_nonnegative(dt).min(0.25);
        match self.mode {
            ResponseMode::Staggering => {
                self.physics_weight = (self.physics_weight - dt * 2.0).max(0.0);
                if self.physics_weight == 0.0 {
                    self.mode = ResponseMode::Upright;
                }
            }
            ResponseMode::Bracing => {
                self.balance = (self.balance + dt * 0.45).min(1.0);
                self.physics_weight = (self.physics_weight - dt * 0.7).max(0.0);
                if self.balance > 0.75 && self.physics_weight < 0.1 {
                    self.mode = ResponseMode::Upright;
                }
            }
            ResponseMode::Ragdoll if grounded => {
                self.recovery_seconds += dt;
                if self.recovery_seconds >= 0.75 {
                    self.mode = ResponseMode::Recovering;
                    self.physics_weight = 0.65;
                }
            }
            ResponseMode::Recovering => {
                self.physics_weight = (self.physics_weight - dt).max(0.0);
                if self.physics_weight == 0.0 {
                    self.mode = ResponseMode::Upright;
                    self.balance = 1.0;
                }
            }
            _ => {}
        }
    }

    /// One-shot handoff for AI schedulers. The caller owns task replacement policy.
    pub fn take_reaction_task(&mut self) -> ReactionTask {
        std::mem::replace(&mut self.pending_task, ReactionTask::None)
    }

    fn enter_ragdoll(&mut self, task: ReactionTask) {
        self.mode = ResponseMode::Ragdoll;
        self.physics_weight = 1.0;
        self.balance = 0.0;
        self.recovery_seconds = 0.0;
        self.pending_task = task;
    }

    fn result(&self, applied_damage: f32, armor_absorbed: f32) -> DamageResult {
        DamageResult {
            applied_damage,
            armor_absorbed,
            health: self.health,
            mode: self.mode,
            task: self.pending_task,
            impulse: self.last_impulse,
        }
    }
}

impl Default for CharacterResponseState {
    fn default() -> Self {
        Self::new(CharacterDamageProfile::default())
    }
}

fn body_multiplier(profile: CharacterDamageProfile, part: BodyPart) -> f32 {
    match part {
        BodyPart::Head => finite_nonnegative(profile.head_multiplier),
        BodyPart::UpperArmLeft
        | BodyPart::UpperArmRight
        | BodyPart::LowerArmLeft
        | BodyPart::LowerArmRight
        | BodyPart::HandLeft
        | BodyPart::HandRight
        | BodyPart::ThighLeft
        | BodyPart::ThighRight
        | BodyPart::CalfLeft
        | BodyPart::CalfRight
        | BodyPart::FootLeft
        | BodyPart::FootRight => finite_nonnegative(profile.limb_multiplier),
        _ => 1.0,
    }
}
fn impulse_scale(kind: DamageKind, damage: f32) -> f32 {
    let kind_scale = match kind {
        DamageKind::Explosion => 3.0,
        DamageKind::Fall => 1.8,
        DamageKind::Blunt => 1.3,
        _ => 1.0,
    };
    damage * kind_scale
}
fn finite_nonnegative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
fn length(v: Vec3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}
fn scale(v: Vec3, scalar: f32) -> Vec3 {
    Vec3::new(v.x * scalar, v.y * scalar, v.z * scalar)
}
fn normalized_or_zero(v: Vec3) -> Vec3 {
    let l = length(v);
    if l > 0.0001 && l.is_finite() {
        Vec3::new(v.x / l, v.y / l, v.z / l)
    } else {
        Vec3::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn armor_and_head_hit_resolve_before_active_response() {
        let mut state = CharacterResponseState::default();
        let result = state.apply_hit(
            CharacterDamageProfile::default(),
            CharacterHit {
                part: BodyPart::Head,
                kind: DamageKind::Ballistic,
                amount: 3.6,
                impulse: Vec3::new(1.0, 0.0, 0.0),
            },
        );
        assert_eq!(result.armor_absorbed, 9.0);
        assert_eq!(result.applied_damage, 0.0);
        assert_eq!(result.task, ReactionTask::Stagger);
    }
    #[test]
    fn explosive_hit_enters_ragdoll_then_recovers_when_grounded() {
        let mut state = CharacterResponseState::default();
        state.apply_hit(
            CharacterDamageProfile::default(),
            CharacterHit {
                part: BodyPart::Chest,
                kind: DamageKind::Explosion,
                amount: 20.0,
                impulse: Vec3::new(1.0, 0.0, 0.0),
            },
        );
        assert_eq!(state.mode, ResponseMode::Ragdoll);
        for _ in 0..100 {
            state.tick(1.0 / 60.0, true);
        }
        assert_eq!(state.mode, ResponseMode::Upright);
    }
    #[test]
    fn invulnerability_blocks_damage_but_not_explicit_control() {
        let mut state = CharacterResponseState::default();
        state.set_invulnerable(true);
        assert_eq!(
            state
                .apply_hit(
                    CharacterDamageProfile::default(),
                    CharacterHit {
                        part: BodyPart::Chest,
                        kind: DamageKind::Fire,
                        amount: 50.0,
                        impulse: Vec3::ZERO
                    }
                )
                .applied_damage,
            0.0
        );
        state.force_ragdoll(Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(state.mode, ResponseMode::Ragdoll);
    }
}
