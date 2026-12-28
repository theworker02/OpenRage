// Gravity is free. The hospital parking lot is not.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Collision & dynamics host — ORKB `fmt.ybn.foundation`,
//! `beh.aabb-character-controller`, `beh.aabb-vehicle-controller`.
//!
//! Semantic YBN AABBs + OpenRage-designed capsule character and arcade AABB
//! vehicle. No binary YBN decode, no Bullet/Euphoria, no retail tire solver
//! (`unk.vehicle-physics-solver`).

// The crate is safe by default. The `bullet_backend` module contains the only
// reviewed FFI boundary and is compiled solely with its opt-in feature.
#![deny(unsafe_code)]

#[cfg(feature = "bullet-backend")]
#[allow(unsafe_code)]
mod bullet_backend;
mod character;
mod character_response;
mod damage;
mod vehicle;

#[cfg(feature = "bullet-backend")]
pub use bullet_backend::{BulletError, BulletRagdoll, BulletWorld};
pub use character::{
    CharacterBody, CharacterController, CharacterStepReport, sphere_aabb_depenetrate,
    sphere_aabb_overlaps,
};
pub use character_response::{
    ArticulatedRig, BodyPart, CharacterDamageProfile, CharacterHit, CharacterResponseState,
    DamageKind, DamageResult, ReactionTask, ResponseMode,
};
pub use damage::{
    DamageOutcome, DamageZone, DetachablePartProfile, DetachedPartCommand, GlassState, Impact,
    VehicleDamageProfile, VehicleDamageState,
};
pub use vehicle::{VehicleBody, VehicleController, VehicleStepReport};

use openrage_world::{Aabb, YbnDocument};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlMode {
    #[default]
    OnFoot,
    Driving,
}

#[derive(Debug, Default)]
pub struct PhysicsSystem {
    pub ticks: u64,
    pub collision: Option<YbnDocument>,
    pub character: CharacterBody,
    pub controller: CharacterController,
    pub character_response: CharacterResponseState,
    pub vehicle: VehicleBody,
    pub vehicle_controller: VehicleController,
    pub mode: ControlMode,
}

impl PhysicsSystem {
    pub fn tick(&mut self, _dt: f32) {
        self.ticks += 1;
        self.character_response.tick(_dt, self.character.on_ground);
    }

    /// Applies an application-authored character hit and returns a scheduler-facing reaction.
    /// Script or AI hosts must opt in explicitly; they are never mutated from physics ticks.
    pub fn apply_character_hit(&mut self, hit: CharacterHit) -> DamageResult {
        self.character_response
            .apply_hit(CharacterDamageProfile::default(), hit)
    }

    pub fn set_character_invulnerable(&mut self, value: bool) {
        self.character_response.set_invulnerable(value);
    }

    pub fn force_character_ragdoll(&mut self, impulse: openrage_math::Vec3) {
        self.character_response.force_ragdoll(impulse);
    }

    pub fn load_ybn_fixture(&mut self, doc: YbnDocument) {
        self.collision = Some(doc);
    }

    pub fn clear_collision(&mut self) {
        self.collision = None;
    }

    /// Wireframe edges for the viewer overlay (empty if none loaded).
    pub fn debug_aabb_edges(&self) -> Vec<([f32; 3], [f32; 3])> {
        self.collision
            .as_ref()
            .map(|d| d.wireframe_edges())
            .unwrap_or_default()
    }

    pub fn bound_count(&self) -> usize {
        self.collision.as_ref().map(|d| d.bounds.len()).unwrap_or(0)
    }

    pub fn union_aabb(&self) -> Option<openrage_world::Aabb> {
        self.collision.as_ref().and_then(|d| d.union_aabb())
    }

    /// Solid AABBs for movers. Skips bounds whose names end with `_proxy`.
    pub fn solid_aabbs(&self) -> Vec<Aabb> {
        let Some(doc) = self.collision.as_ref() else {
            return Vec::new();
        };
        doc.bounds
            .iter()
            .filter(|b| !b.name.ends_with("_proxy"))
            .map(|b| b.aabb)
            .collect()
    }

    pub fn step_character(
        &mut self,
        wish_xy: openrage_math::Vec3,
        jump: bool,
        dt: f32,
        extra_solids: &[Aabb],
    ) -> CharacterStepReport {
        let mut solids = self.solid_aabbs();
        solids.extend_from_slice(extra_solids);
        // Treat parked vehicle as a solid while on foot.
        if self.mode == ControlMode::OnFoot {
            solids.push(self.vehicle.world_aabb());
        }
        self.controller
            .step(&mut self.character, &solids, wish_xy, jump, dt)
    }

    pub fn step_vehicle(
        &mut self,
        throttle: f32,
        steer: f32,
        dt: f32,
        extra_solids: &[Aabb],
    ) -> VehicleStepReport {
        let mut solids = self.solid_aabbs();
        solids.extend_from_slice(extra_solids);
        self.vehicle_controller
            .step(&mut self.vehicle, &solids, throttle, steer, dt)
    }

    /// Enter vehicle when close enough and on foot. Returns true if entered.
    pub fn try_enter_vehicle(&mut self) -> bool {
        if self.mode != ControlMode::OnFoot {
            return false;
        }
        if self.vehicle.distance_to_feet(self.character.position)
            > self.vehicle_controller.enter_radius
        {
            return false;
        }
        self.mode = ControlMode::Driving;
        self.character.position = self.vehicle.seat_position();
        self.character.velocity = openrage_math::Vec3::ZERO;
        true
    }

    /// Exit vehicle to the side. Returns true if exited.
    pub fn try_exit_vehicle(&mut self) -> bool {
        if self.mode != ControlMode::Driving {
            return false;
        }
        self.mode = ControlMode::OnFoot;
        self.character.position = self.vehicle.exit_position();
        self.character.velocity = openrage_math::Vec3::ZERO;
        self.vehicle.speed = 0.0;
        true
    }

    pub fn toggle_vehicle(&mut self) -> bool {
        match self.mode {
            ControlMode::OnFoot => self.try_enter_vehicle(),
            ControlMode::Driving => self.try_exit_vehicle(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_math::Vec3;
    use openrage_world::{Aabb, CollisionBound, YbnDocument};

    #[test]
    fn debug_edges_follow_loaded_ybn() {
        let mut phys = PhysicsSystem::default();
        assert!(phys.debug_aabb_edges().is_empty());
        phys.load_ybn_fixture(YbnDocument {
            name: "t".into(),
            bounds: vec![CollisionBound {
                name: "box".into(),
                aabb: Aabb::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0)),
                sphere_center: Vec3::ZERO,
                sphere_radius: 0.0,
            }],
            orkb_ids: vec!["fmt.ybn.foundation".into()],
        });
        assert_eq!(phys.bound_count(), 1);
        assert_eq!(phys.debug_aabb_edges().len(), 12);
    }

    #[test]
    fn solid_aabbs_skip_proxy_suffix() {
        let mut phys = PhysicsSystem::default();
        phys.load_ybn_fixture(YbnDocument {
            name: "t".into(),
            bounds: vec![
                CollisionBound {
                    name: "crate_col".into(),
                    aabb: Aabb::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0)),
                    sphere_center: Vec3::ZERO,
                    sphere_radius: 0.0,
                },
                CollisionBound {
                    name: "room_proxy".into(),
                    aabb: Aabb::new(Vec3::new(-2.0, -2.0, 0.0), Vec3::new(2.0, 2.0, 3.0)),
                    sphere_center: Vec3::ZERO,
                    sphere_radius: 0.0,
                },
            ],
            orkb_ids: vec![],
        });
        assert_eq!(phys.solid_aabbs().len(), 1);
    }

    #[test]
    fn fixture_crate_blocks_character() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block_bounds.json"
        );
        let doc = YbnDocument::from_path(path).unwrap();
        let mut phys = PhysicsSystem::default();
        phys.load_ybn_fixture(doc);
        assert_eq!(phys.solid_aabbs().len(), 2); // floor_col + crate_col
        // Park vehicle away from the walk path so it does not block this test.
        phys.vehicle.position = Vec3::new(-5.0, -5.0, 0.45);
        phys.character.position = Vec3::new(-1.0, 2.0, 0.5);
        for _ in 0..90 {
            phys.step_character(Vec3::ZERO, false, 1.0 / 60.0, &[]);
        }
        assert!(phys.character.on_ground);
        for _ in 0..200 {
            phys.step_character(Vec3::new(1.0, 0.0, 0.0), false, 1.0 / 60.0, &[]);
        }
        assert!(
            phys.character.position.x < 0.55,
            "blocked by crate_col, x={}",
            phys.character.position.x
        );
    }

    #[test]
    fn enter_and_drive_then_exit() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block_bounds.json"
        );
        let doc = YbnDocument::from_path(path).unwrap();
        let mut phys = PhysicsSystem::default();
        phys.load_ybn_fixture(doc);
        phys.vehicle.position = Vec3::new(-2.5, -1.5, 0.45);
        phys.character.position = Vec3::new(-2.5, -1.5, 0.0);
        for _ in 0..45 {
            phys.step_character(Vec3::ZERO, false, 1.0 / 60.0, &[]);
        }
        assert!(phys.try_enter_vehicle());
        assert_eq!(phys.mode, ControlMode::Driving);
        for _ in 0..60 {
            phys.step_vehicle(1.0, 0.0, 1.0 / 60.0, &[]);
        }
        assert!(phys.vehicle.speed > 0.5);
        assert!(phys.try_exit_vehicle());
        assert_eq!(phys.mode, ControlMode::OnFoot);
    }

    #[test]
    fn explicit_character_damage_api_does_not_require_an_ai_or_script_dependency() {
        let mut physics = PhysicsSystem::default();
        let result = physics.apply_character_hit(CharacterHit {
            part: BodyPart::Chest,
            kind: DamageKind::Blunt,
            amount: 12.0,
            impulse: Vec3::new(1.0, 0.0, 0.0),
        });
        assert_eq!(result.task, ReactionTask::Stagger);
        assert_eq!(
            physics.character_response.take_reaction_task(),
            ReactionTask::Stagger
        );
    }
}
