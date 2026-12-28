// Trust the animator. Count the limbs anyway.
//! Differential verification scaffold — ORKB `exp.observer-skin-bind-pose`.
//!
//! A [`PoseBackend`] computes skinned positions for a [`SkinCase`]. Backends are
//! interchangeable: the CPU reference is implemented here, and an observer
//! (reference install capture) is represented by [`ObserverBackend`], which always
//! reports [`ComparisonOutcome::Pending`]. It does not fabricate observer output.
//!
//! No GTA V download or retail capture happens in this phase, so every
//! observer-dependent comparison remains pending.

use crate::skin::{SkinError, skin_matrices, skin_vertices};
use glam::Mat4;
use openrage_assets::SkinStreams;

/// Everything a backend needs to skin one drawable subset.
#[derive(Debug, Clone)]
pub struct SkinCase {
    pub model_pose: Vec<Mat4>,
    pub inverse_binds: Vec<Mat4>,
    pub palette: Vec<u16>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub streams: SkinStreams,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// The backend cannot run here (for example, no reference capture recorded).
    Pending(String),
    /// The backend ran and rejected the input.
    Failed(String),
}

impl From<SkinError> for BackendError {
    fn from(e: SkinError) -> Self {
        Self::Failed(e.to_string())
    }
}

/// A backend that produces skinned positions for a case.
pub trait PoseBackend {
    fn name(&self) -> &str;
    fn skin_positions(&self, case: &SkinCase) -> Result<Vec<[f32; 3]>, BackendError>;
}

/// OpenRAGE's CPU reference (`beh.skinning-cpu-reference`).
#[derive(Debug, Default, Clone, Copy)]
pub struct CpuReferenceBackend;

impl PoseBackend for CpuReferenceBackend {
    fn name(&self) -> &str {
        "openrage-cpu-reference"
    }

    fn skin_positions(&self, case: &SkinCase) -> Result<Vec<[f32; 3]>, BackendError> {
        let mats = skin_matrices(&case.model_pose, &case.inverse_binds, &case.palette)?;
        let (p, _n) = skin_vertices(&case.positions, &case.normals, &case.streams, &mats)?;
        Ok(p)
    }
}

/// Stand-in for a reference-install observer. It never produces data.
#[derive(Debug, Clone)]
pub struct ObserverBackend {
    pub experiment_id: String,
}

impl PoseBackend for ObserverBackend {
    fn name(&self) -> &str {
        "observer-reference-install"
    }

    fn skin_positions(&self, _case: &SkinCase) -> Result<Vec<[f32; 3]>, BackendError> {
        Err(BackendError::Pending(format!(
            "experiment {}: no observer capture recorded; comparison pending",
            self.experiment_id
        )))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComparisonOutcome {
    Match { max_abs_error: f32 },
    Mismatch { max_abs_error: f32, vertex: usize },
    Pending { reason: String },
    Failed { reason: String },
}

/// Compare two backends on the same case with an absolute tolerance per component.
pub fn compare(
    reference: &dyn PoseBackend,
    candidate: &dyn PoseBackend,
    case: &SkinCase,
    tolerance: f32,
) -> ComparisonOutcome {
    let a = match reference.skin_positions(case) {
        Ok(v) => v,
        Err(BackendError::Pending(reason)) => return ComparisonOutcome::Pending { reason },
        Err(BackendError::Failed(reason)) => return ComparisonOutcome::Failed { reason },
    };
    let b = match candidate.skin_positions(case) {
        Ok(v) => v,
        Err(BackendError::Pending(reason)) => return ComparisonOutcome::Pending { reason },
        Err(BackendError::Failed(reason)) => return ComparisonOutcome::Failed { reason },
    };
    if a.len() != b.len() {
        return ComparisonOutcome::Failed {
            reason: format!("output lengths differ: {} vs {}", a.len(), b.len()),
        };
    }
    let mut max_err = 0.0f32;
    let mut worst = 0usize;
    for (i, (p, q)) in a.iter().zip(&b).enumerate() {
        for k in 0..3 {
            let e = (p[k] - q[k]).abs();
            if e > max_err {
                max_err = e;
                worst = i;
            }
        }
    }
    if max_err <= tolerance {
        ComparisonOutcome::Match {
            max_abs_error: max_err,
        }
    } else {
        ComparisonOutcome::Mismatch {
            max_abs_error: max_err,
            vertex: worst,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    struct Perturbed(f32);
    impl PoseBackend for Perturbed {
        fn name(&self) -> &str {
            "perturbed-test-backend"
        }
        fn skin_positions(&self, case: &SkinCase) -> Result<Vec<[f32; 3]>, BackendError> {
            let mut p = CpuReferenceBackend.skin_positions(case)?;
            for v in &mut p {
                v[0] += self.0;
            }
            Ok(p)
        }
    }

    fn case() -> SkinCase {
        let g1 = Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0));
        SkinCase {
            model_pose: vec![Mat4::IDENTITY, g1],
            inverse_binds: vec![Mat4::IDENTITY, g1.inverse()],
            palette: vec![0, 1],
            positions: vec![[1.0, 2.0, 0.0]],
            normals: vec![[0.0, 1.0, 0.0]],
            streams: SkinStreams {
                indices: vec![[1, 0, 0, 0]],
                weights: vec![[255, 0, 0, 0]],
            },
        }
    }

    #[test]
    fn cpu_against_itself_matches() {
        let c = case();
        let out = compare(&CpuReferenceBackend, &CpuReferenceBackend, &c, 1e-6);
        assert!(matches!(out, ComparisonOutcome::Match { .. }), "{out:?}");
    }

    #[test]
    fn observer_comparison_is_pending_not_a_pass() {
        let c = case();
        let obs = ObserverBackend {
            experiment_id: "exp.observer-skin-bind-pose".into(),
        };
        let out = compare(&obs, &CpuReferenceBackend, &c, 1e-3);
        assert!(matches!(out, ComparisonOutcome::Pending { .. }), "{out:?}");
    }

    #[test]
    fn perturbed_backend_is_detected() {
        let c = case();
        let out = compare(&CpuReferenceBackend, &Perturbed(0.01), &c, 1e-4);
        assert!(matches!(out, ComparisonOutcome::Mismatch { .. }), "{out:?}");
    }
}
