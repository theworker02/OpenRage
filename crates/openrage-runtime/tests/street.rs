//! Traffic court accepts frame-by-frame evidence.
use openrage_runtime::{Engine, Light, PoliceService, TrafficSystem, WalkState};
use serde_json::{Value, json};
const CITY: &str = include_str!("../../../tests/fixtures/world/traffic_city.json");
fn city() -> Engine {
    let mut e = Engine::new(Default::default());
    e.traffic = TrafficSystem::from_json(CITY).unwrap();
    e
}
#[test]
fn queues_stop_before_walkers_and_depart_on_their_own_green() {
    let mut e = city();
    for tick in 1..=1560 {
        e.tick_gameplay(1. / 60.);
        let t = &e.traffic;
        let mut signals = t.crossings();
        let east = signals.next().unwrap();
        let north = signals.next().unwrap();
        assert!(east.light != Light::Green || north.light != Light::Green);
        if tick < 480 {
            assert!(t.driver(10).unwrap().body.position.x <= -7.4);
        }
        if tick < 1020 {
            assert!(t.driver(20).unwrap().body.position.y <= -7.4);
        }
        if tick == 330 {
            assert_eq!(east.walk, Some(WalkState::Crossing));
            assert_eq!(north.walk, Some(WalkState::Resting));
            let x = |id| t.driver(id).unwrap().body.position.x;
            assert!(x(10) - x(11) > 4.25 && x(11) - x(12) > 4.25);
        }
        if tick == 600 {
            assert_eq!(east.light, Light::Green);
            assert!(t.driver(10).unwrap().body.position.x > 0.);
        }
        if tick == 840 {
            assert_eq!(east.light, Light::Amber);
        }
        if tick == 1140 {
            assert_eq!(north.light, Light::Green);
            assert!(t.driver(20).unwrap().body.position.y > 0.);
        }
    }
}
#[test]
fn slow_walker_extends_red_without_vehicles_and_returns_next_cycle() {
    let mut s: Value = serde_json::from_str(CITY).unwrap();
    s["roads"][0]["lanes"] = json!(2);
    s["vehicles"] = json!([]);
    s["wanted_patrol"] = Value::Null;
    let mut t = TrafficSystem::from_json(&s.to_string()).unwrap();
    for _ in 0..9 {
        t.tick(1.);
    }
    let c = t.crossings().next().unwrap();
    assert_eq!(c.light, Light::Red);
    assert_eq!(c.walk, Some(WalkState::Crossing));
    for _ in 0..3 {
        t.tick(1.);
    }
    let c = t.crossings().next().unwrap();
    assert_eq!(c.light, Light::Green);
    assert_eq!(c.pedestrian, Some(c.curbs[1]));
    for _ in 0..15 {
        t.tick(1.);
    }
    let c = t.crossings().next().unwrap();
    assert!(c.returning());
    assert_eq!(c.walk, Some(WalkState::Crossing));
}
#[test]
fn occupied_crosswalk_blocks_departure() {
    let mut e = city();
    e.traffic.spawn_at(31, 1, 3, 0.5, 52.).unwrap();
    e.tick_gameplay(1.);
    let c = e.traffic.crossings().next().unwrap();
    assert_eq!(c.walk, Some(WalkState::Waiting));
    e.traffic.remove(31);
    e.tick_gameplay(1.);
    assert_eq!(
        e.traffic.crossings().next().unwrap().walk,
        Some(WalkState::Crossing)
    );
}
#[test]
fn dispatch_respects_delay_toggles_and_clear() {
    let mut e = city();
    e.wanted.report(3, false, PoliceService::Patrol).unwrap();
    for _ in 0..4 {
        e.tick_gameplay(1.);
    }
    assert!(e.traffic.pursuit().is_none());
    e.wanted.enable_player_dispatch(false);
    e.tick_gameplay(1.);
    assert!(e.traffic.pursuit().is_none());
    e.wanted.enable_player_dispatch(true);
    e.tick_gameplay(1. / 60.);
    assert_eq!(e.traffic.pursuit().unwrap().units, [11, 12]);
    assert!(e.wanted.take_dispatch().is_none());
    e.wanted.clear();
    e.tick_gameplay(1. / 60.);
    assert!(e.traffic.pursuit().is_none());
}
#[test]
fn other_services_and_removed_rosters_leave_requests_for_the_host() {
    for service in [PoliceService::Helicopter, PoliceService::Patrol] {
        let mut e = city();
        if service == PoliceService::Patrol {
            e.traffic.remove(10);
        }
        e.wanted.report(2, false, service).unwrap();
        for _ in 0..5 {
            e.tick_gameplay(1.);
        }
        assert!(e.traffic.pursuit().is_none());
        assert_eq!(e.wanted.take_dispatch().unwrap().service, service);
    }
}
#[test]
fn reject_bad_signals_and_ambiguous_pursuits() {
    for (key, value) in [
        ("signals", json!([{"from":2,"to":1}])),
        ("signals", json!([{"from":1,"to":2},{"from":1,"to":2}])),
        ("signals", json!([{"from":1,"to":2,"walker_speed":0}])),
        ("pursuit", json!({"target":10,"units":[11],"gap":7})),
    ] {
        let mut scene: Value = serde_json::from_str(CITY).unwrap();
        scene[key] = value;
        assert!(TrafficSystem::from_json(&scene.to_string()).is_err());
    }
}

#[test]
fn player_steers_off_route_and_both_patrol_cars_follow() {
    let mut e = city();
    let id = e.drive_patrol_target().unwrap();
    assert_eq!(id, 10);
    e.wanted.report(3, false, PoliceService::Patrol).unwrap();
    for _ in 0..300 {
        e.tick_gameplay(1. / 60.);
    }
    assert!(e.traffic.pursuit().is_some());
    for tick in 0..480 {
        e.physics.vehicle.on_ground = true;
        e.physics.step_vehicle(
            if tick < 60 { 1. } else { 0. },
            if tick < 80 { -1. } else { 0. },
            1. / 60.,
            &[],
        );
        e.tick_gameplay(1. / 60.);
        assert_eq!(
            e.physics.vehicle.position,
            e.traffic.driver(id).unwrap().body.position
        );
    }
    assert!(e.physics.vehicle.position.y < -6.);
    for id in [11, 12] {
        let pos = e.traffic.driver(id).unwrap().body.position;
        assert!(pos.y < -1., "unit {id} at {pos:?}");
    }
    e.wanted.clear();
    e.tick_gameplay(1. / 60.);
    assert!(e.traffic.pursuit().is_none());
    assert_eq!(e.traffic.controlled_vehicle(), Some(10));
}
#[test]
fn routing_prefers_shorter_path_and_rest_then_returns() {
    let mut s: Value = serde_json::from_str(CITY).unwrap();
    s["paths"] = json!({"nodes":[{"id":0,"x":0,"y":50},{"id":1,"x":0,"y":62},{"id":2,"x":6,"y":50},{"id":3,"x":6,"y":56}],
 "links":[[0,1],[1,3],[0,2],[2,3]],"people":[{"id":0,"from":0,"to":3,"speed":2}]});
    let mut t = TrafficSystem::from_json(&s.to_string()).unwrap();
    assert_eq!(t.pedestrians().next().unwrap().waypoint().x, 6.);
    for _ in 0..6 {
        t.tick(1.);
    }
    assert_eq!(
        t.pedestrians().next().unwrap().behavior,
        openrage_runtime::Behavior::Resting
    );
    for _ in 0..4 {
        t.tick(1.);
    }
    assert!(t.pedestrians().next().unwrap().position.y < 53.);
    s["paths"]["links"] = json!([[0, 1], [2, 3]]);
    assert!(TrafficSystem::from_json(&s.to_string()).is_err());
}
#[test]
fn meeting_walkers_pass_without_merging_into_one_taxpayer() {
    let mut e = city();
    let mut avoiding = false;
    for _ in 0..720 {
        e.tick_gameplay(1. / 60.);
        let people: Vec<_> = e.traffic.pedestrians().collect();
        avoiding |= people
            .iter()
            .any(|p| p.behavior == openrage_runtime::Behavior::Avoiding);
        for (i, a) in people.iter().enumerate() {
            for b in &people[i + 1..] {
                assert!((a.position.x - b.position.x).hypot(a.position.y - b.position.y) > 0.6);
            }
        }
    }
    assert!(avoiding);
    let x = |id| {
        e.traffic
            .pedestrians()
            .find(|p| p.id == id)
            .unwrap()
            .position
            .x
    };
    assert!(x(4) > x(5));
}
#[test]
fn walker_evades_a_moving_vehicle_then_resumes() {
    let mut e = city();
    e.drive_patrol_target().unwrap();
    e.physics.vehicle.position.y = 3.;
    e.physics.vehicle.speed = 8.;
    e.tick_gameplay(1. / 60.);
    assert!(
        e.traffic
            .pedestrians()
            .any(|p| p.behavior == openrage_runtime::Behavior::Fleeing)
    );
    e.physics.vehicle.speed = 0.;
    e.tick_gameplay(1.);
    assert!(
        e.traffic
            .pedestrians()
            .all(|p| p.behavior != openrage_runtime::Behavior::Fleeing)
    );
}

#[test]
fn stopped_driver_reacts_before_accelerating_and_brake_lamps_release() {
    let mut e = city();
    for _ in 0..8 {
        e.tick_gameplay(1.);
    }
    assert_eq!(e.traffic.crossings().next().unwrap().light, Light::Green);
    let car = e.traffic.driver(10).unwrap();
    assert!(car.braking && car.body.speed == 0.);
    e.tick_gameplay(0.55);
    let car = e.traffic.driver(10).unwrap();
    assert!(!car.braking && car.body.speed > 0.);
}
#[test]
fn empty_patrol_is_not_a_player_spawn() {
    let mut e = city();
    e.traffic.remove(10);
    assert!(e.drive_patrol_target().is_err());
    assert!(e.traffic.controlled_vehicle().is_none());
}
