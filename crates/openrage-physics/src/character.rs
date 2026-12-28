// A capsule with a mortgage and no visible means of support.
//! OpenRage-designed capsule character vs AABB solids.
//!
//! Z-up (matches world sector grid). Not Rockstar / Euphoria / Bullet.

use openrage_math::Vec3;
use openrage_world::Aabb;
use serde::{Deserialize, Serialize};

/// Capsule approximated as two spheres (feet + head) plus a mid sample.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CharacterBody {
    /// Feet position (bottom of capsule).
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    /// Distance from feet to head sphere center.
    pub height: f32,
    pub on_ground: bool,
}

impl Default for CharacterBody {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
            radius: 0.35,
            height: 1.6,
            on_ground: false,
        }
    }
}

impl CharacterBody {
    pub fn eye_height(self) -> f32 {
        self.height + self.radius * 0.25
    }

    fn sample_centers(self) -> [Vec3; 3] {
        let feet = Vec3::new(
            self.position.x,
            self.position.y,
            self.position.z + self.radius,
        );
        let head = Vec3::new(
            self.position.x,
            self.position.y,
            self.position.z + self.height,
        );
        let mid = Vec3::new(self.position.x, self.position.y, (feet.z + head.z) * 0.5);
        [feet, mid, head]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CharacterController {
    /// Gravity along −Z (m/s²).
    pub gravity: f32,
    pub max_speed: f32,
    pub acceleration: f32,
    pub jump_speed: f32,
    /// Skin / depenetration slack.
    pub skin: f32,
    pub max_depenetrate_iters: u32,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self {
            gravity: 20.0,
            max_speed: 5.0,
            acceleration: 40.0,
            jump_speed: 7.0,
            skin: 0.01,
            max_depenetrate_iters: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CharacterStepReport {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub on_ground: bool,
    pub hits: usize,
    pub orkb_ids: Vec<String>,
}

impl CharacterController {
    /// Integrate one step. `wish_xy` is a desired planar direction (not required unit).
    /// `jump` applies upward velocity when grounded.
    pub fn step(
        &self,
        body: &mut CharacterBody,
        solids: &[Aabb],
        wish_xy: Vec3,
        jump: bool,
        dt: f32,
    ) -> CharacterStepReport {
        let dt = dt.clamp(0.0, 0.1);
        let mut hits = 0usize;

        // Planar wish (XY); Z is vertical.
        let mut wish = Vec3::new(wish_xy.x, wish_xy.y, 0.0);
        let wish_len = (wish.x * wish.x + wish.y * wish.y).sqrt();
        if wish_len > 1e-5 {
            wish.x /= wish_len;
            wish.y /= wish_len;
            let target_vx = wish.x * self.max_speed;
            let target_vy = wish.y * self.max_speed;
            let ax = (target_vx - body.velocity.x)
                .clamp(-self.acceleration * dt, self.acceleration * dt);
            let ay = (target_vy - body.velocity.y)
                .clamp(-self.acceleration * dt, self.acceleration * dt);
            body.velocity.x += ax;
            body.velocity.y += ay;
        } else {
            // Horizontal damp when no wish.
            let damp = (self.acceleration * dt).min(1.0);
            body.velocity.x *= 1.0 - damp;
            body.velocity.y *= 1.0 - damp;
        }

        if jump && body.on_ground {
            body.velocity.z = self.jump_speed;
            body.on_ground = false;
        }

        if !body.on_ground {
            body.velocity.z -= self.gravity * dt;
        } else if body.velocity.z < 0.0 {
            body.velocity.z = 0.0;
        }

        // Sweep axes separately (simple collide-and-slide).
        let delta = Vec3::new(
            body.velocity.x * dt,
            body.velocity.y * dt,
            body.velocity.z * dt,
        );
        hits += self.move_axis(body, solids, Vec3::new(delta.x, 0.0, 0.0));
        hits += self.move_axis(body, solids, Vec3::new(0.0, delta.y, 0.0));
        hits += self.move_axis(body, solids, Vec3::new(0.0, 0.0, delta.z));

        body.on_ground = self.probe_ground(body, solids);
        if body.on_ground && body.velocity.z < 0.0 {
            body.velocity.z = 0.0;
        }

        CharacterStepReport {
            position: [body.position.x, body.position.y, body.position.z],
            velocity: [body.velocity.x, body.velocity.y, body.velocity.z],
            on_ground: body.on_ground,
            hits,
            orkb_ids: vec!["beh.aabb-character-controller".into()],
        }
    }

    fn move_axis(&self, body: &mut CharacterBody, solids: &[Aabb], delta: Vec3) -> usize {
        body.position.x += delta.x;
        body.position.y += delta.y;
        body.position.z += delta.z;
        let mut hits = 0usize;
        for _ in 0..self.max_depenetrate_iters {
            let mut pushed = false;
            for aabb in solids {
                for center in body.sample_centers() {
                    if let Some(push) =
                        sphere_aabb_depenetrate(center, body.radius + self.skin, *aabb)
                    {
                        body.position.x += push.x;
                        body.position.y += push.y;
                        body.position.z += push.z;
                        // Cancel velocity into the penetration normal.
                        let vn = body.velocity.x * push.x
                            + body.velocity.y * push.y
                            + body.velocity.z * push.z;
                        if vn < 0.0 {
                            let plen2 = push.x * push.x + push.y * push.y + push.z * push.z;
                            if plen2 > 1e-12 {
                                body.velocity.x -= push.x * vn / plen2;
                                body.velocity.y -= push.y * vn / plen2;
                                body.velocity.z -= push.z * vn / plen2;
                            }
                        }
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

    fn probe_ground(&self, body: &CharacterBody, solids: &[Aabb]) -> bool {
        let feet = Vec3::new(
            body.position.x,
            body.position.y,
            body.position.z + body.radius - self.skin * 2.0,
        );
        let probe = Vec3::new(feet.x, feet.y, feet.z - 0.08);
        for aabb in solids {
            if sphere_aabb_overlaps(probe, body.radius, *aabb) {
                return true;
            }
        }
        false
    }
}

/// Shortest translation that separates a sphere from an AABB (None if separated).
pub fn sphere_aabb_depenetrate(center: Vec3, radius: f32, aabb: Aabb) -> Option<Vec3> {
    let cx = center.x.clamp(aabb.min.x, aabb.max.x);
    let cy = center.y.clamp(aabb.min.y, aabb.max.y);
    let cz = center.z.clamp(aabb.min.z, aabb.max.z);
    let mut dx = center.x - cx;
    let mut dy = center.y - cy;
    let mut dz = center.z - cz;
    let d2 = dx * dx + dy * dy + dz * dz;
    if d2 > radius * radius && d2 > 1e-12 {
        return None;
    }
    if d2 <= 1e-12 {
        // Center inside or on surface: push out along smallest AABB face.
        let left = (center.x - aabb.min.x).abs();
        let right = (aabb.max.x - center.x).abs();
        let back = (center.y - aabb.min.y).abs();
        let front = (aabb.max.y - center.y).abs();
        let down = (center.z - aabb.min.z).abs();
        let up = (aabb.max.z - center.z).abs();
        let m = left.min(right).min(back).min(front).min(down).min(up);
        let push = if m == left {
            Vec3::new(-(left + radius), 0.0, 0.0)
        } else if m == right {
            Vec3::new(right + radius, 0.0, 0.0)
        } else if m == back {
            Vec3::new(0.0, -(back + radius), 0.0)
        } else if m == front {
            Vec3::new(0.0, front + radius, 0.0)
        } else if m == down {
            Vec3::new(0.0, 0.0, -(down + radius))
        } else {
            Vec3::new(0.0, 0.0, up + radius)
        };
        return Some(push);
    }
    let d = d2.sqrt();
    let penet = radius - d;
    dx /= d;
    dy /= d;
    dz /= d;
    Some(Vec3::new(dx * penet, dy * penet, dz * penet))
}

pub fn sphere_aabb_overlaps(center: Vec3, radius: f32, aabb: Aabb) -> bool {
    let cx = center.x.clamp(aabb.min.x, aabb.max.x);
    let cy = center.y.clamp(aabb.min.y, aabb.max.y);
    let cz = center.z.clamp(aabb.min.z, aabb.max.z);
    let dx = center.x - cx;
    let dy = center.y - cy;
    let dz = center.z - cz;
    dx * dx + dy * dy + dz * dz <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_onto_floor_and_stands() {
        let floor = Aabb::new(Vec3::new(-5.0, -5.0, -0.2), Vec3::new(5.0, 5.0, 0.0));
        let ctrl = CharacterController::default();
        let mut body = CharacterBody {
            position: Vec3::new(0.0, 0.0, 2.0),
            ..CharacterBody::default()
        };
        for _ in 0..120 {
            ctrl.step(&mut body, &[floor], Vec3::ZERO, false, 1.0 / 60.0);
        }
        assert!(body.on_ground, "expected grounded, z={}", body.position.z);
        assert!(
            body.position.z < 0.2,
            "feet near floor, z={}",
            body.position.z
        );
        assert!(body.velocity.z.abs() < 0.5);
    }

    #[test]
    fn blocked_by_crate_aabb() {
        let floor = Aabb::new(Vec3::new(-5.0, -5.0, -0.2), Vec3::new(5.0, 5.0, 0.0));
        let crate_box = Aabb::new(Vec3::new(0.5, -0.5, 0.0), Vec3::new(1.5, 0.5, 1.0));
        let ctrl = CharacterController::default();
        let mut body = CharacterBody {
            position: Vec3::new(-1.0, 0.0, 0.0),
            ..CharacterBody::default()
        };
        // Settle.
        for _ in 0..60 {
            ctrl.step(
                &mut body,
                &[floor, crate_box],
                Vec3::ZERO,
                false,
                1.0 / 60.0,
            );
        }
        // Walk +X into the crate.
        for _ in 0..180 {
            ctrl.step(
                &mut body,
                &[floor, crate_box],
                Vec3::new(1.0, 0.0, 0.0),
                false,
                1.0 / 60.0,
            );
        }
        assert!(
            body.position.x < 0.5 - body.radius + 0.15,
            "should stop before crate interior, x={}",
            body.position.x
        );
        assert!(body.on_ground);
    }

    #[test]
    fn sphere_aabb_push_out() {
        let box_ = Aabb::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0));
        let push = sphere_aabb_depenetrate(Vec3::new(0.5, 0.5, 0.5), 0.2, box_).unwrap();
        assert!(push.x.abs() + push.y.abs() + push.z.abs() > 0.1);
    }
}
