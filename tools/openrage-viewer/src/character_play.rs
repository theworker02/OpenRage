// The actor has one job and several hundred ways to bend it wrong.
//! Windowed / headless character play — ORKB `beh.aabb-character-controller`.

use anyhow::{Context, Result};
use glam::Vec3 as GVec3;
use openrage_math::Vec3 as OrVec3;
use openrage_physics::{CharacterBody, ControlMode, PhysicsSystem, VehicleBody};
use openrage_render::{OverlayVertex, Renderer};
use openrage_world::YbnDocument;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const CHAR_COLOR: [f32; 4] = [1.0, 0.55, 0.1, 1.0];
const VEH_COLOR: [f32; 4] = [0.35, 0.9, 0.35, 1.0];
const AABB_COLOR: [f32; 4] = [0.15, 0.95, 1.0, 1.0];

pub fn character_overlay(body: &CharacterBody) -> Vec<OverlayVertex> {
    let feet = [
        body.position.x,
        body.position.y,
        body.position.z + body.radius,
    ];
    let head = [
        body.position.x,
        body.position.y,
        body.position.z + body.height,
    ];
    let mut v = vec![
        OverlayVertex {
            position: feet,
            color: CHAR_COLOR,
        },
        OverlayVertex {
            position: head,
            color: CHAR_COLOR,
        },
    ];
    let s = body.radius;
    let p = body.position;
    for (dx, dy) in [(s, 0.0), (0.0, s)] {
        v.push(OverlayVertex {
            position: [p.x - dx, p.y - dy, p.z + 0.02],
            color: CHAR_COLOR,
        });
        v.push(OverlayVertex {
            position: [p.x + dx, p.y + dy, p.z + 0.02],
            color: CHAR_COLOR,
        });
    }
    v
}

pub fn collision_overlay(edges: &[([f32; 3], [f32; 3])]) -> Vec<OverlayVertex> {
    let mut v = Vec::with_capacity(edges.len() * 2);
    for (a, b) in edges {
        v.push(OverlayVertex {
            position: *a,
            color: AABB_COLOR,
        });
        v.push(OverlayVertex {
            position: *b,
            color: AABB_COLOR,
        });
    }
    v
}

pub fn vehicle_overlay(body: &VehicleBody) -> Vec<OverlayVertex> {
    let a = body.world_aabb();
    let edges = a.wireframe_edges();
    let mut v = Vec::with_capacity(edges.len() * 2 + 2);
    for (p0, p1) in edges {
        v.push(OverlayVertex {
            position: p0,
            color: VEH_COLOR,
        });
        v.push(OverlayVertex {
            position: p1,
            color: VEH_COLOR,
        });
    }
    // Forward marker.
    let f = body.forward_xy();
    let nose = [
        body.position.x + f.x * (body.half_extents.y + 0.3),
        body.position.y + f.y * (body.half_extents.y + 0.3),
        body.position.z,
    ];
    v.push(OverlayVertex {
        position: [body.position.x, body.position.y, body.position.z],
        color: VEH_COLOR,
    });
    v.push(OverlayVertex {
        position: nose,
        color: VEH_COLOR,
    });
    v
}

fn sync_follow_cam(renderer: &mut Renderer, eye: GVec3, yaw: f32, pitch: f32, dist: f32) {
    renderer.camera.follow_character_z_up(eye, yaw, pitch, dist);
}

fn follow_eye_character(body: &CharacterBody) -> GVec3 {
    GVec3::new(
        body.position.x,
        body.position.y,
        body.position.z + body.eye_height(),
    )
}

fn follow_eye_vehicle(body: &VehicleBody) -> GVec3 {
    GVec3::new(
        body.position.x,
        body.position.y,
        body.position.z + body.half_extents.z + 0.6,
    )
}

fn wish_from_keys(
    renderer: &Renderer,
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
) -> OrVec3 {
    let f = renderer.camera.wish_forward_xy();
    let r = renderer.camera.wish_right_xy();
    let mut w = GVec3::ZERO;
    if forward {
        w += f;
    }
    if back {
        w -= f;
    }
    if right {
        w += r;
    }
    if left {
        w -= r;
    }
    OrVec3::new(w.x, w.y, 0.0)
}

/// Headless: step character with a fixed wish, follow-cam, write PNG.
pub fn run_character_headless(
    mut renderer: Renderer,
    mut phys: PhysicsSystem,
    bounds_overlay: Vec<OverlayVertex>,
    width: u32,
    height: u32,
    out: &Path,
    frames: u32,
) -> Result<()> {
    phys.character.position = OrVec3::new(-1.0, 2.0, 0.5);
    let mut yaw = 0.0f32;
    let pitch = 0.35f32;
    let dist = 4.5f32;
    let dt = 1.0 / 60.0;
    phys.vehicle.position = OrVec3::new(-2.5, -1.5, 0.45);
    for _ in 0..frames {
        phys.step_character(OrVec3::new(1.0, 0.0, 0.0), false, dt, &[]);
        sync_follow_cam(
            &mut renderer,
            follow_eye_character(&phys.character),
            yaw,
            pitch,
            dist,
        );
        yaw += 0.002;
        let mut overlay = bounds_overlay.clone();
        overlay.extend(vehicle_overlay(&phys.vehicle));
        overlay.extend(character_overlay(&phys.character));
        renderer.set_overlay_lines(&overlay)?;
    }
    let rgba = renderer.render_to_rgba(width, height)?;
    image::save_buffer(out, &rgba, width, height, image::ColorType::Rgba8)?;
    println!(
        "character headless: pos=({:.2},{:.2},{:.2}) ground={} wrote {} (ORKB beh.aabb-character-controller)",
        phys.character.position.x,
        phys.character.position.y,
        phys.character.position.z,
        phys.character.on_ground,
        out.display()
    );
    Ok(())
}

#[derive(Default)]
struct Keys {
    w: bool,
    a: bool,
    s: bool,
    d: bool,
}

struct PlayState {
    traffic: Option<super::street_view::Street>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    phys: PhysicsSystem,
    bounds_overlay: Vec<OverlayVertex>,
    scene: openrage_assets::FixtureScene,
    keys: Keys,
    yaw: f32,
    pitch: f32,
    distance: f32,
    mouse_look: bool,
    last_frame: Instant,
    jump_queued: bool,
    booted: bool,
}

impl PlayState {
    fn rebuild_overlay(&mut self) -> Result<()> {
        let Some(renderer) = self.renderer.as_mut() else {
            return Ok(());
        };
        let mut overlay = self.bounds_overlay.clone();
        overlay.extend(vehicle_overlay(&self.phys.vehicle));
        if self.phys.mode == ControlMode::OnFoot {
            overlay.extend(character_overlay(&self.phys.character));
        }
        renderer.set_overlay_lines(&overlay)?;
        Ok(())
    }

    fn step_and_draw(&mut self) -> Result<()> {
        let dt = self.last_frame.elapsed().as_secs_f32().clamp(0.0, 0.05);
        self.last_frame = Instant::now();

        if let Some(street) = &mut self.traffic {
            street.controls = [
                (self.keys.w as i8 - self.keys.s as i8) as f32,
                (self.keys.a as i8 - self.keys.d as i8) as f32,
            ];
            street.draw(
                self.renderer.as_mut().unwrap(),
                dt,
                self.yaw,
                self.pitch,
                self.distance,
            )?;
        } else {
            match self.phys.mode {
                ControlMode::OnFoot => {
                    let wish = {
                        let r = self.renderer.as_ref().unwrap();
                        wish_from_keys(r, self.keys.w, self.keys.s, self.keys.a, self.keys.d)
                    };
                    let jump = self.jump_queued;
                    self.jump_queued = false;
                    self.phys.step_character(wish, jump, dt, &[]);
                    let r = self.renderer.as_mut().unwrap();
                    sync_follow_cam(
                        r,
                        follow_eye_character(&self.phys.character),
                        self.yaw,
                        self.pitch,
                        self.distance,
                    );
                }
                ControlMode::Driving => {
                    let throttle = if self.keys.w {
                        1.0
                    } else if self.keys.s {
                        -1.0
                    } else {
                        0.0
                    };
                    let steer = if self.keys.a {
                        -1.0
                    } else if self.keys.d {
                        1.0
                    } else {
                        0.0
                    };
                    self.jump_queued = false;
                    self.phys.step_vehicle(throttle, steer, dt, &[]);
                    // Camera yaw tracks vehicle heading while driving (mouse still offsets).
                    let cam_yaw = self.phys.vehicle.yaw + self.yaw;
                    let r = self.renderer.as_mut().unwrap();
                    sync_follow_cam(
                        r,
                        follow_eye_vehicle(&self.phys.vehicle),
                        cam_yaw,
                        self.pitch,
                        self.distance.max(5.0),
                    );
                }
            }
            self.rebuild_overlay()?;
        }

        let window = self.window.as_ref().unwrap();
        let surface = self.surface.as_ref().unwrap();
        let config = self.config.as_ref().unwrap();
        let renderer = self.renderer.as_mut().unwrap();
        let frame = surface.get_current_texture().context("surface texture")?;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        renderer.draw_frame(&view, config.width, config.height)?;
        frame.present();
        window.request_redraw();
        Ok(())
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if let (Some(surface), Some(config), Some(renderer)) = (
            self.surface.as_ref(),
            self.config.as_mut(),
            self.renderer.as_ref(),
        ) {
            config.width = width;
            config.height = height;
            surface.configure(renderer.device(), config);
        }
    }
}

impl ApplicationHandler for PlayState {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.booted {
            return;
        }
        self.booted = true;

        let attrs = Window::default_attributes()
            .with_title("OpenRage — WASD / RMB look / Space jump / F enter-exit vehicle / Esc quit")
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("openrage-window"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .expect("device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let mut renderer = if self.traffic.is_some() {
            Renderer::street(device, queue, format)
        } else {
            Renderer::from_device(device, queue, format)
        }
        .expect("renderer");
        renderer.load_scene(&self.scene).expect("load scene");
        if self.traffic.is_some() {
            renderer.set_light_direction([0.85, 0.48, -0.56]);
            window.set_title("OpenRage | Traffic (--drive WASD) | Space pause | Tab camera | C clear wanted | RMB orbit | Scroll zoom");
        } else {
            let mut overlay = self.bounds_overlay.clone();
            overlay.extend(vehicle_overlay(&self.phys.vehicle));
            overlay.extend(character_overlay(&self.phys.character));
            renderer.set_overlay_lines(&overlay).expect("overlay");
            sync_follow_cam(
                &mut renderer,
                follow_eye_character(&self.phys.character),
                self.yaw,
                self.pitch,
                self.distance,
            );
        }
        self.window = Some(window.clone());
        self.renderer = Some(renderer);
        self.surface.replace(surface);
        self.config = Some(config);
        window.request_redraw();
        if self.traffic.is_some() {
            return;
        }
        println!(
            "play: WASD move/drive, RMB look, Space jump, F enter/exit vehicle, scroll zoom, Esc quit"
        );
        println!(
            "ORKB: beh.aabb-character-controller, beh.aabb-vehicle-controller, fmt.ybn.foundation, sys.render"
        );
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Focused(false) => self.keys = Keys::default(),
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.step_and_draw() {
                    eprintln!("frame error: {e:#}");
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat: false,
                        ..
                    },
                ..
            } => {
                let down = state == ElementState::Pressed;
                if let Some(street) = &mut self.traffic {
                    match code {
                        KeyCode::KeyW => self.keys.w = down,
                        KeyCode::KeyS => self.keys.s = down,
                        KeyCode::KeyA => self.keys.a = down,
                        KeyCode::KeyD => self.keys.d = down,
                        _ => {}
                    }
                    if down {
                        match code {
                            KeyCode::Space => street.paused = !street.paused,
                            KeyCode::Tab => street.cycle(),
                            KeyCode::KeyC => street.clear(),
                            KeyCode::Escape => event_loop.exit(),
                            _ => {}
                        }
                    }
                    return;
                }
                match code {
                    KeyCode::KeyW => self.keys.w = down,
                    KeyCode::KeyA => self.keys.a = down,
                    KeyCode::KeyS => self.keys.s = down,
                    KeyCode::KeyD => self.keys.d = down,
                    KeyCode::Space if down => self.jump_queued = true,
                    KeyCode::KeyF if down => {
                        if self.phys.toggle_vehicle() {
                            self.yaw = 0.0;
                            println!("control mode: {:?}", self.phys.mode);
                        }
                    }
                    KeyCode::Escape if down => event_loop.exit(),
                    _ => {}
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                self.mouse_look = true;
                if let Some(w) = &self.window {
                    let _ = w.set_cursor_grab(winit::window::CursorGrabMode::Confined);
                    w.set_cursor_visible(false);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Right,
                ..
            } => {
                self.mouse_look = false;
                if let Some(w) = &self.window {
                    let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
                    w.set_cursor_visible(true);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 * 0.01,
                };
                self.distance = (self.distance * (1.0 - dy * 0.1))
                    .clamp(1.5, if self.traffic.is_some() { 40. } else { 20. });
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if !self.mouse_look {
            return;
        }
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            self.yaw += dx as f32 * 0.005;
            self.pitch = (self.pitch - dy as f32 * 0.005).clamp(-1.2, 1.2);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

/// Interactive window: WASD wish, Space jump, RMB look, scroll zoom.
pub fn run_character_windowed(
    scene: openrage_assets::FixtureScene,
    mut phys: PhysicsSystem,
    bounds_overlay: Vec<OverlayVertex>,
) -> Result<()> {
    phys.character.position = OrVec3::new(-1.0, 2.0, 0.5);
    phys.vehicle.position = OrVec3::new(-2.5, -1.5, 0.45);
    run_window(scene, phys, bounds_overlay, None)
}
pub(super) fn run_window(
    scene: openrage_assets::FixtureScene,
    phys: PhysicsSystem,
    bounds_overlay: Vec<OverlayVertex>,
    traffic: Option<super::street_view::Street>,
) -> Result<()> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = PlayState {
        window: None,
        renderer: None,
        surface: None,
        config: None,
        phys,
        bounds_overlay,
        scene,
        keys: Keys::default(),
        yaw: if traffic.is_some() { -0.5 } else { 0. },
        pitch: if traffic.is_some() { 0.72 } else { 0.35 },
        distance: traffic.as_ref().map_or(4.5, |street| street.distance),
        traffic,
        mouse_look: false,
        last_frame: Instant::now(),
        jump_queued: false,
        booted: false,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

pub fn load_physics_bounds(path: &Path) -> Result<(PhysicsSystem, Vec<OverlayVertex>)> {
    let doc = YbnDocument::from_path(path)
        .with_context(|| format!("loading collision fixture {}", path.display()))?;
    let mut phys = PhysicsSystem::default();
    phys.load_ybn_fixture(doc);
    let edges = phys.debug_aabb_edges();
    Ok((phys, collision_overlay(&edges)))
}
