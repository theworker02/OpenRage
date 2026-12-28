// Smog is just a sunset with a criminal record.
//! Original volumetric-atmosphere control model.
//!
//! It produces consistent fog/scattering parameters for viewport, reflection, and
//! irradiance-probe consumers. GPU voxelization, raymarching, and temporal reprojection
//! are deliberately left to a renderer backend.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereProfile {
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    pub sky_color: [f32; 3],
    pub density: f32,
    pub height_falloff: f32,
    pub anisotropy: f32,
    pub max_distance: f32,
}

impl Default for AtmosphereProfile {
    fn default() -> Self {
        Self {
            sun_color: [1.0, 0.96, 0.90],
            sun_intensity: 4.0,
            sky_color: [0.38, 0.58, 0.95],
            density: 0.015,
            height_falloff: 0.08,
            anisotropy: 0.3,
            max_distance: 400.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtmosphereTarget {
    Viewport,
    Reflection,
    IrradianceProbe,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereFrame {
    pub target: AtmosphereTarget,
    pub transmittance: f32,
    pub scattering: [f32; 3],
    pub raymarch_steps: u16,
    pub max_distance: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtmosphereError {
    NonFinite,
    InvalidRange,
}

impl AtmosphereProfile {
    pub fn validate(self) -> Result<Self, AtmosphereError> {
        if !self
            .sun_color
            .into_iter()
            .chain(self.sky_color)
            .chain([
                self.sun_intensity,
                self.density,
                self.height_falloff,
                self.anisotropy,
                self.max_distance,
            ])
            .all(f32::is_finite)
        {
            return Err(AtmosphereError::NonFinite);
        }
        if self
            .sun_color
            .into_iter()
            .chain(self.sky_color)
            .any(|v| v < 0.0)
            || self.sun_intensity < 0.0
            || self.density < 0.0
            || self.height_falloff < 0.0
            || !(-0.99..=0.99).contains(&self.anisotropy)
            || self.max_distance <= 0.0
        {
            return Err(AtmosphereError::InvalidRange);
        }
        Ok(self)
    }
    pub fn frame(
        self,
        target: AtmosphereTarget,
        distance: f32,
        elevation: f32,
    ) -> Result<AtmosphereFrame, AtmosphereError> {
        let profile = self.validate()?;
        if !distance.is_finite() || !elevation.is_finite() {
            return Err(AtmosphereError::NonFinite);
        }
        let quality = match target {
            AtmosphereTarget::Viewport => (1.0, 96),
            AtmosphereTarget::Reflection => (0.55, 40),
            AtmosphereTarget::IrradianceProbe => (0.30, 24),
        };
        let d = distance.clamp(0.0, profile.max_distance);
        let local_density = profile.density * (-elevation.max(0.0) * profile.height_falloff).exp();
        let transmittance = (-local_density * d).exp().clamp(0.0, 1.0);
        let energy = (1.0 - transmittance) * profile.sun_intensity * quality.0;
        Ok(AtmosphereFrame {
            target,
            transmittance,
            scattering: [
                profile.sky_color[0] * energy,
                profile.sky_color[1] * energy,
                profile.sky_color[2] * energy,
            ],
            raymarch_steps: quality.1,
            max_distance: profile.max_distance * quality.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_profile_scales_quality_for_each_consumer() {
        let profile = AtmosphereProfile::default();
        let viewport = profile
            .frame(AtmosphereTarget::Viewport, 100.0, 0.0)
            .unwrap();
        let reflection = profile
            .frame(AtmosphereTarget::Reflection, 100.0, 0.0)
            .unwrap();
        assert!(viewport.raymarch_steps > reflection.raymarch_steps);
        assert!(viewport.scattering[0] > reflection.scattering[0]);
    }
    #[test]
    fn rejects_invalid_anisotropy() {
        let profile = AtmosphereProfile {
            anisotropy: 1.0,
            ..Default::default()
        };
        assert_eq!(profile.validate(), Err(AtmosphereError::InvalidRange));
    }
}
