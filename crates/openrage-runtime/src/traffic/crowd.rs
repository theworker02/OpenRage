//! Bidirectional pedestrian paths and local steering on the street plane.
use super::{Road, RoadError, RoadNetwork, STEP, TrafficSystem, separation};
use crate::roads::Node;
use openrage_core::Vec3;
use openrage_physics::VehicleBody;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Paths {
    nodes: Vec<Node>,
    links: Vec<[u16; 2]>,
    people: Vec<Spawn>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spawn {
    id: u16,
    from: u16,
    to: u16,
    speed: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behavior {
    Walking,
    Avoiding,
    Fleeing,
    Resting,
}
#[derive(Debug)]
pub struct Pedestrian {
    pub id: u16,
    pub position: Vec3,
    pub heading: f32,
    pub behavior: Behavior,
    pub stride: f32,
    route: Vec<Vec3>,
    next: usize,
    speed: f32,
    pause: u16,
}
impl Pedestrian {
    pub fn waypoint(&self) -> Vec3 {
        self.route[self.next]
    }
}

impl TrafficSystem {
    pub fn pedestrians(&self) -> impl Iterator<Item = &Pedestrian> {
        self.people.iter()
    }
    pub(super) fn install_paths(&mut self, paths: Paths) -> Result<(), RoadError> {
        if paths.people.len() > 96 || paths.links.len() > 1024 {
            return Err(RoadError::Crowd);
        }
        let roads = paths
            .links
            .into_iter()
            .flat_map(|[a, b]| {
                [(a, b), (b, a)].map(|(from, to)| Road {
                    from,
                    to,
                    speed: 3.,
                    lanes: 1,
                })
            })
            .collect();
        let graph = RoadNetwork::build(paths.nodes, roads)?;
        for p in paths.people {
            let position = graph.position(p.from)?;
            if p.from == p.to
                || !(0.6..=2.4).contains(&p.speed)
                || self
                    .people
                    .iter()
                    .any(|q| q.id == p.id || separation(q.position, position) < 0.7)
            {
                return Err(RoadError::Crowd);
            }
            let links = graph
                .route(p.from, p.to, p.speed)?
                .ok_or(RoadError::Crowd)?;
            let mut route = vec![position];
            for road in links {
                route.push(graph.position(road.to)?);
            }
            self.people.push(Pedestrian {
                id: p.id,
                position,
                heading: 0.,
                behavior: Behavior::Walking,
                stride: 0.,
                route,
                next: 1,
                speed: p.speed,
                pause: 0,
            });
        }
        self.people.sort_by_key(|p| p.id);
        Ok(())
    }
    pub(super) fn walk(&mut self, player: Option<VehicleBody>) {
        if self.people.is_empty() {
            return;
        }
        let positions: Vec<_> = self.people.iter().map(|p| p.position).collect();
        for (i, p) in self.people.iter_mut().enumerate() {
            let here = p.position;
            let goal = p.waypoint();
            let distance = separation(here, goal);
            if p.pause > 0 {
                p.pause -= 1;
            } else if distance < 0.18 {
                p.next += 1;
                if p.next == p.route.len() {
                    p.route.reverse();
                    p.next = 1;
                    p.pause = 90 + (p.id % 90);
                }
            }
            let target = p.waypoint();
            let angle = (target.y - here.y).atan2(target.x - here.x);
            let (fy, fx) = angle.sin_cos();
            let (mut x, mut y) = (fx, fy);
            p.behavior = Behavior::Walking;
            // Pass on the right. The synchronized apology dance was killing throughput.
            for (j, q) in positions.iter().enumerate() {
                if i == j {
                    continue;
                }
                let (dx, dy) = (q.x - here.x, q.y - here.y);
                let front = dx * fx + dy * fy;
                let side = dy * fx - dx * fy;
                if (0.0..1.6).contains(&front) && side.abs() < 0.72 {
                    let bias = if side < -0.12 { -1. } else { 1. };
                    x += fy * bias;
                    y -= fx * bias;
                    p.behavior = Behavior::Avoiding;
                }
            }
            let mut closest = 2.5;
            for b in self.drivers.values().map(|d| d.body).chain(player) {
                let f = b.forward_xy();
                let dx = here.x - b.position.x;
                let dy = here.y - b.position.y;
                let travel =
                    (dx * f.x + dy * f.y).clamp((b.speed * 0.9).min(0.), (b.speed * 0.9).max(0.));
                let (rx, ry) = (dx - f.x * travel, dy - f.y * travel);
                let miss = rx.hypot(ry);
                if miss < closest && b.speed.abs() > 0.6 {
                    closest = miss;
                    (x, y) = if miss < 0.1 { (f.y, -f.x) } else { (rx, ry) };
                    p.behavior = Behavior::Fleeing;
                }
            }
            if p.pause > 0 && p.behavior != Behavior::Fleeing {
                p.behavior = Behavior::Resting;
                continue;
            }
            let speed = if p.behavior == Behavior::Fleeing {
                3.5
            } else {
                p.speed
            };
            let step = speed * STEP;
            p.heading = y.atan2(x);
            let (sin, cos) = p.heading.sin_cos();
            let proposed = Vec3::new(here.x + step * cos, here.y + step * sin, here.z);
            if positions.iter().enumerate().any(|(j, q)| {
                i != j
                    && separation(proposed, *q) < 0.62 + step
                    && separation(proposed, *q) < separation(here, *q)
            }) {
                p.behavior = Behavior::Avoiding;
                continue;
            }
            p.position = proposed;
            p.stride = (p.stride + step * 6.) % std::f32::consts::TAU;
        }
    }
}

pub(super) fn pedestrian_limit(body: VehicleBody, people: &[Pedestrian]) -> f32 {
    let f = body.forward_xy();
    let mut limit = f32::INFINITY;
    for p in people {
        let dx = p.position.x - body.position.x;
        let dy = p.position.y - body.position.y;
        let ahead = dx * f.x + dy * f.y;
        let side = (dx * f.y - dy * f.x).abs();
        if ahead > 0. && side < 1.65 {
            limit = limit.min((18. * (ahead - 3.2).max(0.)).sqrt());
        }
    }
    limit
}
