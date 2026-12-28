// The insurance adjuster insists we reproduce the chase without the original witnesses.
use openrage_core::{Mat34, Vec3};
use openrage_runtime::{
    Engine, IncidentError, IncidentId, IncidentTarget,
    PoliceService::{Boat, Patrol},
    RouteState,
};
use openrage_world::{AssetType, EntityId, RuntimeArchetype};

fn scene() -> Engine {
    let mut e = Engine::new(Default::default());
    e.world
        .live_entities
        .register_archetype(
            RuntimeArchetype::new("unit", AssetType::Fragment).with_attachment_point("passenger"),
        )
        .unwrap();
    e
}

fn position(e: &Engine, id: EntityId) -> Vec3 {
    e.world
        .live_entities
        .entity(id)
        .unwrap()
        .transform
        .translation()
}

#[test]
fn failed_handoff_preserves_a_due_request_and_success_consumes_once() {
    let mut e = scene();
    e.wanted.report(3, false, Patrol).unwrap();
    let target = IncidentTarget::Point(Vec3::ZERO);
    assert_eq!(e.accept_dispatch(target, 2.0, 1), Ok(None));
    e.tick_gameplay(5.0);
    assert_eq!(
        e.accept_dispatch(IncidentTarget::Entity(EntityId(999)), 2.0, 1),
        Err(IncidentError::Target)
    );
    assert_eq!(
        e.accept_dispatch(target, f32::NAN, 1),
        Err(IncidentError::Radius)
    );
    assert_eq!(e.accept_dispatch(target, 2.0, 0), Err(IncidentError::Units));
    e.wanted.enable_player_dispatch(false);
    assert_eq!(e.accept_dispatch(target, 2.0, 1), Ok(None));
    e.wanted.enable_player_dispatch(true);
    let id = e.accept_dispatch(target, 2.0, 2).unwrap().unwrap();
    assert_eq!(e.incident(id).unwrap().vacancies(Patrol), 2);
    assert_eq!(e.accept_dispatch(target, 2.0, 2), Ok(None));
    assert_eq!(e.wanted.level(), 3);
}

#[test]
fn follows_a_moving_target_and_stops_at_radius_without_overshoot() {
    let mut e = scene();
    let target = e
        .world
        .live_entities
        .spawn("unit", Mat34::identity())
        .unwrap();
    let id = e
        .create_incident(IncidentTarget::Entity(target), 2.0, Patrol, 1)
        .unwrap();
    let unit = e
        .spawn_responder(id, Patrol, "unit", Vec3::new(10.0, 0.0, 0.0), 4.0)
        .unwrap();
    e.tick_scripts(1.0);
    assert_eq!(position(&e, unit).x, 10.0);
    e.tick_gameplay(0.5);
    assert_eq!(position(&e, unit).x, 8.0);
    e.tick_gameplay(20.0);
    assert_eq!(position(&e, unit).x, 2.0);
    e.world
        .live_entities
        .entity_mut(target)
        .unwrap()
        .transform
        .rows[0][3] = 12.0;
    e.tick_gameplay(2.0);
    assert_eq!(position(&e, unit).x, 10.0);
    e.world.live_entities.despawn(target);
    e.tick_gameplay(1.0);
    assert_eq!(position(&e, unit).x, 10.0);
    assert!(e.delete_incident(id));
    assert!(e.world.live_entities.is_empty());
}

#[test]
fn invalid_or_disabled_spawns_do_not_consume_capacity() {
    let mut e = scene();
    let bad = Vec3::new(f32::INFINITY, 0.0, 0.0);
    assert_eq!(
        e.create_incident(IncidentTarget::Point(bad), 1.0, Patrol, 1),
        Err(IncidentError::Target)
    );
    let id = e
        .create_incident(IncidentTarget::Point(Vec3::ZERO), 0.0, Patrol, 1)
        .unwrap();
    e.wanted.enable_service(Patrol, false);
    assert_eq!(
        e.spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0),
        Err(IncidentError::Disabled)
    );
    e.wanted.enable_service(Patrol, true);
    assert_eq!(
        e.spawn_responder(id, Patrol, "missing", Vec3::ZERO, 1.0),
        Err(IncidentError::Archetype("missing".into()))
    );
    for (point, speed) in [(bad, 1.0), (Vec3::ZERO, 0.0), (Vec3::ZERO, f32::NAN)] {
        assert_eq!(
            e.spawn_responder(id, Patrol, "unit", point, speed),
            Err(IncidentError::Spawn)
        );
    }
    assert!(e.world.live_entities.is_empty());
    let first = e
        .spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0)
        .unwrap();
    assert_eq!(
        e.spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0),
        Err(IncidentError::Full)
    );
    e.world.live_entities.despawn(first);
    e.tick_gameplay(0.1);
    assert_eq!(e.incident(id).unwrap().vacancies(Patrol), 1);
    let next = e
        .spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0)
        .unwrap();
    assert_ne!(first, next);
}

#[test]
fn resizing_preserves_older_units_and_releases_passengers() {
    let mut e = scene();
    let id = e
        .create_incident(IncidentTarget::Point(Vec3::ZERO), 0.0, Patrol, 2)
        .unwrap();
    e.set_incident_units(id, Boat, 1).unwrap();
    assert_eq!(
        e.set_incident_units(id, Patrol, 32),
        Err(IncidentError::Units)
    );
    let first = e
        .spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0)
        .unwrap();
    let last = e
        .spawn_responder(id, Patrol, "unit", Vec3::ZERO, 1.0)
        .unwrap();
    let boat = e
        .spawn_responder(id, Boat, "unit", Vec3::ZERO, 1.0)
        .unwrap();
    let passenger = e
        .world
        .live_entities
        .spawn("unit", Mat34::identity())
        .unwrap();
    e.world
        .live_entities
        .attach(passenger, last, "passenger", Mat34::identity())
        .unwrap();
    e.set_incident_units(id, Patrol, 1).unwrap();
    assert!(e.world.live_entities.entity(last).is_none());
    assert!(
        e.world
            .live_entities
            .entity(passenger)
            .unwrap()
            .attachment
            .is_none()
    );
    assert_eq!(
        e.incident(id).unwrap().responders().collect::<Vec<_>>(),
        vec![(Patrol, first), (Boat, boat)]
    );
    assert!(e.delete_incident(id));
    assert!(!e.delete_incident(id));
    assert!(e.incident(id).is_none());
    assert_eq!(e.world.entity_count, 1);
    assert!(e.world.live_entities.entity(passenger).is_some());
}

#[test]
fn movement_respects_physics_ownership_and_health() {
    let mut e = scene();
    let id = e
        .create_incident(
            IncidentTarget::Point(Vec3::new(3.0, 4.0, 0.0)),
            0.0,
            Patrol,
            1,
        )
        .unwrap();
    let unit = e
        .spawn_responder(id, Patrol, "unit", Vec3::ZERO, 5.0)
        .unwrap();
    e.world.live_entities.entity_mut(unit).unwrap().physics_body = Some(3);
    e.tick_gameplay(1.0);
    assert_eq!(position(&e, unit), Vec3::ZERO);
    e.world.live_entities.entity_mut(unit).unwrap().physics_body = None;
    e.tick_gameplay(0.5);
    assert_eq!(position(&e, unit), Vec3::new(1.5, 2.0, 0.0));
    e.world.live_entities.apply_damage(unit, 100.0).unwrap();
    e.tick_gameplay(1.0);
    assert_eq!(position(&e, unit), Vec3::new(1.5, 2.0, 0.0));
}

#[test]
fn large_steps_cannot_tunnel_through_a_solid_or_get_stuck_on_a_proxy() {
    let mut e = scene();
    let bounds = openrage_world::YbnDocument::from_json_str(include_str!(
        "../../../tests/fixtures/world/openrage_block_bounds.json"
    ))
    .unwrap();
    e.physics.load_ybn_fixture(bounds);
    let id = e
        .create_incident(
            IncidentTarget::Point(Vec3::new(4.0, 2.0, 0.5)),
            0.0,
            Patrol,
            1,
        )
        .unwrap();
    let unit = e
        .spawn_responder(id, Patrol, "unit", Vec3::new(0.0, 2.0, 0.5), 100.0)
        .unwrap();
    e.tick_gameplay(1.0);
    assert!((0.49..0.5).contains(&position(&e, unit).x));
    e.tick_gameplay(1.0);
    assert!(position(&e, unit).x < 0.5);
    e.physics.collision = None;
    e.tick_gameplay(1.0);
    assert_eq!(position(&e, unit), Vec3::new(4.0, 2.0, 0.5));
}

fn routed_scene(target: Vec3, radius: f32) -> (Engine, IncidentId, EntityId) {
    let mut e = scene();
    let bounds = openrage_world::YbnDocument::from_json_str(include_str!(
        "../../../tests/fixtures/world/openrage_block_bounds.json"
    ))
    .unwrap();
    e.physics.load_ybn_fixture(bounds);
    let id = e
        .create_incident(IncidentTarget::Point(target), radius, Patrol, 1)
        .unwrap();
    e.set_incident_detours(id, true).unwrap();
    let unit = e
        .spawn_responder(id, Patrol, "unit", Vec3::new(0., 2., 0.5), 1.)
        .unwrap();
    (e, id, unit)
}

#[test]
fn corners_do_not_refill_the_fuel_tank() {
    let goal = Vec3::new(4., 2., 0.5);
    let (mut e, id, unit) = routed_scene(goal, 0.);
    let (mut split, _, other) = routed_scene(goal, 0.);
    e.tick_gameplay(2.);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Detour)
    );
    for _ in 0..20 {
        let a = position(&split, other);
        split.tick_gameplay(0.1);
        let b = position(&split, other);
        assert!((a.x - b.x).hypot(a.y - b.y) <= 0.10001);
        assert!(b.x < 0.5 || b.x > 1.5 || b.y < 1.5 || b.y > 2.5);
    }
    let a = position(&e, unit);
    let b = position(&split, other);
    assert!((a.x - b.x).hypot(a.y - b.y) < 0.0001, "{a:?} {b:?}");
    e.tick_gameplay(100.);
    assert_eq!(position(&e, unit), goal);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Arrived)
    );
}

#[test]
fn unreachable_targets_wait_until_the_geometry_changes() {
    let goal = Vec3::new(1., 2., 0.5);
    let (mut e, id, unit) = routed_scene(goal, 0.);
    let start = position(&e, unit);
    e.tick_gameplay(50.);
    assert_eq!(position(&e, unit), start);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Blocked)
    );
    e.physics.collision = None;
    e.tick_gameplay(0.25);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Direct)
    );
    assert_eq!(position(&e, unit).x, 0.25);
    e.set_incident_detours(id, false).unwrap();
    assert_eq!(e.incident(id).unwrap().route_state(unit), None);
}

#[test]
fn the_perimeter_can_be_reachable_even_when_the_center_is_inside_a_wall() {
    let (mut e, id, unit) = routed_scene(Vec3::new(1., 2., 0.5), 0.75);
    e.tick_gameplay(5.);
    assert_eq!(position(&e, unit), Vec3::new(0.25, 2., 0.5));
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Arrived)
    );
}

#[test]
fn unsupported_elevation_and_work_limits_never_bypass_collision() {
    let (mut e, id, unit) = routed_scene(Vec3::new(4., 2., 0.8), 0.);
    e.tick_gameplay(10.);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::DifferentElevation)
    );
    assert_eq!(position(&e, unit).x, 0.);
    let (mut e, id, unit) = routed_scene(Vec3::new(4., 2., 0.5), 0.);
    let bounds = &mut e.physics.collision.as_mut().unwrap().bounds;
    let obstacle = bounds[1].clone();
    bounds.extend(vec![obstacle; 17]);
    e.tick_gameplay(10.);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::TooManySolids)
    );
    assert_eq!(position(&e, unit).x, 0.);
}

#[test]
fn a_moving_target_invalidates_the_previous_detour() {
    let (mut e, old, _) = routed_scene(Vec3::ZERO, 0.);
    e.delete_incident(old);
    let mut t = Mat34::identity();
    t.rows[0][3] = 4.;
    t.rows[1][3] = 2.;
    t.rows[2][3] = 0.5;
    let target = e.world.live_entities.spawn("unit", t).unwrap();
    let id = e
        .create_incident(IncidentTarget::Entity(target), 0., Patrol, 1)
        .unwrap();
    e.set_incident_detours(id, true).unwrap();
    let unit = e
        .spawn_responder(id, Patrol, "unit", Vec3::new(0., 2., 0.5), 1.)
        .unwrap();
    e.tick_gameplay(0.25);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Detour)
    );
    e.world
        .live_entities
        .entity_mut(target)
        .unwrap()
        .transform
        .rows[0][3] = -2.;
    e.tick_gameplay(5.);
    assert_eq!(position(&e, unit), position(&e, target));
    e.world.live_entities.despawn(target);
    e.tick_gameplay(1.);
    assert_eq!(e.incident(id).unwrap().route_state(unit), None);
}

#[test]
fn detours_replan_after_a_wall_disappears_or_the_host_moves_a_unit() {
    let (mut e, id, unit) = routed_scene(Vec3::new(4., 2., 0.5), 0.);
    e.tick_gameplay(0.25);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Detour)
    );
    let walls = e.physics.collision.take();
    e.tick_gameplay(0.1);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Direct)
    );
    e.physics.collision = walls;
    e.tick_gameplay(0.01);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Detour)
    );
    e.world
        .live_entities
        .entity_mut(unit)
        .unwrap()
        .transform
        .rows[0][3] = 3.;
    e.tick_gameplay(0.1);
    assert_eq!(
        e.incident(id).unwrap().route_state(unit),
        Some(RouteState::Direct)
    );
    assert!(position(&e, unit).x > 3.);
}
