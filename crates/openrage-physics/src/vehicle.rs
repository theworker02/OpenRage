// Four wheels, three witnesses, two very different accounts of the turn.
//! OpenRage-designed arcade AABB vehicle.
//!
//! Z-up. Drive direction uses yaw; collision uses an axis-aligned box
//! (no tire model / Rockstar solver — see `unk.vehicle-physics-solver`).

use crate::character::{sphere_aabb_depenetrate, sphere_aabb_overlaps};
use openrage_math::Vec3;
use openrage_world::Aabb;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VehicleBody {
    /// Center of the vehicle AABB (ground clearance included in half_extents.z).
    pub position: Vec3,
    /// Radians around +Z; 0 faces -Y, positive yaw rotates toward +X.
    pub yaw: f32,
    /// Forward speed along yaw (m/s); lateral velocity not modelled.
    pub speed: f32,
    pub half_extents: Vec3,
    pub on_ground: bool,
}

impl Default for VehicleBody {
    fn default() -> Self {
        Self {
            position: Vec3::new(-2.5, -1.5, 0.45),
            yaw: 0.0,
            speed: 0.0,
            half_extents: Vec3::new(1.1, 0.55, 0.45),
            on_ground: false,
        }
    }
}

impl VehicleBody {
    pub fn world_aabb(self) -> Aabb {
        Aabb::new(
            Vec3::new(
                self.position.x - self.half_extents.x,
                self.position.y - self.half_extents.y,
                self.position.z - self.half_extents.z,
            ),
            Vec3::new(
                self.position.x + self.half_extents.x,
                self.position.y + self.half_extents.y,
                self.position.z + self.half_extents.z,
            ),
        )
    }

    pub fn forward_xy(self) -> Vec3 {
        Vec3::new(self.yaw.sin(), -self.yaw.cos(), 0.0)
    }

    pub fn seat_position(self) -> Vec3 {
        Vec3::new(
            self.position.x,
            self.position.y,
            self.position.z - self.half_extents.z,
        )
    }

    pub fn exit_position(self) -> Vec3 {
        let right = Vec3::new(self.yaw.cos(), self.yaw.sin(), 0.0);
        Vec3::new(
            self.position.x + right.x * (self.half_extents.x + 0.6),
            self.position.y + right.y * (self.half_extents.x + 0.6),
            self.position.z - self.half_extents.z,
        )
    }

    /// Distance from a feet position to the vehicle seat (planar + vertical).
    pub fn distance_to_feet(self, feet: Vec3) -> f32 {
        let dx = feet.x - self.position.x;
        let dy = feet.y - self.position.y;
        let dz = feet.z - (self.position.z - self.half_extents.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VehicleController {
    pub max_speed: f32,
    pub accel: f32,
    pub brake: f32,
    pub coast_drag: f32,
    pub steer_rate: f32,
    pub gravity: f32,
    pub skin: f32,
    pub enter_radius: f32,
}

impl Default for VehicleController {
    fn default() -> Self {
        Self {
            max_speed: 14.0,
            accel: 18.0,
            brake: 28.0,
            coast_drag: 6.0,
            steer_rate: 2.2,
            gravity: 20.0,
            skin: 0.02,
            enter_radius: 2.2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VehicleStepReport {
    pub position: [f32; 3],
    pub yaw: f32,
    pub speed: f32,
    pub on_ground: bool,
    pub hits: usize,
    pub orkb_ids: Vec<String>,
}

impl VehicleController {
    /// `throttle` in [-1, 1] (negative = reverse/brake), `steer` in [-1, 1].
    pub fn step(
        &self,
        body: &mut VehicleBody,
        solids: &[Aabb],
        throttle: f32,
        steer: f32,
        dt: f32,
    ) -> VehicleStepReport {
        let hits = self.step_motion(body, solids, throttle, steer, dt);
        VehicleStepReport {
            position: [body.position.x, body.position.y, body.position.z],
            yaw: body.yaw,
            speed: body.speed,
            on_ground: body.on_ground,
            hits,
            orkb_ids: vec!["beh.aabb-vehicle-controller".into()],
        }
    }

    /// Same integration without allocating diagnostic strings for every traffic vehicle.
    pub fn step_motion(
        &self,
        body: &mut VehicleBody,
        solids: &[Aabb],
        throttle: f32,
        steer: f32,
        dt: f32,
    ) -> usize {
        let dt = dt.clamp(0.0, 0.1);
        let throttle = throttle.clamp(-1.0, 1.0);
        let steer = steer.clamp(-1.0, 1.0);
        let mut hits = 0usize;

        // Even at rest, arcade steering retains 15% authority for tight turns.
        let steer_scale = (body.speed.abs() / self.max_speed).clamp(0.15, 1.0);
        body.yaw += steer * self.steer_rate * steer_scale * dt;

        if throttle > 0.0 {
            body.speed += throttle * self.accel * dt;
        } else if throttle < 0.0 {
            if body.speed > 0.05 {
                body.speed += throttle * self.brake * dt;
            } else {
                body.speed += throttle * self.accel * 0.6 * dt;
            }
        } else {
            let drag = self.coast_drag * dt;
            if body.speed > 0.0 {
                body.speed = (body.speed - drag).max(0.0);
            } else if body.speed < 0.0 {
                body.speed = (body.speed + drag).min(0.0);
            }
        }
        body.speed = body.speed.clamp(-self.max_speed * 0.4, self.max_speed);

        let fwd = body.forward_xy();
        let mut vz = 0.0f32;
        if !body.on_ground {
            // Simple vertical settle onto floor solids via corner probes.
            vz = -self.gravity * dt;
        }

        let dx = fwd.x * body.speed * dt;
        let dy = fwd.y * body.speed * dt;
        hits += self.move_axis(body, solids, Vec3::new(dx, 0.0, 0.0));
        hits += self.move_axis(body, solids, Vec3::new(0.0, dy, 0.0));
        hits += self.move_axis(body, solids, Vec3::new(0.0, 0.0, vz));

        body.on_ground = self.probe_ground(body, solids);
        if hits > 0 && body.speed.abs() > 0.5 {
            // Soft collision response: dump speed on hits.
            body.speed *= 0.65;
        }

        hits
    }

    fn sample_corners(body: &VehicleBody) -> [Vec3; 4] {
        let he = body.half_extents;
        let p = body.position;
        [
            Vec3::new(p.x - he.x, p.y - he.y, p.z),
            Vec3::new(p.x + he.x, p.y - he.y, p.z),
            Vec3::new(p.x - he.x, p.y + he.y, p.z),
            Vec3::new(p.x + he.x, p.y + he.y, p.z),
        ]
    }

    fn move_axis(&self, body: &mut VehicleBody, solids: &[Aabb], delta: Vec3) -> usize {
        body.position.x += delta.x;
        body.position.y += delta.y;
        body.position.z += delta.z;
        let mut hits = 0usize;
        let radius = body.half_extents.z.min(body.half_extents.x) * 0.35 + self.skin;
        for _ in 0..3 {
            let mut pushed = false;
            for aabb in solids {
                for corner in Self::sample_corners(body) {
                    if let Some(push) = sphere_aabb_depenetrate(corner, radius, *aabb) {
                        body.position.x += push.x;
                        body.position.y += push.y;
                        body.position.z += push.z;
                        hits += 1;
                        pushed = true;
                    }
                }
            }
            if !pushed {
                break;
            }
        }
        hits
    }

    fn probe_ground(&self, body: &VehicleBody, solids: &[Aabb]) -> bool {
        let bottom = body.position.z - body.half_extents.z + self.skin;
        let probe = Vec3::new(body.position.x, body.position.y, bottom - 0.05);
        let r = body.half_extents.x.min(body.half_extents.y) * 0.4;
        solids.iter().any(|a| sphere_aabb_overlaps(probe, r, *a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerates_and_hits_crate() {
        let floor = Aabb::new(Vec3::new(-8.0, -8.0, -0.2), Vec3::new(8.0, 8.0, 0.0));
        let crate_box = Aabb::new(Vec3::new(0.5, 1.5, 0.0), Vec3::new(1.5, 2.5, 1.0));
        let ctrl = VehicleController::default();
        let mut body = VehicleBody {
            position: Vec3::new(-2.0, 2.0, 0.45),
            yaw: std::f32::consts::FRAC_PI_2, // face +X
            ..VehicleBody::default()
        };
        for _ in 0..60 {
            ctrl.step(&mut body, &[floor, crate_box], 0.0, 0.0, 1.0 / 60.0);
        }
        assert!(body.on_ground);
        for _ in 0..200 {
            ctrl.step(&mut body, &[floor, crate_box], 1.0, 0.0, 1.0 / 60.0);
        }
        assert!(
            body.position.x < 0.6,
            "vehicle should stop before crate, x={}",
            body.position.x
        );
    }

    #[test]
    fn enter_radius_detects_nearby_feet() {
        let v = VehicleBody::default();
        let near = Vec3::new(
            v.position.x + 0.5,
            v.position.y,
            v.position.z - v.half_extents.z,
        );
        let far = Vec3::new(v.position.x + 10.0, v.position.y, 0.0);
        let ctrl = VehicleController::default();
        assert!(v.distance_to_feet(near) < ctrl.enter_radius);
        assert!(v.distance_to_feet(far) > ctrl.enter_radius);
    }
}
