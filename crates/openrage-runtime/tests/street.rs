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
