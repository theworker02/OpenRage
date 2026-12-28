//! Signal phases, curb-to-curb walkers and opt-in patrol dispatch.
use super::{Frame, LANE_WIDTH, STEP, TrafficSystem};
use crate::{PoliceService, RoadError, WantedSystem};
use openrage_core::Vec3;
use openrage_physics::VehicleBody;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignalSpec {
    pub from: u16,
    pub to: u16,
    #[serde(default)]
    pub walker_speed: Option<f32>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Light {
    Red,
    Amber,
    Green,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum WalkState {
    Waiting,
    Crossing,
    Resting,
}

#[derive(Debug)]
pub struct Crossing {
    pub from: u16,
    pub to: u16,
    pub light: Light,
    pub walk: Option<WalkState>,
    pub pedestrian: Option<Vec3>,
    pub curbs: [Vec3; 2],
    pub stop: Vec3,
    direction: [f32; 2],
    horizontal: bool,
    speed: f32,
    destination: usize,
    rest: u16,
}

impl Crossing {
    pub fn returning(&self) -> bool {
        self.destination == 0
    }
    pub(super) fn approaching(&self, b: VehicleBody) -> bool {
        let [x, y] = self.direction;
        let f = b.forward_xy();
        let dx = b.position.x - self.curbs[0].x;
        let dy = b.position.y - self.curbs[0].y;
        let width = super::separation(self.curbs[0], self.curbs[1]);
        f.x * x + f.y * y > 0.65 && (1.0..width - 1.).contains(&(dy * x - dx * y))
    }
    pub(super) fn limit(&self, body: VehicleBody) -> f32 {
        let [x, y] = self.direction;
        let gap = (self.stop.x - body.position.x) * x + (self.stop.y - body.position.y) * y;
        // Once committed, clear the junction. Reverse gear is a terrible witness protection program.
        if self.light == Light::Green
            || gap < -0.1
            || (self.light == Light::Amber && gap < body.speed.powi(2) / 32.)
        {
            return f32::INFINITY;
        }
        if gap < 0.04 {
            return 0.;
        }
        (20. * gap).sqrt().min(gap / STEP)
    }
    fn advance(&mut self, walk: bool, occupied: bool) {
        let Some(p) = self.pedestrian.as_mut() else {
            return;
        };
        match self.walk {
            Some(WalkState::Resting) => {
                self.rest -= 1;
                if self.rest == 0 {
                    self.walk = Some(WalkState::Waiting);
                }
            }
            Some(WalkState::Waiting) if walk && !occupied => self.walk = Some(WalkState::Crossing),
            Some(WalkState::Crossing) => {
                let end = self.curbs[self.destination];
                let dx = end.x - p.x;
                let dy = end.y - p.y;
                let remaining = dx.hypot(dy);
                if remaining <= self.speed * STEP {
                    *p = end;
                    self.destination = 1 - self.destination;
                    self.rest = 480;
                    self.walk = Some(WalkState::Resting);
                } else {
                    p.x += dx / remaining * self.speed * STEP;
                    p.y += dy / remaining * self.speed * STEP;
                }
            }
            _ => {}
        }
    }
}
impl TrafficSystem {
    pub fn has_patrol(&self) -> bool {
        self.patrol.is_some()
    }
    pub fn crossings(&self) -> impl Iterator<Item = &Crossing> {
        self.crossings.values()
    }
    pub fn simulation_ticks(&self) -> u64 {
        self.ticks
    }
    pub(super) fn install_signals(&mut self, specs: Vec<SignalSpec>) -> Result<(), RoadError> {
        if specs.len() > 128 {
            return Err(RoadError::Size);
        }
        for spec in specs {
            let (from, to) = (spec.from, spec.to);
            let error = || RoadError::Crossing(from, to);
            let road = self
                .graph
                .roads()
                .find(|r| r.from == from && r.to == to)
                .copied()
                .ok_or_else(error)?;
            let frame = Frame::new(&self.graph, road);
            if self.crossings.contains_key(&(from, to))
                || frame.length < 12.
                || spec.walker_speed.is_some_and(|v| !(0.8..=2.5).contains(&v))
            {
                return Err(error());
            }
            let s = frame.length - 4.;
            let curbs = [
                frame.world(s, -3.),
                frame.world(s, 3. + LANE_WIDTH * f32::from(road.lanes - 1)),
            ];
            let [x, y] = frame.direction;
            self.crossings.insert(
                (from, to),
                Crossing {
                    from,
                    to,
                    light: Light::Red,
                    walk: spec.walker_speed.map(|_| WalkState::Waiting),
                    pedestrian: spec.walker_speed.map(|_| curbs[0]),
                    curbs,
                    stop: frame.world(frame.length - 7.5, 0.),
                    direction: [x, y],
                    horizontal: x.abs() >= y.abs(),
                    destination: 1,
                    speed: spec.walker_speed.unwrap_or_default(),
                    rest: 0,
                },
            );
        }
        Ok(())
    }
    pub(super) fn advance_crossings(&mut self, player: Option<VehicleBody>) {
        self.ticks += 1;
        let phase = self.ticks % (26 * 60);
        let mut held = std::collections::BTreeSet::new();
        for c in self.crossings.values_mut() {
            let occupied = |b: VehicleBody| {
                let [x, y] = c.direction;
                let dx = b.position.x - c.curbs[0].x;
                let dy = b.position.y - c.curbs[0].y;
                let along = dx * x + dy * y;
                let side = dy * x - dx * y;
                let width = super::separation(c.curbs[0], c.curbs[1]);
                (-1.5..=width + 1.5).contains(&side)
                    && (along.abs() < 2.7 || (along < 0. && -along < 2.7 + b.speed.powi(2) / 32.))
            };
            let blocked =
                player.is_some_and(occupied) || self.drivers.values().any(|d| occupied(d.body));
            c.advance(phase < 4 * 60, blocked);
            // The crossing timer may expire. The pedestrian should not.
            if c.walk == Some(WalkState::Crossing) {
                held.insert(c.to);
            }
        }
        for c in self.crossings.values_mut() {
            let start = if c.horizontal { 8 * 60 } else { 17 * 60 };
            c.light = if held.contains(&c.to) || phase < start || phase >= start + 8 * 60 {
                Light::Red
            } else if phase >= start + 6 * 60 {
                Light::Amber
            } else {
                Light::Green
            };
        }
    }
    pub(crate) fn sync_dispatch(&mut self, wanted: &mut WantedSystem) {
        if self.dispatched && (wanted.level() == 0 || !wanted.patrol_enabled()) {
            self.end_pursuit();
        }
        let Some(team) = self.patrol.as_ref() else {
            return;
        };
        if self.pursuit.is_some() && !self.dispatched {
            return;
        }
        if wanted
            .ready_dispatch()
            .is_some_and(|r| r.service == PoliceService::Patrol)
        {
            let team = team.clone();
            // Don't shred the warrant until a real roster accepts it.
            if self.begin_pursuit(team).is_ok() {
                wanted.take_dispatch();
                self.dispatched = true;
            }
        }
    }
}
