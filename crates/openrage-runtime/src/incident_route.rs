//! Bounded visibility routing for synthetic incident scenes. See sys.incidents.
// The city denied our tunnel permit. Apparently a siren isn't a drill.
use crate::{CinematicCollisionProbe, StaticCameraProbe};
use openrage_core::Vec3;

/// Outcome of the most recent routed gameplay update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteState {
    Direct,
    Detour,
    Arrived,
    Blocked,
    TooManySolids,
    DifferentElevation,
}

const MAX_SOLIDS: usize = 16;
const CORNER_MARGIN: f32 = 0.05;

fn distance(a: Vec3, b: Vec3) -> f64 {
    (f64::from(a.x) - f64::from(b.x))
        .hypot(f64::from(a.y) - f64::from(b.y))
        .hypot(f64::from(a.z) - f64::from(b.z))
}

fn along(a: Vec3, b: Vec3, fraction: f64) -> Vec3 {
    let axis = |x: f32, y: f32| (f64::from(x) * (1.0 - fraction) + f64::from(y) * fraction) as f32;
    Vec3::new(axis(a.x, b.x), axis(a.y, b.y), axis(a.z, b.z))
}

/// Stop on the near edge of the target radius, even if the center is inside a solid.
fn endpoint(from: Vec3, goal: Vec3, radius: f64) -> Vec3 {
    let d = distance(from, goal);
    if d <= radius {
        from
    } else {
        along(from, goal, (d - radius) / d)
    }
}

// A side street can enter the arrival radius before we reach its corner.
// Dispatch pays for the first arrival. The victory lap comes out of your pension.
fn perimeter_crossing(a: Vec3, b: Vec3, goal: Vec3, radius: f64) -> Option<Vec3> {
    if radius == 0.0 {
        return None;
    }
    let length = distance(a, b);
    if length == 0.0 {
        return None;
    }
    let start = [a.x, a.y, a.z].map(f64::from);
    let end = [b.x, b.y, b.z].map(f64::from);
    let center = [goal.x, goal.y, goal.z].map(f64::from);
    let mut along_ray = 0.0;
    let mut squared = 0.0;
    for i in 0..3 {
        let offset = center[i] - start[i];
        along_ray += offset * (end[i] - start[i]) / length;
        squared += offset * offset;
    }
    let discriminant = radius * radius - (squared - along_ray * along_ray);
    if discriminant < 0.0 {
        return None;
    }
    let hit = along_ray - discriminant.sqrt();
    (0.0..=length)
        .contains(&hit)
        .then(|| along(a, b, hit / length))
}

fn path(
    probe: &StaticCameraProbe,
    start: Vec3,
    goal: Vec3,
    radius: f64,
) -> Result<Vec<Vec3>, RouteState> {
    let end = endpoint(start, goal, radius);
    if probe.has_line_of_sight(start, end) {
        return Ok(vec![end]);
    }
    if start.z != goal.z {
        return Err(RouteState::DifferentElevation);
    }
    if probe.solids().len() > MAX_SOLIDS {
        return Err(RouteState::TooManySolids);
    }
    let mut corners = Vec::new();
    for b in probe.solids() {
        if start.z < b.min.z || start.z > b.max.z {
            continue;
        }
        for x in [b.min.x - CORNER_MARGIN, b.max.x + CORNER_MARGIN] {
            for y in [b.min.y - CORNER_MARGIN, b.max.y + CORNER_MARGIN] {
                let p = Vec3::new(x, y, start.z);
                if p != start && probe.has_line_of_sight(p, p) {
                    corners.push(p);
                }
            }
        }
    }
    // Same town, same route, even if the planning office shuffled all the buildings.
    corners.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    corners.dedup();
    let mut nodes = vec![start];
    nodes.extend(corners);
    let n = nodes.len();
    let mut cost = vec![f64::INFINITY; n];
    let mut parent = vec![0; n];
    let mut visited = vec![false; n];
    cost[0] = 0.0;
    // Dijkstra on visible corner pairs. Each node also gets a straight shot at the perimeter.
    let mut best = f64::INFINITY;
    let mut finish = None;
    while let Some(i) = (0..n)
        .filter(|&i| !visited[i] && cost[i] < best)
        .min_by(|&a, &b| cost[a].total_cmp(&cost[b]))
    {
        visited[i] = true;
        let p = nodes[i];
        let end = endpoint(p, goal, radius);
        let total = cost[i] + distance(p, end);
        if total < best && probe.has_line_of_sight(p, end) {
            best = total;
            finish = Some((i, end));
        }
        for j in 1..n {
            if visited[j] {
                continue;
            }
            let candidate = cost[i] + distance(p, nodes[j]);
            if candidate < cost[j] && candidate < best && probe.has_line_of_sight(p, nodes[j]) {
                cost[j] = candidate;
                parent[j] = i;
            }
        }
    }
    let (mut i, end) = finish.ok_or(RouteState::Blocked)?;
    let mut route = vec![end];
    while i != 0 {
        route.push(nodes[i]);
        i = parent[i];
    }
    route.reverse();
    let mut from = start;
    for i in 0..route.len() - 1 {
        if let Some(hit) = perimeter_crossing(from, route[i], goal, radius) {
            route[i] = hit;
            route.truncate(i + 1);
            break;
        }
        from = route[i];
    }
    Ok(route)
}

/// Keep corners between ticks. Otherwise high frame rates buy a shorter commute.
#[derive(Debug)]
pub(crate) struct Plan {
    expected: Vec3,
    goal: Vec3,
    solids: Vec<openrage_world::Aabb>,
    remaining: std::collections::VecDeque<Vec3>,
}

pub(crate) fn advance(
    plan: &mut Option<Plan>,
    probe: &StaticCameraProbe,
    start: Vec3,
    goal: Vec3,
    radius: f32,
    mut budget: f64,
) -> (Vec3, RouteState) {
    if !plan
        .as_ref()
        .is_some_and(|p| p.goal == goal && p.expected == start && p.solids == probe.solids())
    {
        *plan = None;
        let route = match path(probe, start, goal, radius.into()) {
            Ok(route) => route,
            Err(state) => return (start, state),
        };
        if route.len() == 1 {
            let end = route[0];
            let length = distance(start, end);
            let (next, state) = if length <= budget {
                (end, RouteState::Arrived)
            } else {
                (along(start, end, budget / length), RouteState::Direct)
            };
            let actual = probe.sweep_segment(start, next, 0.0);
            return (
                actual,
                if next == actual {
                    state
                } else {
                    RouteState::Blocked
                },
            );
        }
        *plan = Some(Plan {
            expected: start,
            goal,
            solids: probe.solids().to_vec(),
            remaining: route.into(),
        });
    }
    let route = plan.as_mut().expect("validated or built a detour");
    let mut p = start;
    while let Some(&next) = route.remaining.front() {
        let length = distance(p, next);
        // One mileage allowance per frame. Corners are not expense accounts.
        let end = if budget >= length {
            next
        } else {
            along(p, next, budget / length)
        };
        let actual = probe.sweep_segment(p, end, 0.0);
        if actual != end {
            *plan = None;
            return (actual, RouteState::Blocked);
        }
        p = actual;
        if budget < length {
            route.expected = p;
            return (p, RouteState::Detour);
        }
        route.remaining.pop_front();
        budget -= length;
    }
    *plan = None;
    (p, RouteState::Arrived)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leg_crossing_both_sides_stops_at_the_near_edge() {
        let a = Vec3::new(-5., 0., 0.);
        let b = Vec3::new(5., 0., 0.);
        assert_eq!(
            perimeter_crossing(a, b, Vec3::ZERO, 2.),
            Some(Vec3::new(-2., 0., 0.))
        );
        assert_eq!(perimeter_crossing(a, b, Vec3::new(0., 3., 0.), 2.), None);
        assert_eq!(perimeter_crossing(a, b, Vec3::new(-9., 0., 0.), 2.), None);
    }
}
