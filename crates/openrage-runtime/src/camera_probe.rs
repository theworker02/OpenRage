// The camera has a restraining order against solid walls.
//! Static camera queries over a snapshot of the physics host's solid bounds.
use crate::cinematic::CinematicCollisionProbe;
use openrage_core::Vec3;
use openrage_physics::PhysicsSystem;
use openrage_world::Aabb;

#[derive(Debug, Default)]
pub struct StaticCameraProbe {
    solids: Vec<Aabb>,
}

impl StaticCameraProbe {
    /// Rebuild after replacing the physics fixture. Proxy volumes are excluded.
    pub fn from_physics(physics: &PhysicsSystem) -> Result<Self, &'static str> {
        let solids = physics.solid_aabbs();
        for b in &solids {
            if !valid(b.min)
                || !valid(b.max)
                || b.min.x > b.max.x
                || b.min.y > b.max.y
                || b.min.z > b.max.z
            {
                return Err("camera bounds must have finite, ordered extents");
            }
        }
        Ok(Self { solids })
    }

    pub(crate) fn solids(&self) -> &[Aabb] {
        &self.solids
    }

    fn first_hit(&self, from: Vec3, to: Vec3, radius: f32) -> Option<f64> {
        if !valid(from) || !valid(to) || !radius.is_finite() || radius < 0.0 {
            return Some(0.0);
        }
        self.solids
            .iter()
            .filter_map(|b| entry(*b, from, to, radius.into()))
            .reduce(f64::min)
    }
}

fn valid(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

// Intersect the finite segment with three closed slabs. Expanding each axis
// conservatively reserves camera clearance even at edges and corners.
fn entry(b: Aabb, from: Vec3, to: Vec3, radius: f64) -> Option<f64> {
    let (mut near, mut far) = (0.0_f64, 1.0_f64);
    for (a, z, lo, hi) in [
        (from.x, to.x, b.min.x, b.max.x),
        (from.y, to.y, b.min.y, b.max.y),
        (from.z, to.z, b.min.z, b.max.z),
    ] {
        let a = f64::from(a);
        let d = f64::from(z) - a;
        let low = f64::from(lo) - radius - a;
        let high = f64::from(hi) + radius - a;
        if d == 0.0 {
            if low > 0.0 || high < 0.0 {
                return None;
            }
            continue;
        }
        let (t, u) = (low / d, high / d);
        near = near.max(t.min(u));
        far = far.min(t.max(u));
        if near > far {
            return None;
        }
    }
    Some(near)
}

impl StaticCameraProbe {
    // A wall has no interest in whether the paperwork says "camera" or "patrol car".
    pub(crate) fn sweep_segment(&self, from: Vec3, to: Vec3, radius: f32) -> Vec3 {
        let Some(hit) = self.first_hit(from, to, radius) else {
            return to;
        };
        if hit == 0.0 {
            return from;
        }
        let t = (hit - 0.00001).max(0.0);
        let lerp = |a: f32, b: f32| (f64::from(a) * (1.0 - t) + f64::from(b) * t) as f32;
        Vec3::new(lerp(from.x, to.x), lerp(from.y, to.y), lerp(from.z, to.z))
    }
}

impl CinematicCollisionProbe for StaticCameraProbe {
    fn sweep_camera(&self, from: Vec3, to: Vec3, radius: f32) -> Vec3 {
        self.sweep_segment(from, to, radius)
    }

    fn has_line_of_sight(&self, from: Vec3, to: Vec3) -> bool {
        self.first_hit(from, to, 0.0).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_world::YbnDocument;

    #[test]
    fn fixture_skips_proxy_and_reserves_clearance() {
        let mut physics = PhysicsSystem::default();
        let mut doc = YbnDocument::from_json_str(include_str!(
            "../../../tests/fixtures/world/openrage_block_bounds.json"
        ))
        .unwrap();
        physics.load_ybn_fixture(doc.clone());
        let probe = StaticCameraProbe::from_physics(&physics).unwrap();
        let start = Vec3::new(0., 2., 0.5);
        let end = Vec3::new(4., 2., 0.5);
        let eye = probe.sweep_camera(start, end, 0.35);
        assert!((eye.x - 0.15).abs() < 0.001);
        assert!(probe.has_line_of_sight(start, eye));
        assert!(!probe.has_line_of_sight(end, start));
        assert!((probe.sweep_camera(end, start, 0.0).x - 1.5).abs() < 0.001);
        assert_eq!(probe.sweep_camera(start, end, f32::NAN), start);
        doc.bounds[0].aabb.min.x = 99.;
        physics.load_ybn_fixture(doc);
        assert!(StaticCameraProbe::from_physics(&physics).is_err());
    }

    #[test]
    fn nearest_hit_is_order_independent_and_segment_is_bounded() {
        let p = |x| Vec3::new(x, 0., 0.);
        let wall = |x| Aabb::new(p(x), Vec3::new(x + 1., 1., 1.));
        let probe = StaticCameraProbe {
            solids: vec![wall(5.), wall(2.)],
        };
        assert_eq!(probe.first_hit(p(0.), p(8.), 0.), Some(0.25));
        assert!(probe.has_line_of_sight(p(0.), p(1.)));
        assert!(!probe.has_line_of_sight(p(0.), p(2.)));
        assert!(!probe.has_line_of_sight(p(2.), p(2.)));
        assert!(!probe.has_line_of_sight(p(f32::NAN), p(1.)));
    }
}
