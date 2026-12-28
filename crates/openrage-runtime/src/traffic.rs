//! Fixed-step arcade road traffic for independently authored scenes.
use crate::roads::{Road, RoadError, RoadNetwork, Scene};
use openrage_core::Vec3;
use openrage_physics::{VehicleBody, VehicleController};
use std::collections::BTreeMap;

const STEP: f32 = 1.0 / 60.0;
// Two circles enclosing the existing controller's rectangular footprints.
const SEPARATION: f32 = 2.5;
const ARRIVAL: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrivingState {
    Driving,
    Turning,
    Yielding,
    NoRoute,
    Arrived,
}

#[derive(Debug, Clone)]
pub struct Driver {
    pub id: u16,
    pub body: VehicleBody,
    pub state: DrivingState,
    pub node: u16,
    pub destination: u16,
    pub cruise: f32,
    pub yield_ticks: u64,
    next: Option<Road>,
}

impl Driver {
    pub fn next_node(&self) -> Option<u16> {
        self.next.map(|r| r.to)
    }

    fn choose_road(&mut self, graph: &RoadNetwork) {
        self.next = graph
            .route(self.node, self.destination, self.cruise)
            .expect("driver endpoints and cruise were validated")
            .and_then(|r| r.first().copied());
        self.state = if self.node == self.destination {
            DrivingState::Arrived
        } else if self.next.is_none() {
            DrivingState::NoRoute
        } else {
            DrivingState::Driving
        };
    }

    fn intent(&self, graph: &RoadNetwork) -> Intent {
        let Some(road) = self.next else {
            return Intent::default();
        };
        let goal = graph.position(road.to).expect("validated road");
        let dx = goal.x - self.body.position.x;
        let dy = goal.y - self.body.position.y;
        // VehicleBody faces -Y at zero yaw. The previous sign sent the hearse back to the wedding.
        let delta = dx.atan2(-dy) - self.body.yaw;
        let turn = delta.sin().atan2(delta.cos());
        let remaining = (dx.hypot(dy) - ARRIVAL * 0.5).max(0.0);
        let speed = self
            .cruise
            .min(road.speed)
            .min((2.0 * 12.0 * remaining).sqrt());
        // Crawl around sharp bends. The passengers have already signed enough paperwork.
        let speed = if turn.abs() > 0.32 {
            speed.min(1.2)
        } else {
            speed
        };
        let f = self.body.forward_xy();
        Intent {
            turn,
            speed,
            velocity: [f.x * speed, f.y * speed],
        }
    }
}

#[derive(Debug, Default)]
pub struct TrafficSystem {
    graph: RoadNetwork,
    drivers: BTreeMap<u16, Driver>,
    accumulator: f64,
}

impl TrafficSystem {
    pub fn from_json(json: &str) -> Result<Self, RoadError> {
        if json.len() > 1_048_576 {
            return Err(RoadError::SceneBytes);
        }
        let scene: Scene = serde_json::from_str(json)?;
        if scene.vehicles.len() > 64 {
            return Err(RoadError::Size);
        }
        let graph = RoadNetwork::build(scene.nodes, scene.roads)?;
        let mut system = Self {
            graph,
            ..Default::default()
        };
        for v in scene.vehicles {
            system.spawn(v.id, v.from, v.to, v.cruise)?;
        }
        Ok(system)
    }

    pub fn network(&self) -> &RoadNetwork {
        &self.graph
    }
    pub fn drivers(&self) -> impl Iterator<Item = &Driver> {
        self.drivers.values()
    }
    pub fn driver(&self, id: u16) -> Option<&Driver> {
        self.drivers.get(&id)
    }
    pub fn remove(&mut self, id: u16) -> Option<Driver> {
        self.drivers.remove(&id)
    }

    pub fn spawn(&mut self, id: u16, from: u16, to: u16, cruise: f32) -> Result<(), RoadError> {
        if self.drivers.len() >= 64 {
            return Err(RoadError::Size);
        }
        let position = self.graph.position(from)?;
        self.graph.position(to)?;
        if !(0.5..=14.).contains(&cruise)
            || self.drivers.contains_key(&id)
            || self
                .drivers
                .values()
                .any(|d| separation(d.body.position, position) < SEPARATION)
        {
            return Err(RoadError::Vehicle(id));
        }
        let mut driver = Driver {
            id,
            body: VehicleBody {
                position,
                on_ground: true,
                ..Default::default()
            },
            state: DrivingState::Driving,
            node: from,
            destination: to,
            cruise,
            yield_ticks: 0,
            next: None,
        };
        driver.choose_road(&self.graph);
        driver.body.yaw = driver.intent(&self.graph).turn;
        self.drivers.insert(id, driver);
        Ok(())
    }

    /// Moving drivers finish the current link. Stationary drivers at a node replan now.
    pub fn set_node_enabled(&mut self, node: u16, enabled: bool) -> Result<(), RoadError> {
        self.graph.set_enabled(node, enabled)?;
        for driver in self.drivers.values_mut() {
            if driver.body.speed == 0.0
                && separation(driver.body.position, self.graph.position(driver.node)?) <= ARRIVAL
            {
                driver.choose_road(&self.graph);
            }
        }
        Ok(())
    }

    /// Advance in 60 Hz slices with at most one second of catch-up per call.
    pub fn tick(&mut self, dt: f32) {
        self.tick_with_player(dt, None);
    }

    pub(crate) fn tick_with_player(&mut self, dt: f32, player: Option<VehicleBody>) {
        if !dt.is_finite() || dt <= 0.0 || self.drivers.is_empty() {
            return;
        }
        // Cap catch-up after a debugger pause. Nobody needs six months of rush hour at once.
        self.accumulator += f64::from(dt.min(1.0)) * 60.0;
        while self.accumulator + 1e-8 >= 1.0 {
            self.accumulator -= 1.0;
            self.step(player);
        }
    }

    fn step(&mut self, player: Option<VehicleBody>) {
        let controller = VehicleController {
            gravity: 0.0,
            coast_drag: 0.0,
            ..Default::default()
        };
        let mut snapshot: Vec<_> = self
            .drivers
            .values()
            .map(|d| (u32::from(d.id) + 1, d.body, d.intent(&self.graph)))
            .collect();
        // The player has priority. The player also has quicksave. Everyone else has a deductible.
        if let Some(body) = player {
            let f = body.forward_xy();
            snapshot.push((
                0,
                body,
                Intent {
                    turn: 0.0,
                    speed: body.speed.abs(),
                    velocity: [body.speed * f.x, body.speed * f.y],
                },
            ));
        }
        for (i, driver) in self.drivers.values_mut().enumerate() {
            let Some(road) = driver.next else { continue };
            let (_, before, plan) = snapshot[i];
            let wanted = snapshot
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, other)| safe_speed(&snapshot[i], other))
                .fold(plan.speed, f32::min);
            let yielding = wanted < plan.speed;
            let change = wanted - before.speed;
            let throttle = if change < 0.0 {
                change / (controller.brake * STEP)
            } else if change > 0.0 {
                change / (controller.accel * STEP)
            } else {
                0.0
            };
            let scale = (before.speed / controller.max_speed).clamp(0.15, 1.0);
            // Bound yaw by both the travelled arc and the arcade turn-rate ceiling.
            let yaw_rate = (before.speed / 1.3).min(controller.steer_rate);
            let steer = if yaw_rate > 0.0 && !yielding {
                plan.turn / (yaw_rate * STEP)
            } else {
                0.0
            };
            let mut next = before;
            // The manual controller applies its own speed factor. Apply the arc limit only once.
            let steering = VehicleController {
                steer_rate: yaw_rate / scale,
                ..controller
            };
            steering.step_motion(&mut next, &[], throttle, steer, STEP);
            // The manual brake becomes reverse near zero. A red light is not a three-point turn.
            if wanted == 0.0 && before.speed <= controller.brake * STEP {
                next.speed = 0.0;
                next.position = before.position;
            } else {
                next.speed = next.speed.max(0.0);
            }
            next.on_ground = true;
            // Reserve half the gap on each side, so simultaneous updates cannot overlap.
            let dx = next.position.x - before.position.x;
            let dy = next.position.y - before.position.y;
            let unsafe_step = snapshot.iter().enumerate().any(|(j, (_, other, _))| {
                if i == j {
                    return false;
                }
                let gap = separation(before.position, other.position);
                let closing = dx * (other.position.x - before.position.x)
                    + dy * (other.position.y - before.position.y);
                2.0 * closing > gap * (gap - SEPARATION).max(0.0)
            });
            if unsafe_step {
                next = before;
                next.speed = 0.0;
            }
            driver.body = next;
            driver.state = if yielding || unsafe_step {
                driver.yield_ticks += 1;
                DrivingState::Yielding
            } else if plan.turn.abs() > 0.32 {
                DrivingState::Turning
            } else {
                DrivingState::Driving
            };
            let goal = self.graph.position(road.to).expect("validated road");
            if separation(next.position, goal) <= ARRIVAL {
                driver.node = road.to;
                driver.choose_road(&self.graph);
                if driver.next.is_none() {
                    driver.body.speed = 0.0;
                }
            }
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Intent {
    turn: f32,
    speed: f32,
    velocity: [f32; 2],
}

fn separation(a: Vec3, b: Vec3) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

type Snapshot = (u32, VehicleBody, Intent);

fn safe_speed(&(id, body, plan): &Snapshot, &(other_id, other, their_plan): &Snapshot) -> f32 {
    let dx = other.position.x - body.position.x;
    let dy = other.position.y - body.position.y;
    let f = body.forward_xy();
    let ahead = dx * f.x + dy * f.y;
    if ahead <= 0.0 {
        return plan.speed;
    }
    let side = (dx * f.y - dy * f.x).abs();

    let other_f = other.forward_xy();
    let aligned = f.x * other_f.x + f.y * other_f.y;
    // A parked car has perfect right of way. Its lawyer is a concrete bollard.
    if side < SEPARATION + 0.3 && (aligned > 0.85 || their_plan.speed == 0.0) {
        let lead = if aligned > 0.85 {
            other.speed * aligned
        } else {
            0.0
        };
        let space = (ahead - SEPARATION - 0.6).max(0.0);
        // Match a slower car before catching its bumper. Paint transfers are not a handshake.
        let following = lead + (space - 0.55 * body.speed) * 1.5;
        let braking = (lead * lead + 2.0 * 16.0 * space).sqrt();
        return if their_plan.speed == 0.0 {
            if space < 0.05 {
                0.0
            } else {
                braking.min(plan.speed)
            }
        } else {
            following.max(0.0).min(braking).min(plan.speed)
        };
    }
    let vx = their_plan.velocity[0] - plan.velocity[0];
    let vy = their_plan.velocity[1] - plan.velocity[1];
    let vv = vx * vx + vy * vy;
    if vv < 1e-6 {
        return plan.speed;
    }
    let t = (-(dx * vx + dy * vy) / vv).clamp(0.0, 1.8);
    let miss = (dx + t * vx).hypot(dy + t * vy);
    // Cross traffic uses stable IDs for priority. Head-on traffic makes both drivers brake.
    if miss < SEPARATION + 0.6 && (aligned < -0.85 || id > other_id) {
        0.0
    } else {
        plan.speed
    }
}
