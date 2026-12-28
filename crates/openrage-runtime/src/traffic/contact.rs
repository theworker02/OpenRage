//! Street-plane contacts shared by patrol cars, civilian traffic and the player.
use super::{RoadError, TrafficSystem};
use openrage_core::Vec3;
use openrage_physics::VehicleBody;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub x: f32,
    pub y: f32,
    pub height: f32,
}
impl Building {
    pub const WIDTH: f32 = 7.96;
    pub const DEPTH: f32 = 8.;
    pub(super) fn footprint(self) -> Footprint {
        Footprint {
            center: Vec3::new(self.x, self.y, 0.),
            axis: [1., 0.],
            half: [Self::WIDTH / 2., Self::DEPTH / 2.],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    Building(usize),
    Vehicle(u16),
}

#[derive(Clone, Copy)]
pub(super) struct Footprint {
    center: Vec3,
    axis: [f32; 2],
    half: [f32; 2],
}
impl Footprint {
    pub fn car(b: VehicleBody) -> Self {
        let f = b.forward_xy();
        Self {
            center: b.position,
            axis: [f.x, f.y],
            half: [2.2, 1.],
        }
    }
    fn local(self, p: Vec3) -> [f32; 2] {
        let x = p.x - self.center.x;
        let y = p.y - self.center.y;
        [
            x * self.axis[0] + y * self.axis[1],
            y * self.axis[0] - x * self.axis[1],
        ]
    }
    fn overlaps(self, b: Self) -> bool {
        let dx = self.center.x - b.center.x;
        let dy = self.center.y - b.center.y;
        if dx.abs() > 12. || dy.abs() > 12. {
            return false;
        }
        // Test both pairs of axes. A diagonal hatchback is still legally a hatchback.
        let [x, y] = self.axis;
        let [u, v] = b.axis;
        let c = (x * u + y * v).abs();
        let s = (x * v - y * u).abs();
        let separates = |a: Self, b: Self| {
            let [p, q] = a.local(b.center);
            p.abs() >= a.half[0] + c * b.half[0] + s * b.half[1]
                || q.abs() >= a.half[1] + s * b.half[0] + c * b.half[1]
        };
        !separates(self, b) && !separates(b, self)
    }
    /// Clip a walking segment against a padded rectangle in its own axes.
    pub fn blocks(self, a: Vec3, b: Vec3) -> bool {
        let start = self.local(a);
        let end = self.local(b);
        let (mut enter, mut exit) = (0_f32, 1_f32);
        for i in 0..2 {
            let radius = self.half[i] + 0.35;
            let delta = end[i] - start[i];
            if delta.abs() < 1e-6 {
                if start[i].abs() > radius {
                    return false;
                }
            } else {
                let lo = (-radius - start[i]) / delta;
                let hi = (radius - start[i]) / delta;
                enter = enter.max(lo.min(hi));
                exit = exit.min(lo.max(hi));
                if enter > exit {
                    return false;
                }
            }
        }
        true
    }
}

pub(super) fn hit(
    body: VehicleBody,
    id: u16,
    buildings: &[Building],
    cars: &[(u16, Footprint)],
) -> Option<Contact> {
    let a = Footprint::car(body);
    if let Some(i) = buildings.iter().position(|b| a.overlaps(b.footprint())) {
        return Some(Contact::Building(i));
    }
    cars.iter()
        .find(|(other, b)| *other != id && a.overlaps(*b))
        .map(|(other, _)| Contact::Vehicle(*other))
}

impl TrafficSystem {
    pub fn buildings(&self) -> &[Building] {
        &self.buildings
    }
    pub(super) fn install_buildings(&mut self, buildings: Vec<Building>) -> Result<(), RoadError> {
        if buildings.len() > 128 {
            return Err(RoadError::Building);
        }
        for (i, b) in buildings.iter().enumerate() {
            if !(b.x.abs() <= 100000. && b.y.abs() <= 100000. && (4.0..=80.).contains(&b.height))
                || buildings[..i]
                    .iter()
                    .any(|other| other.footprint().overlaps(b.footprint()))
            {
                return Err(RoadError::Building);
            }
        }
        self.buildings = buildings;
        Ok(())
    }
    pub(super) fn footprints(&self) -> Vec<(u16, Footprint)> {
        self.drivers
            .values()
            .map(|d| (d.id, Footprint::car(d.body)))
            .collect()
    }
    pub(super) fn resolve_player(&mut self, id: u16, goal: VehicleBody) -> VehicleBody {
        let start = self.drivers[&id].body;
        let cars = self.footprints();
        let delta = goal.yaw - start.yaw;
        let angle = delta.sin().atan2(delta.cos());
        let travel = super::separation(goal.position, start.position) + 2.42 * angle.abs();
        let mut last = start;
        // Bound externally supplied motion too. A stalled frame isn't a tunnel permit.
        if !travel.is_finite() || travel > 64. {
            last.speed = 0.;
            return last;
        }
        let count = (travel / 0.12).ceil().max(1.) as usize;
        for n in 1..=count {
            let t = n as f32 / count as f32;
            let mut pose = goal;
            if n < count {
                pose.position.x = start.position.x + (goal.position.x - start.position.x) * t;
                pose.position.y = start.position.y + (goal.position.y - start.position.y) * t;
                pose.yaw = start.yaw + angle * t;
            }
            if let Some(contact) = hit(pose, id, &self.buildings, &cars) {
                self.drivers.get_mut(&id).unwrap().contact = Some(contact);
                last.speed = 0.;
                return last;
            }
            last = pose;
        }
        last
    }
}
