// The engine is screaming. Apparently that is a feature above 6000 RPM.
//! Original telemetry-driven vehicle and creature audio controls.
//!
//! These types turn simulation/animation inputs into deterministic playback commands
//! for a future backend. They do not decode AWC/REL/dat metadata or emulate audEngine.

use crate::{EngineInput, EngineLoopMix, EngineLoopProfile, clamp_gain, smoothstep};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMaterial {
    Asphalt,
    Gravel,
    Dirt,
    Metal,
    Wood,
    Mud,
    Water,
    Unknown,
}

impl SurfaceMaterial {
    pub fn key(self) -> &'static str {
        match self {
            Self::Asphalt => "asphalt",
            Self::Gravel => "gravel",
            Self::Dirt => "dirt",
            Self::Metal => "metal",
            Self::Wood => "wood",
            Self::Mud => "mud",
            Self::Water => "water",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleTelemetry {
    pub rpm: f32,
    pub throttle: f32,
    pub engine_load: f32,
    pub turbo_boost: f32,
    /// Normalized combined lateral/longitudinal wheel slip.
    pub wheel_slip: f32,
    pub tire_surface: SurfaceMaterial,
    /// 0 exterior listener, 1 enclosed/interior listener.
    pub listener_enclosure: f32,
    /// 0 clear path, 1 fully occluded path.
    pub occlusion: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleAudioFrame {
    pub engine: EngineLoopMix,
    pub intake_gain: f32,
    pub exhaust_gain: f32,
    pub on_throttle_gain: f32,
    pub off_throttle_gain: f32,
    pub tire_skid_gain: f32,
    pub tire_surface: SurfaceMaterial,
    pub low_pass_hz: f32,
    pub occlusion_gain: f32,
}

/// OpenRage-authored tuning values for transforming telemetry into control signals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleAudioProfile {
    pub engine: EngineLoopProfile,
    pub skid_start: f32,
    pub exterior_low_pass_hz: f32,
    pub enclosed_low_pass_hz: f32,
}

impl VehicleAudioProfile {
    pub fn new(engine: EngineLoopProfile) -> Self {
        Self {
            engine,
            skid_start: 0.15,
            exterior_low_pass_hz: 20_000.0,
            enclosed_low_pass_hz: 1_600.0,
        }
    }

    pub fn mix(&self, telemetry: VehicleTelemetry) -> VehicleAudioFrame {
        let throttle = clamp_gain(telemetry.throttle);
        let load = clamp_gain(telemetry.engine_load);
        let boost = clamp_gain(telemetry.turbo_boost);
        let listener_filter =
            clamp_gain(telemetry.listener_enclosure).max(clamp_gain(telemetry.occlusion));
        let on_throttle_gain = throttle * (0.4 + load * 0.6);
        let off_throttle_gain = (1.0 - throttle) * (0.35 + load * 0.35);
        let engine = self.engine.mix(EngineInput {
            rpm: telemetry.rpm,
            throttle,
        });

        VehicleAudioFrame {
            engine,
            intake_gain: clamp_gain(on_throttle_gain * (0.55 + boost * 0.45)),
            exhaust_gain: clamp_gain(0.2 + load * 0.55 + off_throttle_gain * 0.25),
            on_throttle_gain,
            off_throttle_gain,
            tire_skid_gain: smoothstep(
                self.skid_start.clamp(0.0, 0.99),
                1.0,
                clamp_gain(telemetry.wheel_slip),
            ),
            tire_surface: telemetry.tire_surface,
            low_pass_hz: self.exterior_low_pass_hz
                + (self.enclosed_low_pass_hz - self.exterior_low_pass_hz) * listener_filter,
            occlusion_gain: 1.0 - clamp_gain(telemetry.occlusion) * 0.65,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatureGait {
    Walk,
    Trot,
    Canter,
    Gallop,
}

impl CreatureGait {
    fn key(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Trot => "trot",
            Self::Canter => "canter",
            Self::Gallop => "gallop",
        }
    }
}

/// An authored animation-event input. The animation system owns event timing; audio
/// only makes a deterministic source-choice request from that event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceContactEvent {
    pub event_id: u64,
    pub gait: CreatureGait,
    pub surface: SurfaceMaterial,
    pub speed: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoleyCommand {
    pub source_group: String,
    pub variant_index: usize,
    pub gain: f32,
    pub pitch: f32,
}

/// Selects an application-owned foley variation without nondeterministic RNG.
pub fn select_surface_contact(event: SurfaceContactEvent, variants: usize) -> Option<FoleyCommand> {
    if variants == 0 {
        return None;
    }
    let speed = if event.speed.is_finite() {
        event.speed.max(0.0)
    } else {
        0.0
    };
    let seed = mix_seed(event.event_id ^ (event.surface as u64) << 8 ^ (event.gait as u64) << 16);
    let jitter = (seed as f32 / u32::MAX as f32 - 0.5) * 0.08;
    Some(FoleyCommand {
        source_group: format!("contact.{}.{}", event.gait.key(), event.surface.key()),
        variant_index: (seed as usize) % variants,
        gain: clamp_gain(0.35 + speed * 0.1),
        pitch: (1.0 + jitter + speed.min(8.0) * 0.015).clamp(0.8, 1.25),
    })
}

fn mix_seed(mut value: u64) -> u32 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_controls_tire_skid_and_listener_filter() {
        let profile =
            VehicleAudioProfile::new(EngineLoopProfile::new(800.0, 7_000.0).expect("profile"));
        let clear = profile.mix(VehicleTelemetry {
            rpm: 3_000.0,
            throttle: 0.8,
            engine_load: 0.7,
            turbo_boost: 0.2,
            wheel_slip: 0.0,
            tire_surface: SurfaceMaterial::Asphalt,
            listener_enclosure: 0.0,
            occlusion: 0.0,
        });
        let occluded = profile.mix(VehicleTelemetry {
            wheel_slip: 0.9,
            tire_surface: SurfaceMaterial::Gravel,
            listener_enclosure: 1.0,
            occlusion: 0.8,
            ..VehicleTelemetry {
                rpm: 3_000.0,
                throttle: 0.8,
                engine_load: 0.7,
                turbo_boost: 0.2,
                wheel_slip: 0.0,
                tire_surface: SurfaceMaterial::Asphalt,
                listener_enclosure: 0.0,
                occlusion: 0.0,
            }
        });
        assert_eq!(occluded.tire_surface, SurfaceMaterial::Gravel);
        assert!(occluded.tire_skid_gain > clear.tire_skid_gain);
        assert!(occluded.low_pass_hz < clear.low_pass_hz);
        assert!(occluded.occlusion_gain < clear.occlusion_gain);
    }

    #[test]
    fn surface_contact_selection_is_repeatable_and_varied_by_event() {
        let event = SurfaceContactEvent {
            event_id: 7,
            gait: CreatureGait::Gallop,
            surface: SurfaceMaterial::Mud,
            speed: 6.0,
        };
        let first = select_surface_contact(event, 4).expect("command");
        let repeat = select_surface_contact(event, 4).expect("command");
        let next = select_surface_contact(
            SurfaceContactEvent {
                event_id: 8,
                ..event
            },
            4,
        )
        .expect("command");
        assert_eq!(first, repeat);
        assert_eq!(first.source_group, "contact.gallop.mud");
        assert_ne!(first.variant_index, next.variant_index);
    }
}
