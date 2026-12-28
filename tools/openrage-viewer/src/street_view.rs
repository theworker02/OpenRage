//! Native street scene. All coordinates come from the same fixed-step simulation as the CLI.
use anyhow::{Context, Result, ensure};
use glam::{Quat, Vec3};
use openrage_assets::{FixtureScene, Mesh, TextureImage, Vertex};
use openrage_render::Renderer;
use openrage_runtime::{Engine, LANE_WIDTH, Light, PoliceService, TrafficSystem, WalkState};
use std::{io::Read, path::Path};

mod detail;
type Color = [f32; 3];
const INK: Color = [0.018, 0.026, 0.044];
const WHITE: Color = [0.93, 0.94, 0.88];
const GOLD: Color = [1.0, 0.52, 0.055];
const RED: Color = [1.0, 0.035, 0.014];
const BLUE: Color = [0.026, 0.36, 1.0];
const GLASS: Color = [0.045, 0.13, 0.19];
const STEEL: Color = [0.21, 0.28, 0.31];

#[derive(Default)]
struct Model {
    mesh: Mesh,
    origin: Vec3,
    rot: Quat,
}
impl Model {
    fn place(&mut self, p: Vec3, angle: f32) {
        self.origin = p;
        self.rot = Quat::from_rotation_z(angle);
    }
    fn face(&mut self, points: &[Vec3], rgb: Color) {
        let normal = self.rot
            * (points[1] - points[0])
                .cross(points[2] - points[0])
                .normalize_or_zero();
        let base = self.mesh.vertices.len() as u32;
        for &p in points {
            let p = self.origin + self.rot * p;
            let mut v = Vertex::pos(p.x, p.y, p.z);
            v.normal = normal.to_array();
            // Street geometry uses the white atlas. The first UV selects the procedural finish.
            v.uv[0] = if rgb == GLASS {
                1.
            } else if rgb == [0.48, 0.53, 0.52] || rgb == [0.094, 0.121, 0.15] {
                2.
            } else if rgb == [0.20, 0.36, 0.235] {
                3.
            } else {
                0.
            };
            v.color = [rgb[0], rgb[1], rgb[2], 1.];
            self.mesh.vertices.push(v);
        }
        for i in 2..points.len() as u32 {
            self.mesh.indices.extend([base, base + i - 1, base + i]);
        }
    }
    // Two rings let the same little foundry turn out roofs, tyres and desperately underfunded trees.
    fn solid(
        &mut self,
        p: [f32; 3],
        size: [f32; 3],
        color: Color,
        sides: usize,
        taper: f32,
        tilt: Quat,
    ) {
        let mut top = Vec::with_capacity(sides);
        let mut bottom = Vec::with_capacity(sides);
        for i in 0..sides {
            let a = (i as f32 + 0.5) * std::f32::consts::TAU / sides as f32;
            let r = if sides == 4 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                0.5
            };
            let xy = Vec3::new(a.cos() * size[0] * r, a.sin() * size[1] * r, 0.);
            let z = Vec3::Z * size[2] * 0.5;
            top.push(Vec3::from(p) + tilt * (xy * taper + z));
            bottom.push(Vec3::from(p) + tilt * (xy - z));
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            self.face(&[bottom[i], bottom[j], top[j], top[i]], color);
        }
        self.face(&top, color);
        bottom.reverse();
        self.face(&bottom, color);
    }
    fn block(&mut self, p: [f32; 3], size: [f32; 3], color: Color) {
        self.solid(p, size, color, 4, 1., Quat::IDENTITY);
    }
    fn limb(&mut self, start: Vec3, end: Vec3, width: f32, color: Color) {
        let axis = end - start;
        self.solid(
            ((start + end) * 0.5).to_array(),
            [width, width, axis.length() + 0.045],
            color,
            8,
            0.79,
            Quat::from_rotation_arc(Vec3::Z, axis.normalize()),
        );
    }
    fn walker(&mut self, stride: f32, shirt: Color) {
        let skin = if shirt == WHITE || shirt == RED {
            [0.43, 0.19, 0.096]
        } else {
            [0.85, 0.48, 0.26]
        };
        // A knee bends on the recovery step. The city finally approved a second joint.
        for side in [-1., 1.] {
            let swing = side * stride;
            let hip = Vec3::new(0., side * 0.105, 0.94);
            let knee = hip + Quat::from_rotation_y(-swing - 0.1) * Vec3::NEG_Z * 0.41;
            let ankle = knee
                + Quat::from_rotation_y(-swing + 0.1 + (-swing).max(0.) * 0.72) * Vec3::NEG_Z * 0.4;
            self.limb(hip, knee, 0.21, INK);
            self.limb(knee, ankle, 0.166, INK);
            self.solid(
                (ankle + Vec3::new(0.055, 0., 0.)).to_array(),
                [0.31, 0.18, 0.14],
                WHITE,
                8,
                0.83,
                Quat::IDENTITY,
            );
            let shoulder = Vec3::new(0., side * 0.27, 1.395);
            let elbow = shoulder + Quat::from_rotation_y(swing + 0.18) * Vec3::NEG_Z * 0.3;
            let wrist = elbow + Quat::from_rotation_y(swing - 0.47) * Vec3::NEG_Z * 0.27;
            self.limb(shoulder, elbow, 0.165, shirt);
            self.limb(elbow, wrist, 0.126, skin);
            self.solid(
                wrist.to_array(),
                [0.12, 0.11, 0.15],
                skin,
                7,
                0.96,
                Quat::IDENTITY,
            );
        }
        self.solid(
            [0., 0., 1.16],
            [0.34, 0.43, 0.61],
            shirt,
            8,
            1.22,
            Quat::IDENTITY,
        );
        self.solid(
            [-0.18, -0.11, 0.099],
            [1.02, 0.52, 0.016],
            [0.13, 0.155, 0.155],
            10,
            1.,
            Quat::IDENTITY,
        );
        self.block([-0.2, 0., 1.15], [0.14, 0.33, 0.42], STEEL);
        if shirt == GOLD || shirt == RED {
            self.block([0.16, 0., 1.78], [0.29, 0.31, 0.045], INK);
        }
        self.block([0.164, 0., 1.696], [0.055, 0.27, 0.061], INK);
        self.solid(
            [0., 0., 1.64],
            [0.32, 0.32, 0.37],
            skin,
            8,
            1.,
            Quat::IDENTITY,
        );
        self.solid(
            [0., 0., 1.84],
            [0.37, 0.37, 0.14],
            INK,
            8,
            0.8,
            Quat::IDENTITY,
        );
    }
}
fn xy(x: f32, y: f32) -> Vec3 {
    Vec3::new(x, y, 0.)
}
fn streets(t: &TrafficSystem) -> Result<Model> {
    let mut m = Model::default();
    let graph = t.network();
    let mut budget = 0;
    let mut trees = 0;
    for r in graph.roads() {
        let a = graph.position(r.from)?;
        let b = graph.position(r.to)?;
        let v = xy(b.x - a.x, b.y - a.y);
        let length = v.length();
        budget += length.ceil() as usize;
        ensure!(budget <= 5000, "native scene exceeds 5 km road budget");
        m.place(xy(a.x, a.y), v.y.atan2(v.x));
        let width = LANE_WIDTH * f32::from(r.lanes);
        let center = (width - LANE_WIDTH) * 0.5;
        m.block(
            [length / 2., center, -0.11],
            [length + 3.8, width, 0.22],
            [0.094, 0.121, 0.15],
        );
        if length > 5. {
            for side in [-1., 1.] {
                let edge = center + side * width * 0.5;
                m.block(
                    [length / 2., edge + side * 1.07, 0.02],
                    [length - 4., 2.12, 0.13],
                    [0.48, 0.53, 0.52],
                );
                m.block(
                    [length / 2., edge - side * 0.14, 0.014],
                    [length - 5., 0.075, 0.02],
                    WHITE,
                );
                m.pavement(length, edge, side);
                for i in (8..length as usize)
                    .step_by(10)
                    .take_while(|i| (*i as f32) < length - 7.)
                {
                    if side > 0. && v.x > 0. && v.y.abs() < 0.01 && i % 20 == 8 {
                        continue;
                    }
                    if trees >= 180 {
                        break;
                    }
                    trees += 1;
                    let x = i as f32;
                    let y = edge + side * 3.8;
                    m.solid(
                        [x, y, 0.96],
                        [0.33, 0.33, 2.],
                        [0.25, 0.14, 0.08],
                        7,
                        0.8,
                        Quat::IDENTITY,
                    );
                    m.canopy(x, y);
                }
            }
        }
        if length > 20. {
            // Paint the arrows before the city spends the entire road budget on cones.
            for lane in 0..r.lanes {
                let x = length - 12.;
                let y = f32::from(lane) * LANE_WIDTH;
                m.block([x - 0.48, y, 0.022], [1.65, 0.21, 0.02], WHITE);
                m.face(
                    &[
                        Vec3::new(x + 0.23, y - 0.53, 0.034),
                        Vec3::new(x + 1.36, y, 0.034),
                        Vec3::new(x + 0.23, y + 0.53, 0.034),
                    ],
                    WHITE,
                );
            }
        }
        if r.lanes == 2 {
            for i in (3..length as usize).step_by(6) {
                m.block([i as f32, center, 0.02], [2.7, 0.11, 0.02], WHITE);
            }
        }
    }
    ensure!(budget > 0, "traffic rendering needs at least one road");
    for (index, b) in t.buildings().iter().enumerate() {
        m.place(xy(b.x, b.y - 11.8), 0.);
        m.shop(index, b.height);
    }
    let bounds = m.mesh.aabb().unwrap();
    let center = Vec3::from(bounds.center());
    m.place(xy(center.x, center.y), 0.);
    m.block(
        [0., 0., -0.28],
        [
            bounds.max[0] - bounds.min[0] + 120.,
            bounds.max[1] - bounds.min[1] + 120.,
            0.5,
        ],
        [0.20, 0.36, 0.235],
    );
    for c in t.crossings() {
        let [a, b] = c.curbs;
        let v = xy(b.x - a.x, b.y - a.y);
        let dir = v.normalize();
        m.place(xy(a.x, a.y), dir.y.atan2(dir.x));
        for i in 0..((v.length() - 2.) / 0.65) as usize {
            m.block(
                [1.42 + i as f32 * 0.65, 0., 0.026],
                [0.36, 1.85, 0.023],
                WHITE,
            );
        }
        m.block(
            [v.length() / 2., -1.33, 0.025],
            [v.length() - 2.3, 0.25, 0.022],
            WHITE,
        );
    }
    Ok(m)
}
pub(super) struct Street {
    engine: Engine,
    base: Model,
    pub paused: bool,
    pub controls: [f32; 2],
    elapsed: f64,
    pub distance: f32,
    focus: usize,
}
impl Street {
    pub fn cycle(&mut self) {
        self.focus = (self.focus + 1) % (self.engine.traffic.drivers().count() + 1);
    }
    pub fn clear(&mut self) {
        self.engine.wanted.clear();
    }
    fn target(&self) -> Vec3 {
        let t = &self.engine.traffic;
        if self.focus == 0 && t.controlled_vehicle().is_some() {
            let p = self.engine.physics.vehicle.position;
            return xy(p.x, p.y);
        }
        if self.focus > 0 {
            let p = t.drivers().nth(self.focus - 1).unwrap().body.position;
            return xy(p.x, p.y);
        }
        if let Some(c) = t.crossings().next() {
            return xy(c.stop.x, c.stop.y);
        }
        if let Some(d) = t.drivers().next() {
            let p = d.body.position;
            return xy(p.x, p.y);
        }
        Vec3::from(self.base.mesh.aabb().unwrap().center())
    }
    fn mesh(&self) -> Mesh {
        let mut m = Model {
            mesh: self.base.mesh.clone(),
            ..Default::default()
        };
        let t = &self.engine.traffic;
        for d in t.drivers() {
            let p = d.body.position;
            m.place(xy(p.x, p.y), d.body.yaw - std::f32::consts::FRAC_PI_2);
            let police = t.pursuit().is_some_and(|team| team.units.contains(&d.id));
            let color = if police {
                INK
            } else {
                [BLUE, RED, WHITE, GOLD][usize::from(d.id) % 4]
            };
            m.car(
                color,
                police,
                t.simulation_ticks() % 40 < 20,
                d.braking || d.body.speed.abs() < 0.1,
                d.wheel_angle,
            );
        }
        for p in t.pedestrians() {
            m.place(xy(p.position.x, p.position.y), p.heading);
            m.walker(
                if matches!(
                    p.behavior,
                    openrage_runtime::Behavior::Resting | openrage_runtime::Behavior::Waiting
                ) {
                    0.
                } else {
                    p.stride.sin() * 0.52
                },
                [BLUE, WHITE, RED, GOLD, [0.18, 0.78, 0.46]][p.id as usize % 5],
            );
        }
        for c in t.crossings() {
            let [a, b] = c.curbs;
            let rot = (b.y - a.y).atan2(b.x - a.x);
            m.place(xy(a.x, a.y), rot);
            m.block([0., 0., 1.68], [0.13, 0.13, 3.36], STEEL);
            m.block([0., 0., 3.32], [0.56, 0.49, 1.56], INK);
            for (j, (light, color)) in [
                (Light::Red, RED),
                (Light::Amber, GOLD),
                (Light::Green, [0.04, 1., 0.21]),
            ]
            .into_iter()
            .enumerate()
            {
                let rgb = if light == c.light {
                    color.map(|x| x * 3.)
                } else {
                    [0.072, 0.087, 0.089]
                };
                m.solid(
                    [0., 0., 3.8 - j as f32 * 0.48],
                    [0.45, 0.45, 0.59],
                    rgb,
                    12,
                    1.,
                    Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                );
            }
            if let Some(p) = c.pedestrian {
                let pos = xy(p.x, p.y);
                m.place(
                    pos + xy(-rot.sin(), rot.cos()) * 0.63,
                    rot + if c.returning() {
                        std::f32::consts::PI
                    } else {
                        0.
                    },
                );
                m.walker(
                    if c.walk == Some(WalkState::Crossing) {
                        (t.simulation_ticks() as f32 * 0.17).sin() * 0.52
                    } else {
                        0.
                    },
                    GOLD,
                );
            }
        }
        m.mesh
    }
    pub fn draw(
        &mut self,
        r: &mut Renderer,
        dt: f32,
        yaw: f32,
        pitch: f32,
        distance: f32,
    ) -> Result<()> {
        if !self.paused {
            let tick = self.engine.traffic.simulation_ticks();
            self.elapsed += f64::from(dt) * 60.;
            while self.elapsed >= 1. {
                self.elapsed -= 1.;
                if self.engine.traffic.controlled_vehicle().is_some() {
                    let phys = &mut self.engine.physics;
                    phys.vehicle.on_ground = true;
                    phys.step_vehicle(self.controls[0], self.controls[1], 1. / 60., &[]);
                }
                self.engine.tick_gameplay(1. / 60.);
            }
            if self.engine.traffic.simulation_ticks() != tick {
                r.upload_mesh(&self.mesh())?;
            }
        }
        r.camera
            .follow_character_z_up(self.target(), yaw, pitch, distance);
        Ok(())
    }
}
pub(super) fn run(path: &Path, args: &super::Args) -> Result<()> {
    let mut json = String::new();
    std::fs::File::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .take(1048577)
        .read_to_string(&mut json)?;
    ensure!(
        args.distance.is_none_or(|d| d.is_finite() && d > 0.),
        "camera distance must be finite and positive"
    );
    let mut engine = Engine::new(Default::default());
    engine.traffic = TrafficSystem::from_json(&json)?;
    if args.drive {
        engine.drive_patrol_target()?;
    }
    if let Some(level) = args.wanted {
        ensure!(
            engine.traffic.has_patrol(),
            "--wanted requires a wanted_patrol roster"
        );
        engine
            .wanted
            .report(level, false, PoliceService::Patrol)
            .map_err(anyhow::Error::msg)?;
    }
    let seconds = args.animation_time.unwrap_or(0.);
    ensure!(
        (0.0..=60.).contains(&seconds),
        "traffic time must be 0 to 60 seconds"
    );
    let base = streets(&engine.traffic)?;
    for _ in 0..(seconds * 60.).round() as u32 {
        engine.tick_gameplay(1. / 60.);
    }
    let street = Street {
        engine,
        base,
        focus: 0,
        paused: false,
        controls: [0.; 2],
        elapsed: 0.,
        distance: args.distance.unwrap_or(31.).clamp(1.5, 40.),
    };
    let mut texture = TextureImage::checker("street", 1);
    texture.data.fill(255);
    texture.mips[0].fill(255);
    let scene = FixtureScene {
        name: "street".into(),
        mesh: street.mesh(),
        textures: vec![texture],
        materials: vec![],
        orkb_ids: vec!["sys.road-traffic".into()],
    };
    if let Some(out) = &args.headless_png {
        ensure!(
            (1..=4096).contains(&args.width) && (1..=4096).contains(&args.height),
            "image dimensions must be 1 to 4096"
        );
        let mut renderer = Renderer::headless_street()?;
        renderer.set_light_direction([0.85, 0.48, -0.56]);
        renderer.load_scene(&scene)?;
        renderer
            .camera
            .follow_character_z_up(street.target(), -0.5, 0.72, street.distance);
        let rgba = renderer.render_to_rgba(args.width, args.height)?;
        image::save_buffer(out, &rgba, args.width, args.height, image::ColorType::Rgba8)?;
        println!(
            "traffic tick={} wanted={} pursuing={} wrote {}",
            street.engine.traffic.simulation_ticks(),
            street.engine.wanted.level(),
            street.engine.traffic.pursuit().is_some(),
            out.display()
        );
        Ok(())
    } else {
        super::character_play::run_window(scene, Default::default(), vec![], Some(street))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversing_sun_direction_moves_the_cast_shadow() {
        let Ok(mut r) = Renderer::headless_street() else {
            return;
        };
        let mut m = Model::default();
        m.block([0., 0., -0.2], [30., 30., 0.4], WHITE);
        m.block([0., 0., 1.5], [1., 1., 3.], WHITE);
        r.upload_mesh(&m.mesh).unwrap();
        r.bind_texture(&TextureImage::checker("test", 1)).unwrap();
        r.camera.follow_character_z_up(Vec3::ZERO, 0., 1.3, 11.);
        r.set_light_direction([1., 0., -1.]);
        let a = r.render_to_rgba(192, 128).unwrap();
        r.set_light_direction([-1., 0., -1.]);
        let b = r.render_to_rgba(192, 128).unwrap();
        let mut changes = [0; 2];
        for (i, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
            let x = i % 192;
            if x < 85 && p[0] > q[0].saturating_add(30) {
                changes[0] += 1;
            }
            if x > 107 && q[0] > p[0].saturating_add(30) {
                changes[1] += 1;
            }
        }
        assert!(changes.iter().all(|&n| n > 30), "{changes:?}");
    }
    #[test]
    fn street_mesh_follows_dispatch_clear_and_camera_switches() {
        let mut engine = Engine::new(Default::default());
        engine.traffic = TrafficSystem::from_json(include_str!(
            "../../../tests/fixtures/world/traffic_city.json"
        ))
        .unwrap();
        let base = streets(&engine.traffic).unwrap();
        let mut street = Street {
            engine,
            base,
            focus: 0,
            paused: false,
            controls: [0.; 2],
            elapsed: 0.,
            distance: 31.,
        };
        let first = street.mesh();
        first.assert_not_simple_geometry();
        let center = street.target();
        street.cycle();
        assert_ne!(street.target(), center);
        street
            .engine
            .wanted
            .report(3, false, PoliceService::Patrol)
            .unwrap();
        for _ in 0..300 {
            street.engine.tick_gameplay(1. / 60.);
        }
        let pursuit = street.mesh();
        assert!(pursuit.vertices.len() > first.vertices.len());
        assert!(
            pursuit
                .vertices
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()))
        );
        assert!(
            pursuit
                .indices
                .iter()
                .all(|&i| (i as usize) < pursuit.vertices.len())
        );
        street.clear();
        street.engine.tick_gameplay(1. / 60.);
        assert_eq!(street.mesh().vertices.len(), first.vertices.len());
    }
}
