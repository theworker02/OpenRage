//! Two-lane driving and a single coordinated, non-contact pursuit.
use super::{Driver, TrafficSystem, separation};
use crate::{Road, RoadError};
use openrage_core::Vec3;
use openrage_physics::VehicleBody;
use serde::Deserialize;

pub const LANE_WIDTH: f32 = 3.8;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LaneState {
    #[default]
    Travel,
    MovingOut,
    Passing,
    Returning,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pursuit {
    pub target: u16,
    pub units: Vec<u16>,
    pub gap: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    start: Vec3,
    pub direction: [f32; 2],
    pub length: f32,
}

impl Frame {
    pub fn new(graph: &crate::RoadNetwork, road: Road) -> Self {
        let start = graph.position(road.from).expect("validated link");
        let end = graph.position(road.to).expect("validated link");
        let length = separation(start, end);
        Self {
            start,
            direction: [(end.x - start.x) / length, (end.y - start.y) / length],
            length,
        }
    }
    pub fn local(self, p: Vec3) -> (f32, f32) {
        let [x, y] = self.direction;
        let (dx, dy) = (p.x - self.start.x, p.y - self.start.y);
        (dx * x + dy * y, dy * x - dx * y)
    }
    pub fn world(self, s: f32, l: f32) -> Vec3 {
        let [x, y] = self.direction;
        Vec3::new(
            self.start.x + s * x - l * y,
            self.start.y + s * y + l * x,
            self.start.z,
        )
    }
}

impl TrafficSystem {
    pub fn pursuit(&self) -> Option<&Pursuit> {
        self.pursuit.as_ref()
    }

    /// First unit follows the target, each backup follows the previous unit.
    pub fn begin_pursuit(&mut self, team: Pursuit) -> Result<(), RoadError> {
        self.validate_team(&team)?;
        self.activate_team(team)
    }
    pub(super) fn validate_team(&self, team: &Pursuit) -> Result<(), RoadError> {
        if !self.drivers.contains_key(&team.target)
            || team.units.is_empty()
            || !(4.0..=50.0).contains(&team.gap)
            || team.units.iter().enumerate().any(|(i, id)| {
                *id == team.target || team.units[..i].contains(id) || !self.drivers.contains_key(id)
            })
        {
            return Err(RoadError::Pursuit);
        }
        Ok(())
    }
    fn activate_team(&mut self, team: Pursuit) -> Result<(), RoadError> {
        self.end_pursuit();
        let destination = self.drivers[&team.target].destination;
        let route_speed = self.drivers[&team.target].cruise;
        for id in &team.units {
            let d = self.drivers.get_mut(id).unwrap();
            if self.controlled == Some(team.target) {
                d.lane = LaneState::Travel;
                d.passing = None;
            }
            d.original_destination = Some(d.destination);
            d.destination = destination;
            d.pursuit_route_speed = Some(route_speed);
            if d.body.speed == 0.0
                && separation(d.body.position, self.graph.position(d.node)?) <= super::ARRIVAL
            {
                d.choose_road(&self.graph);
            }
        }
        self.pursuit = Some(team);
        Ok(())
    }

    pub fn end_pursuit(&mut self) {
        self.dispatched = false;
        for d in self.drivers.values_mut() {
            if let Some(original) = d.original_destination.take() {
                d.destination = original;
                d.pursuit_route_speed = None;
                if d.next.is_none()
                    || separation(d.body.position, self.graph.position(d.node).unwrap())
                        <= super::ARRIVAL
                {
                    d.choose_road(&self.graph);
                }
            }
        }
        self.pursuit = None;
    }

    pub(super) fn formation_speed(&self, d: &Driver) -> f32 {
        let Some(team) = &self.pursuit else {
            return d.cruise;
        };
        let Some(slot) = team.units.iter().position(|id| *id == d.id) else {
            return d.cruise;
        };
        // Follow the car ahead. Three cruisers sharing one parking spot is a very short parade.
        let leader = &self.drivers[&if slot == 0 {
            team.target
        } else {
            team.units[slot - 1]
        }];
        if let (Some(a), Some(b)) = (d.next, leader.next) {
            if a.to != b.to && a.to != b.from {
                return d.cruise;
            }
        }
        let distance = separation(d.body.position, leader.body.position);
        let f = d.body.forward_xy();
        let dx = leader.body.position.x - d.body.position.x;
        let dy = leader.body.position.y - d.body.position.y;
        if dx * f.x + dy * f.y <= 0.0 {
            return d.cruise;
        }
        (leader.body.speed + (distance - team.gap) * 1.2).clamp(0., d.cruise)
    }

    fn clear_lane(
        &self,
        id: u16,
        frame: Frame,
        s: f32,
        lane: f32,
        player: Option<VehicleBody>,
    ) -> bool {
        let ego = &self.drivers[&id];
        let blocked = |body: VehicleBody| {
            let (along, side) = frame.local(body.position);
            let gap = along - s;
            let f = body.forward_xy();
            let relative =
                body.speed * (f.x * frame.direction[0] + f.y * frame.direction[1]) - ego.body.speed;
            let predicted = gap + relative * 2.;
            (side - lane).abs() < 2.8 && gap.min(predicted) < 7. && gap.max(predicted) > -7.
        };
        !player.is_some_and(blocked)
            && !self.drivers.values().any(|other| {
                if other.id == id {
                    return false;
                }
                let (along, side) = frame.local(other.body.position);
                blocked(other.body)
                    || (matches!(other.lane, LaneState::MovingOut | LaneState::Returning)
                        && (along - s).abs() < 18.
                        && side.abs() < LANE_WIDTH + 2.)
            })
    }

    /// Reserve a lane change only on explicitly authored two-lane links.
    pub fn request_lane(&mut self, id: u16, passing: bool) -> Result<(), RoadError> {
        self.change_lane(id, passing, None, None)
    }

    fn change_lane(
        &mut self,
        id: u16,
        out: bool,
        pass: Option<u16>,
        player: Option<VehicleBody>,
    ) -> Result<(), RoadError> {
        let d = self.drivers.get(&id).ok_or(RoadError::Lane(id))?;
        let road = d.next.ok_or(RoadError::Lane(id))?;
        let frame = Frame::new(&self.graph, road);
        let (s, _) = frame.local(d.body.position);
        let valid = if out {
            d.lane == LaneState::Travel && frame.length - s > 45.
        } else {
            d.lane == LaneState::Passing
        };
        if road.lanes != 2
            || !valid
            || !self.clear_lane(id, frame, s, if out { LANE_WIDTH } else { 0. }, player)
        {
            return Err(RoadError::Lane(id));
        }
        let driver = self.drivers.get_mut(&id).unwrap();
        driver.lane = if out {
            LaneState::MovingOut
        } else {
            LaneState::Returning
        };
        if out {
            driver.passing = pass;
            driver.merge_requested = false;
        }
        Ok(())
    }

    pub(super) fn update_lanes(&mut self, player: Option<VehicleBody>) {
        // BTreeMap order resolves competing reservations before anyone touches the wheel.
        let ids: Vec<_> = self
            .drivers
            .values()
            .filter(|d| {
                self.controlled != Some(d.id)
                    && d.next.is_some_and(|r| r.lanes == 2)
                    && self.live_intent(d).is_none()
            })
            .map(|d| d.id)
            .collect();
        for id in ids {
            let d = &self.drivers[&id];
            let road = d.next.unwrap();
            let frame = Frame::new(&self.graph, road);
            let (s, l) = frame.local(d.body.position);
            let remaining = frame.length - s;
            match d.lane {
                LaneState::Travel if remaining > 45. && d.body.speed > 1.0 => {
                    let candidate = self
                        .drivers
                        .values()
                        .filter_map(|other| {
                            let r = other.next?;
                            if r.from != road.from
                                || r.to != road.to
                                || other.lane != LaneState::Travel
                            {
                                return None;
                            }
                            let gap = frame.local(other.body.position).0 - s;
                            if !(4.0..=22.).contains(&gap) {
                                return None;
                            }
                            Some((gap, other))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((gap, lead)) = candidate {
                        let gain = d.cruise.min(road.speed) - lead.cruise.min(road.speed);
                        let team_mate = self.pursuit.as_ref().is_some_and(|t| {
                            t.units.contains(&id)
                                && (t.target == lead.id || t.units.contains(&lead.id))
                        });
                        if !team_mate
                            && gain >= 1.5
                            && remaining > (gap + 10.) / gain * d.cruise.min(road.speed) + 28.
                        {
                            let _ = self.change_lane(id, true, Some(lead.id), player);
                        }
                    }
                }
                LaneState::MovingOut if (l - LANE_WIDTH).abs() < 0.02 => {
                    self.drivers.get_mut(&id).unwrap().lane = LaneState::Passing
                }
                LaneState::Passing => {
                    let clear = d.passing.is_some_and(|lead| {
                        self.drivers
                            .get(&lead)
                            .is_none_or(|other| s - frame.local(other.body.position).0 > 8.)
                    });
                    if clear || d.merge_requested || remaining < 35. {
                        let _ = self.change_lane(id, false, None, player);
                    }
                }
                LaneState::Returning if l.abs() < 0.02 => {
                    let driver = self.drivers.get_mut(&id).unwrap();
                    driver.lane = LaneState::Travel;
                    driver.body.yaw = frame.direction[0].atan2(-frame.direction[1]);
                    if let Some(lead) = driver.passing.take() {
                        if self
                            .drivers
                            .get(&lead)
                            .is_some_and(|other| s > frame.local(other.body.position).0)
                        {
                            self.drivers.get_mut(&id).unwrap().overtakes += 1;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
