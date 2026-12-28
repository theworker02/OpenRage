//! Hand the authored target to a human, keeping the same traffic identity.
use super::{Driver, Intent, LaneState, RoadError, TrafficSystem, separation};
use crate::Engine;
use openrage_physics::{ControlMode, VehicleBody};

impl Engine {
    /// Take over the wanted roster's target. The host supplies driving controls.
    pub fn drive_patrol_target(&mut self) -> Result<u16, RoadError> {
        let id = self
            .traffic
            .patrol
            .as_ref()
            .ok_or(RoadError::Pursuit)?
            .target;
        let d = self
            .traffic
            .drivers
            .get_mut(&id)
            .ok_or(RoadError::Vehicle(id))?;
        d.lane = LaneState::Travel;
        d.passing = None;
        self.physics.vehicle = d.body;
        self.physics.mode = ControlMode::Driving;
        self.traffic.controlled = Some(id);
        Ok(id)
    }
}
impl TrafficSystem {
    pub fn controlled_vehicle(&self) -> Option<u16> {
        self.controlled
    }
    pub(super) fn bind_player(&mut self, player: Option<VehicleBody>) -> Option<VehicleBody> {
        let Some(id) = self.controlled else {
            return player;
        };
        if let Some(body) = player {
            let body = self.resolve_player(id, body);
            let driver = self.drivers.get_mut(&id).unwrap();
            driver.braking = body.speed < driver.body.speed || body.speed.abs() < 0.1;
            let f = driver.body.forward_xy();
            let roll = (body.position.x - driver.body.position.x) * f.x
                + (body.position.y - driver.body.position.y) * f.y;
            driver.wheel_angle = (driver.wheel_angle + roll / 0.384) % std::f32::consts::TAU;
            driver.body = body;
        } else {
            self.controlled = None;
            if self.dispatched {
                self.end_pursuit();
            }
        }
        // One motorist, one insurance claim. Don't insert a second obstacle at the same pose.
        None
    }
    pub(super) fn live_intent(&self, d: &Driver) -> Option<Intent> {
        let team = self.pursuit.as_ref()?;
        if self.controlled != Some(team.target) {
            return None;
        }
        let slot = team.units.iter().position(|id| *id == d.id)?;
        let lead = if slot == 0 {
            team.target
        } else {
            team.units[slot - 1]
        };
        let b = self.drivers[&lead].body;
        let gap = separation(d.body.position, b.position);
        let lead_time = ((gap - team.gap) / 14.).clamp(0., 0.75);
        let forward = b.forward_xy();
        let dx = b.position.x + lead_time * b.speed * forward.x - d.body.position.x;
        let dy = b.position.y + lead_time * b.speed * forward.y - d.body.position.y;
        let delta = dx.atan2(-dy) - d.body.yaw;
        let turn = delta.sin().atan2(delta.cos());
        let closing = (gap - team.gap) * 1.4;
        let speed = (closing + b.speed.abs())
            .clamp(0., 14.)
            .min(14. / (1. + turn.abs() * 2.));
        let f = d.body.forward_xy();
        Some(Intent {
            turn,
            speed,
            velocity: [speed * f.x, speed * f.y],
        })
    }
}
