// Every getaway deserves a flattering angle for the evening news.
//! Original idle/cinematic camera director.
//!
//! This is a policy/state module. Rendering, HUD drawing, collision queries, and
//! road following remain host responsibilities behind explicit outputs and traits.

use crate::host::InputSnapshot;
use openrage_core::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CinematicState {
    Gameplay,
    IdleCinematic,
    ManualCinematic,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    Wide,
    LowTrack,
    OverShoulder,
    HighDrift,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicContext {
    pub player_alive: bool,
    pub in_combat: bool,
    pub menu_open: bool,
    pub cutscene_active: bool,
    pub on_path: bool,
}
impl Default for CinematicContext {
    fn default() -> Self {
        Self {
            player_alive: true,
            in_combat: false,
            menu_open: false,
            cutscene_active: false,
            on_path: false,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicTarget {
    pub anchor: Vec3,
    pub velocity: Vec3,
    pub forward: Vec3,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraShot {
    pub kind: ShotKind,
    pub eye: Vec3,
    pub target: Vec3,
    pub duration: f32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoCruiseIntent {
    pub desired_heading: Vec3,
    pub speed_scale: f32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicFrame {
    pub state: CinematicState,
    pub blend: f32,
    pub hud_opacity: f32,
    pub letterbox: f32,
    pub shot: Option<CameraShot>,
    pub auto_cruise: Option<AutoCruiseIntent>,
}

pub trait CinematicCollisionProbe {
    /// Return the nearest unobstructed point from `from` toward `to`.
    fn sweep_camera(&self, from: Vec3, to: Vec3, radius: f32) -> Vec3;
    fn has_line_of_sight(&self, from: Vec3, to: Vec3) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicConfig {
    pub idle_seconds: f32,
    pub input_deadzone: f32,
    pub enter_seconds: f32,
    pub exit_seconds: f32,
    pub manual_steer_cancel: f32,
}
impl Default for CinematicConfig {
    fn default() -> Self {
        Self {
            idle_seconds: 30.0,
            input_deadzone: 0.15,
            enter_seconds: 0.4,
            exit_seconds: 0.2,
            manual_steer_cancel: 0.2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CinematicDirector {
    pub config: CinematicConfig,
    pub state: CinematicState,
    pub idle_seconds: f32,
    blend: f32,
    shot_elapsed: f32,
    last_shot: Option<ShotKind>,
    current_shot: Option<CameraShot>,
}
impl Default for CinematicDirector {
    fn default() -> Self {
        Self::new(CinematicConfig::default())
    }
}
impl CinematicDirector {
    pub fn new(config: CinematicConfig) -> Self {
        Self {
            config,
            state: CinematicState::Gameplay,
            idle_seconds: 0.0,
            blend: 0.0,
            shot_elapsed: 0.0,
            last_shot: None,
            current_shot: None,
        }
    }
    pub fn request_manual(&mut self, context: CinematicContext) -> bool {
        if eligible(context) {
            self.state = CinematicState::ManualCinematic;
            true
        } else {
            false
        }
    }
    pub fn cancel(&mut self) {
        self.state = CinematicState::Gameplay;
        self.current_shot = None;
        self.shot_elapsed = 0.0;
    }
    pub fn tick<P: CinematicCollisionProbe>(
        &mut self,
        dt: f32,
        input: InputSnapshot,
        context: CinematicContext,
        target: CinematicTarget,
        probe: &P,
    ) -> CinematicFrame {
        let dt = finite(dt).min(0.25);
        let active = input_active(input, self.config.input_deadzone);
        if active || !eligible(context) {
            self.idle_seconds = 0.0;
            if self.state != CinematicState::Gameplay {
                self.cancel();
            }
        } else {
            self.idle_seconds += dt;
            if self.state == CinematicState::Gameplay
                && self.idle_seconds >= self.config.idle_seconds
            {
                self.state = CinematicState::IdleCinematic;
            }
        }
        if self.state != CinematicState::Gameplay {
            self.shot_elapsed += dt;
            // A moving actor or a newly obstructed view invalidates a cached eye.
            let refreshed = self
                .current_shot
                .filter(|s| self.shot_elapsed < s.duration)
                .and_then(|s| checked_shot(s.kind, target, probe));
            self.current_shot = refreshed.or_else(|| {
                self.shot_elapsed = 0.0;
                self.pick_shot(target, probe)
            });
            if self.current_shot.is_none() {
                self.cancel();
                self.idle_seconds = 0.0;
                self.last_shot = None;
                self.blend = 0.0;
            }
        }
        if self.state == CinematicState::Gameplay {
            self.blend = (self.blend - dt / self.config.exit_seconds.max(0.01)).max(0.0);
        } else {
            self.blend = (self.blend + dt / self.config.enter_seconds.max(0.01)).min(1.0);
        }
        let auto_cruise = (self.state == CinematicState::ManualCinematic
            && context.on_path
            && input.move_y.abs() <= self.config.manual_steer_cancel)
            .then(|| AutoCruiseIntent {
                desired_heading: normalized_or(target.forward, Vec3::new(0.0, 1.0, 0.0)),
                speed_scale: 1.0,
            });
        CinematicFrame {
            state: self.state,
            blend: self.blend,
            hud_opacity: 1.0 - self.blend,
            letterbox: self.blend,
            shot: self.current_shot,
            auto_cruise,
        }
    }
    fn pick_shot<P: CinematicCollisionProbe>(
        &mut self,
        target: CinematicTarget,
        probe: &P,
    ) -> Option<CameraShot> {
        let kinds = [
            ShotKind::Wide,
            ShotKind::LowTrack,
            ShotKind::OverShoulder,
            ShotKind::HighDrift,
        ];
        for kind in kinds {
            if Some(kind) == self.last_shot {
                continue;
            }
            if let Some(selected) = checked_shot(kind, target, probe) {
                self.last_shot = Some(kind);
                return Some(selected);
            }
        }
        None
    }
}
fn checked_shot<P: CinematicCollisionProbe>(
    kind: ShotKind,
    target: CinematicTarget,
    probe: &P,
) -> Option<CameraShot> {
    let candidate = shot(kind, target);
    let eye = probe.sweep_camera(target.anchor, candidate.eye, 0.35);
    let a = target.anchor;
    let distance = (eye.x - a.x).hypot(eye.y - a.y).hypot(eye.z - a.z);
    (distance.is_finite() && distance >= 0.35 && probe.has_line_of_sight(eye, a))
        .then_some(CameraShot { eye, ..candidate })
}

fn eligible(context: CinematicContext) -> bool {
    context.player_alive && !context.in_combat && !context.menu_open && !context.cutscene_active
}
fn input_active(input: InputSnapshot, deadzone: f32) -> bool {
    input.action_primary
        || input.action_secondary
        || [input.move_x, input.move_y, input.look_x, input.look_y]
            .iter()
            .any(|value| value.is_finite() && value.abs() > deadzone)
}
fn shot(kind: ShotKind, target: CinematicTarget) -> CameraShot {
    let forward = normalized_or(target.forward, Vec3::new(0.0, 1.0, 0.0));
    let right = Vec3::new(forward.y, -forward.x, 0.0);
    let eye = match kind {
        ShotKind::Wide => add(
            target.anchor,
            add(scale(right, 9.0), Vec3::new(0.0, 0.0, 4.0)),
        ),
        ShotKind::LowTrack => add(
            target.anchor,
            add(scale(right, 4.0), Vec3::new(0.0, 0.0, 0.65)),
        ),
        ShotKind::OverShoulder => add(
            target.anchor,
            add(scale(forward, -5.0), Vec3::new(0.0, 0.0, 2.0)),
        ),
        ShotKind::HighDrift => add(
            target.anchor,
            add(scale(forward, -8.0), Vec3::new(0.0, 0.0, 12.0)),
        ),
    };
    CameraShot {
        kind,
        eye,
        target: target.anchor,
        duration: match kind {
            ShotKind::Wide => 6.0,
            ShotKind::LowTrack => 4.0,
            ShotKind::OverShoulder => 5.0,
            ShotKind::HighDrift => 8.0,
        },
    }
}
fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}
fn scale(a: Vec3, s: f32) -> Vec3 {
    Vec3::new(a.x * s, a.y * s, a.z * s)
}
fn normalized_or(value: Vec3, fallback: Vec3) -> Vec3 {
    let length = (value.x * value.x + value.y * value.y + value.z * value.z).sqrt();
    if length.is_finite() && length > 0.0001 {
        scale(value, 1.0 / length)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Clear;
    impl CinematicCollisionProbe for Clear {
        fn sweep_camera(&self, _: Vec3, to: Vec3, _: f32) -> Vec3 {
            to
        }
        fn has_line_of_sight(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
    }
    fn target() -> CinematicTarget {
        CinematicTarget {
            anchor: Vec3::ZERO,
            velocity: Vec3::ZERO,
            forward: Vec3::new(0.0, 1.0, 0.0),
        }
    }
    #[test]
    fn idle_enters_cinematic_and_hides_hud() {
        let mut d = CinematicDirector::new(CinematicConfig {
            idle_seconds: 1.0,
            ..Default::default()
        });
        let mut frame = d.tick(
            0.25,
            InputSnapshot::default(),
            CinematicContext::default(),
            target(),
            &Clear,
        );
        for _ in 0..4 {
            frame = d.tick(
                0.25,
                InputSnapshot::default(),
                CinematicContext::default(),
                target(),
                &Clear,
            );
        }
        assert_eq!(frame.state, CinematicState::IdleCinematic);
        assert!(frame.letterbox > 0.0);
        assert!(frame.shot.is_some());
    }
    #[test]
    fn input_exits_immediately() {
        let mut d = CinematicDirector::default();
        d.request_manual(CinematicContext::default());
        let frame = d.tick(
            0.016,
            InputSnapshot {
                move_x: 1.0,
                ..Default::default()
            },
            CinematicContext::default(),
            target(),
            &Clear,
        );
        assert_eq!(frame.state, CinematicState::Gameplay);
        assert!(frame.auto_cruise.is_none());
    }
    #[test]
    fn shots_do_not_repeat_on_cut() {
        let mut d = CinematicDirector::default();
        d.request_manual(CinematicContext::default());
        let a = d
            .tick(
                0.1,
                InputSnapshot::default(),
                CinematicContext::default(),
                target(),
                &Clear,
            )
            .shot
            .unwrap();
        d.shot_elapsed = 100.0;
        let b = d
            .tick(
                0.1,
                InputSnapshot::default(),
                CinematicContext::default(),
                target(),
                &Clear,
            )
            .shot
            .unwrap();
        assert_ne!(a.kind, b.kind);
    }

    #[test]
    fn follows_actor_and_restores_gameplay_when_trapped() {
        struct Trapped;
        impl CinematicCollisionProbe for Trapped {
            fn sweep_camera(&self, from: Vec3, _: Vec3, _: f32) -> Vec3 {
                from
            }
            fn has_line_of_sight(&self, _: Vec3, _: Vec3) -> bool {
                true
            }
        }
        let mut d = CinematicDirector::default();
        let c = CinematicContext {
            on_path: true,
            ..Default::default()
        };
        d.request_manual(c);
        let mut actor = target();
        let first = d
            .tick(0.1, Default::default(), c, actor, &Clear)
            .shot
            .unwrap();
        actor.anchor.x += 3.;
        let next = d
            .tick(0.1, Default::default(), c, actor, &Clear)
            .shot
            .unwrap();
        assert_eq!(next.target, actor.anchor);
        assert_eq!(next.eye.x, first.eye.x + 3.);
        let frame = d.tick(0.1, Default::default(), c, actor, &Trapped);
        assert_eq!(frame.state, CinematicState::Gameplay);
        assert_eq!(frame.hud_opacity, 1.);
        assert!(frame.shot.is_none() && frame.auto_cruise.is_none());
    }
}
