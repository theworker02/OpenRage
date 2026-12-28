// The bridge to Bullet has a very literal impact assessment.
//! Optional native Bullet backend through a narrow OpenRage-owned C ABI.
//!
//! Enabled only with `--features bullet-backend`. The official source is pinned as
//! `vendor/bullet3`; its zlib license is retained in that submodule and acknowledged
//! in `THIRD_PARTY_NOTICES.md`.

use openrage_math::Vec3;
use std::ptr::NonNull;

#[repr(C)]
struct RawWorld {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn or_bullet_world_new() -> *mut RawWorld;
    fn or_bullet_world_destroy(world: *mut RawWorld);
    fn or_bullet_world_add_sphere(
        world: *mut RawWorld,
        radius: f32,
        mass: f32,
        x: f32,
        y: f32,
        z: f32,
    ) -> i32;
    fn or_bullet_world_add_capsule(
        world: *mut RawWorld,
        radius: f32,
        height: f32,
        mass: f32,
        x: f32,
        y: f32,
        z: f32,
    ) -> i32;
    fn or_bullet_world_add_cone_twist(
        world: *mut RawWorld,
        parent: i32,
        child: i32,
        parent_z: f32,
        child_z: f32,
        swing: f32,
        twist: f32,
    ) -> i32;
    fn or_bullet_world_apply_torque(
        world: *mut RawWorld,
        index: i32,
        x: f32,
        y: f32,
        z: f32,
    ) -> i32;
    fn or_bullet_world_step(world: *mut RawWorld, seconds: f32, max_substeps: i32) -> i32;
    fn or_bullet_world_body_position(
        world: *mut RawWorld,
        index: i32,
        x: *mut f32,
        y: *mut f32,
        z: *mut f32,
    ) -> i32;
}

#[derive(Debug)]
pub struct BulletWorld {
    raw: NonNull<RawWorld>,
}

impl BulletWorld {
    pub fn new() -> Result<Self, BulletError> {
        let raw = unsafe { or_bullet_world_new() };
        NonNull::new(raw)
            .map(|raw| Self { raw })
            .ok_or(BulletError::Allocation)
    }
    pub fn add_sphere(
        &mut self,
        radius: f32,
        mass: f32,
        position: Vec3,
    ) -> Result<u32, BulletError> {
        if !radius.is_finite() || radius <= 0.0 || !mass.is_finite() || mass < 0.0 {
            return Err(BulletError::InvalidInput);
        }
        let index = unsafe {
            or_bullet_world_add_sphere(
                self.raw.as_ptr(),
                radius,
                mass,
                position.x,
                position.y,
                position.z,
            )
        };
        u32::try_from(index).map_err(|_| BulletError::Native)
    }
    pub fn add_capsule(
        &mut self,
        radius: f32,
        height: f32,
        mass: f32,
        position: Vec3,
    ) -> Result<u32, BulletError> {
        if !valid_nonnegative(radius)
            || radius == 0.0
            || !valid_nonnegative(height)
            || !valid_nonnegative(mass)
        {
            return Err(BulletError::InvalidInput);
        }
        let index = unsafe {
            or_bullet_world_add_capsule(
                self.raw.as_ptr(),
                radius,
                height,
                mass,
                position.x,
                position.y,
                position.z,
            )
        };
        u32::try_from(index).map_err(|_| BulletError::Native)
    }
    pub fn add_cone_twist(
        &mut self,
        parent: u32,
        child: u32,
        parent_anchor_z: f32,
        child_anchor_z: f32,
        swing_limit: f32,
        twist_limit: f32,
    ) -> Result<u32, BulletError> {
        if !parent_anchor_z.is_finite()
            || !child_anchor_z.is_finite()
            || !valid_nonnegative(swing_limit)
            || !valid_nonnegative(twist_limit)
        {
            return Err(BulletError::InvalidInput);
        }
        let joint = unsafe {
            or_bullet_world_add_cone_twist(
                self.raw.as_ptr(),
                checked_index(parent)?,
                checked_index(child)?,
                parent_anchor_z,
                child_anchor_z,
                swing_limit,
                twist_limit,
            )
        };
        u32::try_from(joint).map_err(|_| BulletError::Native)
    }
    pub fn apply_balance_torque(&mut self, body: u32, torque: Vec3) -> Result<(), BulletError> {
        if ![torque.x, torque.y, torque.z]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err(BulletError::InvalidInput);
        }
        let result = unsafe {
            or_bullet_world_apply_torque(
                self.raw.as_ptr(),
                checked_index(body)?,
                torque.x,
                torque.y,
                torque.z,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(BulletError::Native)
        }
    }
    pub fn step(&mut self, seconds: f32, max_substeps: u32) -> Result<u32, BulletError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(BulletError::InvalidInput);
        }
        let result = unsafe {
            or_bullet_world_step(
                self.raw.as_ptr(),
                seconds,
                i32::try_from(max_substeps).unwrap_or(i32::MAX),
            )
        };
        u32::try_from(result).map_err(|_| BulletError::Native)
    }
    pub fn body_position(&self, body: u32) -> Result<Vec3, BulletError> {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut z = 0.0;
        let ok = unsafe {
            or_bullet_world_body_position(
                self.raw.as_ptr(),
                i32::try_from(body).map_err(|_| BulletError::InvalidInput)?,
                &mut x,
                &mut y,
                &mut z,
            )
        };
        if ok == 0 {
            Ok(Vec3::new(x, y, z))
        } else {
            Err(BulletError::Native)
        }
    }
}

/// Original three-body articulated test rig. This is a Bullet constraint setup,
/// not a model of a commercial-game character skeleton or active-motor system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulletRagdoll {
    pub pelvis: u32,
    pub chest: u32,
    pub head: u32,
    pub spine_joint: u32,
    pub neck_joint: u32,
}

impl BulletRagdoll {
    pub fn spawn(world: &mut BulletWorld, origin: Vec3) -> Result<Self, BulletError> {
        let pelvis = world.add_capsule(0.22, 0.30, 8.0, origin)?;
        let chest = world.add_capsule(
            0.25,
            0.42,
            10.0,
            Vec3::new(origin.x, origin.y, origin.z + 0.48),
        )?;
        let head = world.add_sphere(0.16, 4.0, Vec3::new(origin.x, origin.y, origin.z + 0.92))?;
        let spine_joint = world.add_cone_twist(pelvis, chest, 0.22, -0.25, 0.45, 0.25)?;
        let neck_joint = world.add_cone_twist(chest, head, 0.28, -0.14, 0.40, 0.20)?;
        Ok(Self {
            pelvis,
            chest,
            head,
            spine_joint,
            neck_joint,
        })
    }
    pub fn apply_balance_torque(
        &self,
        world: &mut BulletWorld,
        torque: Vec3,
    ) -> Result<(), BulletError> {
        world.apply_balance_torque(self.chest, torque)
    }
}
impl Drop for BulletWorld {
    fn drop(&mut self) {
        unsafe { or_bullet_world_destroy(self.raw.as_ptr()) };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletError {
    Allocation,
    InvalidInput,
    Native,
}
fn valid_nonnegative(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}
fn checked_index(value: u32) -> Result<i32, BulletError> {
    i32::try_from(value).map_err(|_| BulletError::InvalidInput)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_bullet_world_steps_a_dynamic_sphere() {
        let mut world = BulletWorld::new().unwrap();
        let sphere = world
            .add_sphere(0.5, 1.0, Vec3::new(0.0, 0.0, 10.0))
            .unwrap();
        world.step(1.0, 120).unwrap();
        assert!(world.body_position(sphere).unwrap().z < 10.0);
    }
    #[test]
    fn articulated_ragdoll_has_bodies_and_constraints() {
        let mut world = BulletWorld::new().unwrap();
        let ragdoll = BulletRagdoll::spawn(&mut world, Vec3::new(0.0, 0.0, 3.0)).unwrap();
        ragdoll
            .apply_balance_torque(&mut world, Vec3::new(2.0, 0.0, 0.0))
            .unwrap();
        world.step(0.25, 30).unwrap();
        assert!(world.body_position(ragdoll.pelvis).unwrap().z < 3.0);
    }
}
