// Let the insurance company watch this intersection sixty times a second.
use openrage_runtime::{DrivingState, Engine, RoadError, TrafficSystem};
use serde_json::{Value, json};

const CROSSING: &str = include_str!("../../../tests/fixtures/world/traffic_crossing.json");

fn crossing() -> TrafficSystem {
    TrafficSystem::from_json(CROSSING).unwrap()
}

fn route(t: &TrafficSystem, speed: f32) -> Vec<u16> {
    t.network()
        .route(1, 4, speed)
        .unwrap()
        .unwrap()
        .iter()
        .map(|r| r.to)
        .collect()
}

#[test]
fn travel_time_one_way_and_junction_closures() {
    let mut t = crossing();
    assert_eq!(route(&t, 8.), [2, 3, 4]);
    assert!(t.network().route(4, 1, 8.).unwrap().is_none());
    assert!(t.network().route(4, 4, 8.).unwrap().unwrap().is_empty());
    assert!(matches!(
        t.set_node_enabled(99, false),
        Err(RoadError::Unknown(99))
    ));
    t.set_node_enabled(2, false).unwrap();
    assert_eq!(route(&t, 8.), [7, 4]);
    assert_eq!(t.driver(10).unwrap().next_node(), Some(7));
    assert_eq!(t.driver(20).unwrap().state, DrivingState::NoRoute);
    t.set_node_enabled(2, true).unwrap();
    assert_eq!(t.driver(20).unwrap().next_node(), Some(2));
    t.set_node_enabled(2, false).unwrap();
    for _ in 0..30 {
        t.tick(1.);
    }
    assert_eq!(t.driver(10).unwrap().state, DrivingState::Arrived);
    assert_eq!(t.driver(20).unwrap().body.speed, 0.);
}

#[test]
fn a_faster_bypass_can_beat_a_short_road() {
    let mut scene: Value = serde_json::from_str(CROSSING).unwrap();
    scene["roads"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from":1,"to":4,"speed":3}));
    let t = TrafficSystem::from_json(&scene.to_string()).unwrap();
    assert_eq!(route(&t, 8.), [2, 3, 4]);
    assert_eq!(route(&t, 2.), [4]);
}

#[test]
fn yield_cross_turn_and_resume_without_overlap() {
    let mut e = Engine::new(Default::default());
    e.traffic = crossing();
    e.tick_scripts(1.);
    assert_eq!(e.traffic.driver(10).unwrap().body.speed, 0.);
    let mut turn = false;
    let mut resumed = false;
    for _ in 0..(60 * 20) {
        let before = e.traffic.driver(10).unwrap().body;
        e.tick_gameplay(1. / 60.);
        let a = e.traffic.driver(10).unwrap();
        let b = e.traffic.driver(20).unwrap();
        let p = a.body.position;
        let q = b.body.position;
        assert!((p.x - q.x).hypot(p.y - q.y) >= 2.5);
        assert!((a.body.yaw - before.yaw).abs() <= 2.2 / 60. + 0.0001);
        assert!((0.0..=8.001).contains(&a.body.speed));
        if a.node == 3 {
            assert!(a.body.speed <= 6.001);
        }
        if a.state == DrivingState::Turning && a.body.speed > 0.5 {
            turn = true;
        }
        if b.yield_ticks > 0 && b.body.speed > 1. && b.state == DrivingState::Driving {
            resumed = true;
        }
    }
    assert!(turn && resumed);
    for d in e.traffic.drivers() {
        assert_eq!(d.state, DrivingState::Arrived);
        assert_eq!(d.body.speed, 0.);
        let goal = e.traffic.network().position(d.destination).unwrap();
        assert!((goal.x - d.body.position.x).hypot(goal.y - d.body.position.y) <= 0.35);
    }
}

#[test]
fn parked_vehicles_block_then_release_a_lane() {
    let mut t = crossing();
    t.remove(20);
    t.spawn(30, 2, 2, 1.).unwrap();
    for _ in 0..6 {
        t.tick(1.);
    }
    let d = t.driver(10).unwrap();
    assert!(d.body.position.x <= -2.5 && d.body.speed == 0.0, "{d:?}");
    assert_eq!(d.state, DrivingState::Yielding);
    t.remove(30).unwrap();
    for _ in 0..20 {
        t.tick(1.);
    }
    assert_eq!(t.driver(10).unwrap().state, DrivingState::Arrived);
}

#[test]
fn a_closed_junction_stops_an_incoming_driver_until_reopened() {
    let mut t = crossing();
    t.tick(1.);
    t.set_node_enabled(2, false).unwrap();
    for _ in 0..6 {
        t.tick(1.);
    }
    assert_eq!(t.driver(10).unwrap().state, DrivingState::NoRoute);
    t.set_node_enabled(2, true).unwrap();
    for _ in 0..20 {
        t.tick(1.);
    }
    assert_eq!(t.driver(10).unwrap().state, DrivingState::Arrived);
}

#[test]
fn frame_partition_and_input_order_do_not_change_the_replay() {
    let mut raw: Value = serde_json::from_str(CROSSING).unwrap();
    for k in ["nodes", "roads", "vehicles"] {
        raw[k].as_array_mut().unwrap().reverse();
    }
    let mut a = crossing();
    let mut b = TrafficSystem::from_json(&raw.to_string()).unwrap();
    for dt in [0., -1., f32::INFINITY, f32::NAN] {
        a.tick(dt);
    }
    for _ in 0..10 {
        a.tick(1.);
        for _ in 0..60 {
            b.tick(1. / 60.);
        }
        for (x, y) in a.drivers().zip(b.drivers()) {
            assert_eq!(x.body.position, y.body.position);
            assert_eq!(x.yield_ticks, y.yield_ticks);
            assert_eq!(x.state, y.state);
        }
    }
}

#[test]
fn bad_topology_and_invalid_spawns_fail_before_replay() {
    for (key, value) in [
        ("nodes", json!([])),
        ("nodes", json!([{"id":1,"x":0,"y":0},{"id":1,"x":2,"y":0}])),
        ("roads", json!([{"from":1,"to":1,"speed":4}])),
        ("roads", json!([{"from":1,"to":999,"speed":4}])),
        ("roads", json!([{"from":1,"to":2,"speed":0}])),
        (
            "roads",
            json!([{"from":1,"to":2,"speed":4},{"from":1,"to":2,"speed":5}]),
        ),
        (
            "vehicles",
            json!([{"id":1,"from":1,"to":2,"cruise":1},{"id":2,"from":1,"to":3,"cruise":1}]),
        ),
    ] {
        let mut scene: Value = serde_json::from_str(CROSSING).unwrap();
        scene[key] = value;
        assert!(TrafficSystem::from_json(&scene.to_string()).is_err());
    }
    let mut t = crossing();
    assert!(t.spawn(10, 7, 4, 4.).is_err());
    assert!(t.spawn(42, 7, 4, f32::NAN).is_err());
    assert_eq!(t.drivers().count(), 2);
}

fn lane(opposing: bool) -> TrafficSystem {
    let end = if opposing { 1 } else { 3 };
    let scene = json!({
        "nodes":[{"id":1,"x":0,"y":0},{"id":2,"x":12,"y":0},{"id":3,"x":100,"y":0}],
        "roads":[{"from":1,"to":3,"speed":14},{"from":2,"to":3,"speed":5},{"from":2,"to":1,"speed":6}],
        "vehicles":[{"id":1,"from":1,"to":3,"cruise":14},{"id":2,"from":2,"to":end,"cruise":5}]
    });
    TrafficSystem::from_json(&scene.to_string()).unwrap()
}

#[test]
fn faster_driver_matches_the_leader_and_accelerates_after_it_leaves() {
    let mut t = lane(false);
    for _ in 0..360 {
        t.tick(1. / 60.);
        assert!(t.driver(2).unwrap().body.position.x - t.driver(1).unwrap().body.position.x >= 2.5);
    }
    let car = t.driver(1).unwrap();
    assert!((car.body.speed - 5.).abs() < 0.1, "{car:?}");
    assert!(car.yield_ticks > 0);
    t.remove(2);
    t.tick(1.);
    assert!(t.driver(1).unwrap().body.speed > 10.);
}

#[test]
fn head_on_drivers_brake_instead_of_passing_through_each_other() {
    let mut t = lane(true);
    for _ in 0..120 {
        t.tick(1. / 60.);
    }
    let a = t.driver(1).unwrap();
    let b = t.driver(2).unwrap();
    assert_eq!((a.body.speed, b.body.speed), (0., 0.));
    assert!(b.body.position.x - a.body.position.x >= 2.5);
    assert!(a.yield_ticks > 0 && b.yield_ticks > 0);
}

#[test]
fn manual_vehicle_has_priority_without_losing_control() {
    let mut e = Engine::new(Default::default());
    e.traffic = crossing();
    e.traffic.remove(20);
    e.physics.mode = openrage_physics::ControlMode::Driving;
    e.physics.vehicle.position = openrage_core::Vec3::new(-10., 0., 0.45);
    for _ in 0..5 {
        e.tick_gameplay(1.);
    }
    assert_eq!(e.physics.vehicle.position.x, -10.);
    assert!(e.traffic.driver(10).unwrap().body.position.x <= -12.5);
    assert_eq!(e.traffic.driver(10).unwrap().body.speed, 0.);
    e.physics.vehicle.position.y = 10.;
    e.tick_gameplay(1.);
    assert!(e.traffic.driver(10).unwrap().body.speed > 0.);
}

#[test]
fn bound_input_size_work_and_fixed_step_catch_up() {
    assert!(matches!(
        TrafficSystem::from_json(&" ".repeat(1_048_577)),
        Err(RoadError::SceneBytes)
    ));
    let mut scene: Value = serde_json::from_str(CROSSING).unwrap();
    scene["vehicles"] = json!(vec![scene["vehicles"][0].clone(); 65]);
    assert!(matches!(
        TrafficSystem::from_json(&scene.to_string()),
        Err(RoadError::Size)
    ));
    let mut a = crossing();
    let mut b = crossing();
    a.tick(f32::MAX);
    b.tick(1.);
    assert_eq!(
        a.driver(10).unwrap().body.position,
        b.driver(10).unwrap().body.position
    );
}
