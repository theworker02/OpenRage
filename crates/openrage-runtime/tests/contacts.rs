//! A crash test dummy with a very strict return policy.
use openrage_runtime::{Behavior, Contact, Engine, TrafficSystem};
use serde_json::{Value, json};
const CITY: &str = include_str!("../../../tests/fixtures/world/traffic_city.json");
fn drive() -> Engine {
    let mut e = Engine::new(Default::default());
    e.traffic = TrafficSystem::from_json(CITY).unwrap();
    e.drive_patrol_target().unwrap();
    e
}

#[test]
fn wall_stops_the_old_off_route_turn() {
    let mut e = drive();
    for i in 0..300 {
        e.physics.vehicle.on_ground = true;
        e.physics
            .step_vehicle(1., if i < 80 { 1. } else { 0. }, 1. / 60., &[]);
        e.tick_gameplay(1. / 60.);
        let d = e.traffic.driver(10).unwrap();
        assert_eq!(d.body.position, e.physics.vehicle.position);
        if let Some(Contact::Building(_)) = d.contact {
            assert_eq!(d.body.speed, 0.);
            assert!(d.body.position.y < 7.8);
            return;
        }
    }
    panic!("driver missed the storefront");
}
#[test]
fn swept_wall_hit_and_reversing_out() {
    let mut e = drive();
    e.physics.vehicle.position.y = 23.;
    e.tick_gameplay(1. / 60.);
    let p = e.physics.vehicle.position;
    assert!((6.6..6.81).contains(&p.y), "{p:?}");
    assert_eq!(
        e.traffic.driver(10).unwrap().contact,
        Some(Contact::Building(1))
    );
    e.physics.vehicle.position.y -= 1.;
    e.tick_gameplay(1. / 60.);
    assert!(e.physics.vehicle.position.y < p.y - 0.9);
    assert!(e.traffic.driver(10).unwrap().contact.is_none());
}

#[test]
fn backing_into_a_patrol_car_does_not_tunnel_through_it() {
    let mut e = drive();
    e.physics.vehicle.position.x = -42.;
    e.physics.vehicle.speed = -5.;
    e.tick_gameplay(1. / 60.);
    let d = e.traffic.driver(10).unwrap();
    assert_eq!(d.contact, Some(Contact::Vehicle(11)));
    assert!(d.body.position.x - e.traffic.driver(11).unwrap().body.position.x >= 4.39);
    assert_eq!(e.physics.vehicle.speed, 0.);
}

fn network() -> Value {
    json!({
        "nodes":[{"id":0,"x":0,"y":0},{"id":1,"x":30,"y":0},{"id":2,"x":10,"y":0}],
        "roads":[{"from":0,"to":1,"speed":9}],
        "vehicles":[],
        "paths":{"nodes":[{"id":0,"x":0,"y":0},{"id":1,"x":20,"y":0},{"id":2,"x":0,"y":8},{"id":3,"x":20,"y":8}],
        "links":[[0,1],[0,2],[2,3],[3,1]],"people":[{"id":1,"from":0,"to":1,"speed":2}]}
    })
}
#[test]
fn buildings_reroute_walkers_and_block_autonomous_drivers() {
    let mut scene = network();
    scene["buildings"] = json!([{"x":10,"y":0,"height":7}]);
    scene["vehicles"] = json!([{"id":42,"from":0,"to":1,"cruise":9}]);
    let mut t = TrafficSystem::from_json(&scene.to_string()).unwrap();
    assert_eq!(t.pedestrians().next().unwrap().waypoint().y, 8.);
    for _ in 0..5 {
        t.tick(1.);
    }
    let d = t.driver(42).unwrap();
    assert!(d.body.position.x <= 3.83 && d.body.speed < 0.01);
    assert!(t.spawn(32, 2, 2, 1.).is_err());
    scene["buildings"] = json!([{"x":10,"y":0,"height":7},{"x":11,"y":0,"height":8}]);
    assert!(TrafficSystem::from_json(&scene.to_string()).is_err());
}
#[test]
fn a_new_obstruction_forces_backtracking_and_a_detour() {
    let mut t = TrafficSystem::from_json(&network().to_string()).unwrap();
    t.tick(1.);
    assert!(t.pedestrians().next().unwrap().position.x > 1.9);
    t.spawn(8, 2, 2, 1.).unwrap();
    for _ in 0..3 {
        t.tick(1.);
    }
    assert!(t.pedestrians().next().unwrap().position.y > 3.);
    for _ in 0..14 {
        t.tick(1.);
    }
    assert!(t.pedestrians().next().unwrap().position.x > 19.);
}
#[test]
fn closed_only_exit_waits_until_a_car_leaves() {
    let mut scene = network();
    scene["paths"]["links"] = json!([[0, 1]]);
    let mut t = TrafficSystem::from_json(&scene.to_string()).unwrap();
    t.spawn(8, 2, 2, 1.).unwrap();
    t.tick(1.);
    assert_eq!(t.pedestrians().next().unwrap().behavior, Behavior::Waiting);
    t.remove(8);
    t.tick(1.);
    assert!(t.pedestrians().next().unwrap().position.x > 1.4);
}
