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
    Waiting,
}
#[derive(Debug)]
pub struct Pedestrian {
    pub id: u16,
    pub position: Vec3,
    pub heading: f32,
    pub behavior: Behavior,
    pub stride: f32,
    home: u16,
    destination: u16,
    anchor: u16,
    next: u16,
    goal: Vec3,
    speed: f32,
    pause: u16,
}
impl Pedestrian {
    pub fn waypoint(&self) -> Vec3 {
        self.goal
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
        let mut graph = RoadNetwork::build(paths.nodes, roads)?;
        graph.blocked = blocked_links(&graph, &self.buildings, &[]);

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
            let next = links[0].to;
            self.people.push(Pedestrian {
                id: p.id,
                position,
                heading: 0.,
                behavior: Behavior::Walking,
                stride: 0.,
                home: p.from,
                destination: p.to,
                anchor: p.from,
                next,
                goal: graph.position(next)?,
                speed: p.speed,
                pause: 0,
            });
        }
        self.paths = graph;
        self.people.sort_by_key(|p| p.id);
        Ok(())
    }
    pub(super) fn walk(&mut self, player: Option<VehicleBody>) {
        if self.people.is_empty() {
            return;
        }
        let parked: Vec<_> = self
            .drivers
            .values()
            .map(|d| d.body)
            .chain(player)
            .filter(|b| b.speed.abs() < 0.3)
            .map(super::contact::Footprint::car)
            .collect();
        // Four checks per second. A delivery van is a temporary wall with hazard lights.
        let refresh = self.ticks % 15 == 1;
        if refresh {
            self.paths.blocked = blocked_links(&self.paths, &self.buildings, &parked);
        }
        let positions: Vec<_> = self.people.iter().map(|p| p.position).collect();
        for (i, p) in self.people.iter_mut().enumerate() {
            let here = p.position;
            if p.pause > 0 {
                p.pause -= 1;
            }
            let arrived = separation(here, p.goal) < 0.18;
            if p.anchor != p.next && arrived {
                p.anchor = p.next;
                if p.anchor == p.destination {
                    std::mem::swap(&mut p.home, &mut p.destination);
                    p.pause = 90 + p.id % 90;
                }
            }
            if p.anchor != p.next
                && self.paths.blocked.contains(&(p.anchor, p.next))
                && parked.iter().any(|b| b.blocks(here, p.goal))
            {
                // Backtrack to the last junction instead of cutting across private property.
                p.next = p.anchor;
                p.goal = self.paths.position(p.anchor).unwrap();
            }
            if p.anchor == p.next && separation(here, p.goal) < 0.18 && p.pause == 0 {
                if p.behavior != Behavior::Waiting || refresh {
                    if let Some(route) = self.paths.route(p.anchor, p.destination, p.speed).unwrap()
                    {
                        p.next = route[0].to;
                        p.goal = self.paths.position(p.next).unwrap();
                    }
                }
                if p.anchor == p.next {
                    p.behavior = Behavior::Waiting;
                    continue;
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
            if self
                .buildings
                .iter()
                .any(|b| b.footprint().blocks(here, proposed))
                || parked
                    .iter()
                    .any(|b| b.blocks(proposed, proposed) && !b.blocks(here, here))
            {
                p.behavior = Behavior::Avoiding;
                continue;
            }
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

fn blocked_links(
    graph: &RoadNetwork,
    buildings: &[super::Building],
    parked: &[super::contact::Footprint],
) -> std::collections::BTreeSet<(u16, u16)> {
    graph
        .roads()
        .filter_map(|r| {
            let a = graph.position(r.from).unwrap();
            let b = graph.position(r.to).unwrap();
            (buildings.iter().any(|wall| wall.footprint().blocks(a, b))
                || parked.iter().any(|v| v.blocks(a, b)))
            .then_some((r.from, r.to))
        })
        .collect()
}
