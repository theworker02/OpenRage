//! Directed, authored roads for small local simulations. ORKB sys.road-traffic.
// The map is one-way because the ambulance already tried the alternative.
use openrage_core::Vec3;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, thiserror::Error)]
pub enum RoadError {
    #[error("traffic scene exceeds 1 MiB")]
    SceneBytes,
    #[error("invalid traffic JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "road scene exceeds 256 nodes, 2048 links, 128 signals or 64 vehicles, or has no nodes"
    )]
    Size,
    #[error("invalid or duplicate road node {0}")]
    Node(u16),
    #[error("unknown road node {0}")]
    Unknown(u16),
    #[error("invalid or duplicate directed road {0} -> {1}")]
    Link(u16, u16),
    #[error("cruise speed must be 0.5 through 14 m/s")]
    Speed,
    #[error("invalid speed, duplicate vehicle ID or invalid or overlapping spawn for vehicle {0}")]
    Vehicle(u16),
    #[error("lane unavailable for vehicle {0}")]
    Lane(u16),
    #[error("pursuit requires distinct, present units and target with a 4-50 m gap")]
    Pursuit,
    #[error("invalid pedestrian roster, speed or disconnected walking path")]
    Crowd,
    #[error("invalid, excessive or overlapping shop footprints")]
    Building,
    #[error("invalid signal or crosswalk at road {0} -> {1}")]
    Crossing(u16, u16),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scene {
    pub nodes: Vec<Node>,
    pub roads: Vec<Road>,
    #[serde(default)]
    pub pursuit: Option<crate::Pursuit>,
    #[serde(default)]
    pub wanted_patrol: Option<crate::Pursuit>,
    #[serde(default)]
    pub signals: Vec<crate::traffic::street::SignalSpec>,
    #[serde(default)]
    pub paths: Option<crate::traffic::crowd::Paths>,
    #[serde(default)]
    pub buildings: Vec<crate::Building>,
    pub vehicles: Vec<Spawn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Node {
    id: u16,
    x: f32,
    y: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Road {
    pub from: u16,
    pub to: u16,
    pub speed: f32,
    #[serde(default = "one_lane")]
    pub lanes: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spawn {
    pub id: u16,
    pub from: u16,
    pub to: u16,
    pub cruise: f32,
    #[serde(default)]
    pub offset: f32,
}

#[derive(Debug, Default)]
pub struct RoadNetwork {
    nodes: BTreeMap<u16, Vec3>,
    outgoing: BTreeMap<u16, Vec<Road>>,
    closed: BTreeSet<u16>,
    pub(crate) blocked: BTreeSet<(u16, u16)>,
}

fn one_lane() -> u8 {
    1
}
impl RoadNetwork {
    pub fn roads(&self) -> impl Iterator<Item = &Road> {
        self.outgoing.values().flatten()
    }
    pub(crate) fn build(nodes: Vec<Node>, roads: Vec<Road>) -> Result<Self, RoadError> {
        if nodes.is_empty() || nodes.len() > 256 || roads.len() > 2048 {
            return Err(RoadError::Size);
        }
        let mut graph = Self::default();
        for node in nodes {
            let point = Vec3::new(node.x, node.y, 0.45);
            if !(node.x.abs() <= 100_000.0 && node.y.abs() <= 100_000.0)
                || graph.nodes.insert(node.id, point).is_some()
            {
                return Err(RoadError::Node(node.id));
            }
        }
        for link in roads {
            let a = graph.position(link.from)?;
            let b = graph.position(link.to)?;
            let links = graph.outgoing.entry(link.from).or_default();
            if !(1..=2).contains(&link.lanes)
                || !(0.5..=14.).contains(&link.speed)
                || (a.x - b.x).hypot(a.y - b.y) < 3.0
                || links.iter().any(|r| r.to == link.to)
            {
                return Err(RoadError::Link(link.from, link.to));
            }
            links.push(link);
        }
        Ok(graph)
    }

    pub fn position(&self, id: u16) -> Result<Vec3, RoadError> {
        self.nodes.get(&id).copied().ok_or(RoadError::Unknown(id))
    }

    pub fn set_enabled(&mut self, id: u16, enabled: bool) -> Result<(), RoadError> {
        self.position(id)?;
        if enabled {
            self.closed.remove(&id);
        } else {
            self.closed.insert(id);
        }
        Ok(())
    }

    /// Return the minimum free-flow travel time path, excluding closed junctions.
    /// None means disconnected. An empty path means the driver is already there.
    pub fn route(&self, from: u16, to: u16, cruise: f32) -> Result<Option<Vec<Road>>, RoadError> {
        self.position(from)?;
        self.position(to)?;
        if !(0.5..=14.).contains(&cruise) {
            return Err(RoadError::Speed);
        }
        if self.closed.contains(&from) || self.closed.contains(&to) {
            return Ok(None);
        }
        let mut time = BTreeMap::from([(from, 0.0_f64)]);
        let mut via = BTreeMap::<u16, Road>::new();
        let mut done = BTreeSet::new();
        // At equal cost the smaller node ID wins. The city lost the coin toss budget.
        while let Some((&id, &elapsed)) = time
            .iter()
            .filter(|(n, _)| !done.contains(*n))
            .min_by(|a, b| a.1.total_cmp(b.1))
        {
            if id == to {
                let mut path = Vec::new();
                let mut at = to;
                while at != from {
                    let edge = via[&at];
                    path.push(edge);
                    at = edge.from;
                }
                path.reverse();
                return Ok(Some(path));
            }
            done.insert(id);
            let p = self.nodes[&id];
            for &edge in self.outgoing.get(&id).into_iter().flatten() {
                if self.blocked.contains(&(id, edge.to))
                    || done.contains(&edge.to)
                    || self.closed.contains(&edge.to)
                {
                    continue;
                }
                let q = self.nodes[&edge.to];
                let cost = elapsed
                    + f64::from((p.x - q.x).hypot(p.y - q.y)) / f64::from(edge.speed.min(cruise));
                if cost < time.get(&edge.to).copied().unwrap_or(f64::INFINITY) {
                    time.insert(edge.to, cost);
                    via.insert(edge.to, edge);
                }
            }
        }
        Ok(None)
    }
}
