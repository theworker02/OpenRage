//! Local incident response. Public control surface and design limits in sys.incidents.
// Dispatch has excellent directions, provided nobody builds a wall.

use crate::{Engine, PoliceService, RouteState, StaticCameraProbe, incident_route};
use openrage_core::{Mat34, Vec3};
use openrage_world::{EntityId, EntityStore};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IncidentId(u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IncidentTarget {
    Point(Vec3),
    Entity(EntityId),
}

impl IncidentTarget {
    fn resolve(self, store: &EntityStore) -> Option<Vec3> {
        let p = match self {
            Self::Point(p) => p,
            Self::Entity(id) => store.entity(id)?.transform.translation(),
        };
        finite(p).then_some(p)
    }
}

fn finite(p: Vec3) -> bool {
    [p.x, p.y, p.z].into_iter().all(f32::is_finite)
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IncidentError {
    #[error("incident target is missing or has non-finite coordinates")]
    Target,
    #[error("radius must be finite and nonnegative")]
    Radius,
    #[error("request 1..=32 responders in total (zero allowed when revising demand)")]
    Units,
    #[error("unknown incident")]
    Missing,
    #[error("no open slot for this service")]
    Full,
    #[error("dispatch service disabled")]
    Disabled,
    #[error("expected finite spawn coordinates and a finite positive speed")]
    Spawn,
    #[error("unknown responder archetype: {0}")]
    Archetype(String),
    #[error("incident ID space exhausted")]
    Exhausted,
}

#[derive(Debug)]
struct Unit {
    id: EntityId,
    speed: f32,
    route: Option<RouteState>,
    plan: Option<incident_route::Plan>,
}

#[derive(Default, Debug)]
struct Team {
    requested: u8,
    units: Vec<Unit>,
}

#[derive(Debug)]
pub struct Incident {
    target: IncidentTarget,
    radius: f32,
    detours: bool,
    teams: BTreeMap<PoliceService, Team>,
}

impl Incident {
    pub fn target(&self) -> IncidentTarget {
        self.target
    }
    pub fn radius(&self) -> f32 {
        self.radius
    }

    pub fn vacancies(&self, service: PoliceService) -> usize {
        self.teams
            .get(&service)
            .map_or(0, |team| usize::from(team.requested) - team.units.len())
    }

    /// None before a routed tick, when suspended, or when detours are off.
    pub fn route_state(&self, unit: EntityId) -> Option<RouteState> {
        self.teams
            .values()
            .flat_map(|team| &team.units)
            .find(|u| u.id == unit)?
            .route
    }

    pub fn responders(&self) -> impl Iterator<Item = (PoliceService, EntityId)> + '_ {
        self.teams
            .iter()
            .flat_map(|(&service, team)| team.units.iter().map(move |unit| (service, unit.id)))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Incidents {
    next: u64,
    active: BTreeMap<IncidentId, Incident>,
}

impl Engine {
    pub fn incident(&self, id: IncidentId) -> Option<&Incident> {
        self.incidents.active.get(&id)
    }

    pub fn create_incident(
        &mut self,
        target: IncidentTarget,
        radius: f32,
        service: PoliceService,
        units: u8,
    ) -> Result<IncidentId, IncidentError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(IncidentError::Radius);
        }
        if !(1..=32).contains(&units) {
            return Err(IncidentError::Units);
        }
        target
            .resolve(&self.world.live_entities)
            .ok_or(IncidentError::Target)?;
        let id = IncidentId(self.incidents.next);
        self.incidents.next = self
            .incidents
            .next
            .checked_add(1)
            .ok_or(IncidentError::Exhausted)?;
        let team = Team {
            requested: units,
            units: Vec::new(),
        };
        self.incidents.active.insert(
            id,
            Incident {
                target,
                radius,
                detours: false,
                teams: BTreeMap::from([(service, team)]),
            },
        );
        Ok(id)
    }

    /// A failed conversion leaves the one-shot request available to the host.
    pub fn accept_dispatch(
        &mut self,
        target: IncidentTarget,
        radius: f32,
        units: u8,
    ) -> Result<Option<IncidentId>, IncidentError> {
        let Some(request) = self.wanted.ready_dispatch() else {
            return Ok(None);
        };
        // Validate the address before shredding the call slip. Last time we sent a boat to NaN.
        let id = self.create_incident(target, radius, request.service, units)?;
        self.wanted.take_dispatch();
        Ok(Some(id))
    }

    /// Reduce demand newest-first. Only incident-owned entities are retired.
    pub fn set_incident_units(
        &mut self,
        id: IncidentId,
        service: PoliceService,
        units: u8,
    ) -> Result<(), IncidentError> {
        let incident = self
            .incidents
            .active
            .get_mut(&id)
            .ok_or(IncidentError::Missing)?;
        let other: usize = incident
            .teams
            .iter()
            .filter(|(s, _)| **s != service)
            .map(|(_, t)| usize::from(t.requested))
            .sum();
        if other + usize::from(units) > 32 {
            return Err(IncidentError::Units);
        }
        let team = incident.teams.entry(service).or_default();
        team.requested = units;
        // Last hired, first recalled. The senior cruiser has already put a deposit on a doughnut.
        while team.units.len() > usize::from(units) {
            let unit = team.units.pop().expect("nonempty team");
            self.world.live_entities.despawn(unit.id);
        }
        self.world.entity_count = self.world.live_entities.len();
        Ok(())
    }

    /// The host selects a registered archetype, a safe start position and world units per second.
    pub fn spawn_responder(
        &mut self,
        id: IncidentId,
        service: PoliceService,
        archetype: &str,
        start: Vec3,
        speed: f32,
    ) -> Result<EntityId, IncidentError> {
        let incident = self
            .incidents
            .active
            .get_mut(&id)
            .ok_or(IncidentError::Missing)?;
        if !self.wanted.service_enabled(service) {
            return Err(IncidentError::Disabled);
        }
        if !finite(start) || !speed.is_finite() || speed <= 0.0 {
            return Err(IncidentError::Spawn);
        }
        incident
            .target
            .resolve(&self.world.live_entities)
            .ok_or(IncidentError::Target)?;
        let team = incident
            .teams
            .get_mut(&service)
            .ok_or(IncidentError::Full)?;
        if team.units.len() >= usize::from(team.requested) {
            return Err(IncidentError::Full);
        }
        let mut transform = Mat34::identity();
        set_position(&mut transform, start);
        let entity = self
            .world
            .live_entities
            .spawn(archetype, transform)
            .map_err(|_| IncidentError::Archetype(archetype.into()))?;
        team.units.push(Unit {
            id: entity,
            speed,
            route: None,
            plan: None,
        });
        self.world.entity_count = self.world.live_entities.len();
        Ok(entity)
    }

    /// Enable bounded corner routing for this incident. Defaults to straight swept motion.
    pub fn set_incident_detours(
        &mut self,
        id: IncidentId,
        enabled: bool,
    ) -> Result<(), IncidentError> {
        let incident = self
            .incidents
            .active
            .get_mut(&id)
            .ok_or(IncidentError::Missing)?;
        incident.detours = enabled;
        for team in incident.teams.values_mut() {
            for unit in &mut team.units {
                unit.route = None;
                unit.plan = None;
            }
        }
        Ok(())
    }

    pub fn delete_incident(&mut self, id: IncidentId) -> bool {
        let Some(incident) = self.incidents.active.remove(&id) else {
            return false;
        };
        for (_, entity) in incident.responders() {
            self.world.live_entities.despawn(entity);
        }
        self.world.entity_count = self.world.live_entities.len();
        true
    }

    pub(crate) fn tick_incidents(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || self.incidents.active.is_empty() {
            return;
        }
        // A broken collision fixture is not a permit to drive through the courthouse.
        let solids = StaticCameraProbe::from_physics(&self.physics).ok();
        let store = &mut self.world.live_entities;
        // Snapshot first so a target moving in another team cannot see the future.
        let targets: Vec<_> = self
            .incidents
            .active
            .values()
            .map(|i| i.target.resolve(store))
            .collect();
        for (incident, target) in self.incidents.active.values_mut().zip(targets) {
            for team in incident.teams.values_mut() {
                team.units.retain_mut(|unit| {
                    unit.route = None;
                    let Some(entity) = store.entity_mut(unit.id) else {
                        return false;
                    };
                    let (Some(goal), Some(probe)) = (target, solids.as_ref()) else {
                        return true;
                    };
                    // Two drivers, one steering wheel, six witness statements. Let physics drive.
                    let start = entity.transform.translation();
                    if !(entity.health > 0.0 && finite(start))
                        || entity.attachment.is_some()
                        || entity.physics_body.is_some()
                    {
                        return true;
                    }
                    if incident.detours {
                        let (position, state) = incident_route::advance(
                            &mut unit.plan,
                            probe,
                            start,
                            goal,
                            incident.radius,
                            f64::from(unit.speed) * f64::from(dt),
                        );
                        unit.route = Some(state);
                        set_position(&mut entity.transform, position);
                    } else {
                        approach(
                            &mut entity.transform,
                            goal,
                            incident.radius,
                            unit.speed,
                            dt,
                            probe,
                        );
                    }
                    true
                });
            }
        }
    }
}

fn set_position(transform: &mut Mat34, p: Vec3) {
    for (row, coordinate) in transform.rows.iter_mut().zip([p.x, p.y, p.z]) {
        row[3] = coordinate;
    }
}

fn approach(
    transform: &mut Mat34,
    goal: Vec3,
    radius: f32,
    speed: f32,
    dt: f32,
    probe: &StaticCameraProbe,
) {
    let start = transform.translation();
    // Widen before subtracting opposite extremes of the f32 coordinate range.
    let a = [start.x, start.y, start.z].map(f64::from);
    let b = [goal.x, goal.y, goal.z].map(f64::from);
    let distance = (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
    let remaining = distance - f64::from(radius);
    if remaining <= 0.0 {
        return;
    }
    // The order was "approach the suspect". Parking inside the suspect requires a separate form.
    let fraction = remaining.min(f64::from(speed) * f64::from(dt)) / distance;
    let axis = |i: usize| (a[i] * (1.0 - fraction) + b[i] * fraction) as f32;
    let end = Vec3::new(axis(0), axis(1), axis(2));
    set_position(transform, probe.sweep_segment(start, end, 0.0));
}
