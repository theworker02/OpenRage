// The bones move first. The skin finds out through management.
//! CPU reference skinning — ORKB `beh.skinning-cpu-reference`.
//!
//! Contract (from `fmt.skin-streams.gta5` and `beh.skeleton-evaluation`):
//! - Palette slot `k` names skeleton bone `palette[k]`.
//! - Skin matrix for slot `k` is `model_pose[bone] * inverse_bind[bone]`, so the
//!   bind pose maps every vertex to itself.
//! - A vertex blends its four influences with weights `w / 255`, which sum to 1.
//!
//! Limitations: this is an independent reference, not a verified copy of the
//! engine's shader. The GPU counterpart is `beh.skinning-gpu` (same formula).
//! There is no differential evidence against a retail frame.

use glam::{Mat3, Mat4, Vec3};
use openrage_assets::SkinStreams;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinError {
    /// Palette names a bone that is not in the evaluated pose or the inverse-bind table.
    PaletteBoneOutOfRange {
        slot: usize,
        bone: u16,
        bones: usize,
    },
    /// Inverse-bind table shorter than the pose.
    InverseBindLength { expected: usize, got: usize },
    /// A skin matrix has a singular upper 3×3; normals cannot be transformed.
    SingularSkinMatrix { slot: usize },
    /// Vertex-count mismatch between positions, normals and streams.
    VertexCount {
        positions: usize,
        normals: usize,
        streams: usize,
    },
    /// Influence references a slot past the skin matrix list.
    SlotOutOfRange {
        vertex: usize,
        slot: u8,
        slots: usize,
    },
}

impl fmt::Display for SkinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PaletteBoneOutOfRange { slot, bone, bones } => {
                write!(f, "palette slot {slot} -> bone {bone}, only {bones} bones")
            }
            Self::InverseBindLength { expected, got } => {
                write!(f, "inverse binds: expected {expected}, got {got}")
            }
            Self::SingularSkinMatrix { slot } => write!(f, "skin matrix {slot} is singular"),
            Self::VertexCount {
                positions,
                normals,
                streams,
            } => write!(
                f,
                "vertex counts differ: positions {positions}, normals {normals}, streams {streams}"
            ),
            Self::SlotOutOfRange {
                vertex,
                slot,
                slots,
            } => {
                write!(f, "vertex {vertex} influence slot {slot} >= {slots}")
            }
        }
    }
}

impl std::error::Error for SkinError {}

/// Per-slot skin matrices and their normal matrices (inverse-transpose of the upper 3×3).
#[derive(Debug, Clone)]
pub struct SkinMatrices {
    pub skin: Vec<Mat4>,
    pub normal: Vec<Mat3>,
}

/// Build skin matrices for a palette from a model-space pose and inverse-bind table.
pub fn skin_matrices(
    model_pose: &[Mat4],
    inverse_binds: &[Mat4],
    palette: &[u16],
) -> Result<SkinMatrices, SkinError> {
    if inverse_binds.len() != model_pose.len() {
        return Err(SkinError::InverseBindLength {
            expected: model_pose.len(),
            got: inverse_binds.len(),
        });
    }
    let mut skin = Vec::with_capacity(palette.len());
    let mut normal = Vec::with_capacity(palette.len());
    for (slot, &bone) in palette.iter().enumerate() {
        let b = usize::from(bone);
        if b >= model_pose.len() {
            return Err(SkinError::PaletteBoneOutOfRange {
                slot,
                bone,
                bones: model_pose.len(),
            });
        }
        let m = model_pose[b] * inverse_binds[b];
        let linear = Mat3::from_mat4(m);
        let det = linear.determinant();
        if !det.is_finite() || det.abs() < 1e-12 {
            return Err(SkinError::SingularSkinMatrix { slot });
        }
        skin.push(m);
        normal.push(linear.inverse().transpose());
    }
    Ok(SkinMatrices { skin, normal })
}

/// Skin positions and normals on the CPU. Output positions and normals are in model space.
pub fn skin_vertices(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    streams: &SkinStreams,
    matrices: &SkinMatrices,
) -> Result<(Vec<[f32; 3]>, Vec<[f32; 3]>), SkinError> {
    let n = positions.len();
    if normals.len() != n || streams.indices.len() != n || streams.weights.len() != n {
        return Err(SkinError::VertexCount {
            positions: n,
            normals: normals.len(),
            streams: streams.indices.len(),
        });
    }
    let slots = matrices.skin.len();
    let mut out_p = Vec::with_capacity(n);
    let mut out_n = Vec::with_capacity(n);
    for v in 0..n {
        let p = Vec3::from_array(positions[v]);
        let nrm = Vec3::from_array(normals[v]);
        let mut acc_p = Vec3::ZERO;
        let mut acc_n = Vec3::ZERO;
        for k in 0..4 {
            let w = f32::from(streams.weights[v][k]) / 255.0;
            if streams.weights[v][k] == 0 {
                continue;
            }
            let slot = streams.indices[v][k];
            let s = usize::from(slot);
            if s >= slots {
                return Err(SkinError::SlotOutOfRange {
                    vertex: v,
                    slot,
                    slots,
                });
            }
            acc_p += w * matrices.skin[s].transform_point3(p);
            acc_n += w * (matrices.normal[s] * nrm);
        }
        out_p.push(acc_p.to_array());
        out_n.push(acc_n.normalize_or_zero().to_array());
    }
    Ok((out_p, out_n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    /// Two-bone rig: root at origin, child pivot at (0, 2, 0). Bind globals are translations.
    fn bind_pose() -> (Vec<Mat4>, Vec<Mat4>) {
        let g0 = Mat4::IDENTITY;
        let g1 = Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0));
        (vec![g0, g1], vec![g0.inverse(), g1.inverse()])
    }

    fn streams_one_bone(slot: u8, n: usize) -> SkinStreams {
        SkinStreams {
            indices: vec![[slot, 0, 0, 0]; n],
            weights: vec![[255, 0, 0, 0]; n],
        }
    }

    #[test]
    fn bind_pose_is_identity_for_all_vertices() {
        let (pose, inv) = bind_pose();
        let mats = skin_matrices(&pose, &inv, &[0, 1]).unwrap();
        let positions = vec![[1.0, 2.0, 0.0], [-0.5, 0.0, 3.0]];
        let normals = vec![[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        let streams = SkinStreams {
            indices: vec![[1, 0, 0, 0], [0, 1, 0, 0]],
            weights: vec![[255, 0, 0, 0], [128, 127, 0, 0]],
        };
        let (p, n) = skin_vertices(&positions, &normals, &streams, &mats).unwrap();
        for (a, b) in p.iter().zip(&positions) {
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() < 1e-5, "{a:?} != {b:?}");
            }
        }
        assert!((n[0][1] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn rotating_child_rotates_vertex_about_pivot() {
        let (_, inv) = bind_pose();
        let g0 = Mat4::IDENTITY;
        // Rotate child 90° about Z around its pivot (0, 2, 0).
        let rot = Mat4::from_quat(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
        let g1 = Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0)) * rot;
        let mats = skin_matrices(&[g0, g1], &inv, &[1]).unwrap();
        // Bind-space point (1, 2, 0) is one unit right of the pivot; it should go one unit up.
        let (p, n) = skin_vertices(
            &[[1.0, 2.0, 0.0]],
            &[[1.0, 0.0, 0.0]],
            &streams_one_bone(0, 1),
            &mats,
        )
        .unwrap();
        assert!((p[0][0] - 0.0).abs() < 1e-5, "{:?}", p[0]);
        assert!((p[0][1] - 3.0).abs() < 1e-5, "{:?}", p[0]);
        assert!((n[0][1] - 1.0).abs() < 1e-5, "{:?}", n[0]);
    }

    #[test]
    fn half_weight_blend_matches_formula() {
        let (_, inv) = bind_pose();
        let g0 = Mat4::IDENTITY;
        let g1 = Mat4::from_translation(Vec3::new(0.0, 4.0, 0.0));
        let mats = skin_matrices(&[g0, g1], &inv, &[0, 1]).unwrap();
        let streams = SkinStreams {
            indices: vec![[0, 1, 0, 0]],
            weights: vec![[128, 127, 0, 0]],
        };
        let (p, _) =
            skin_vertices(&[[0.0, 2.0, 0.0]], &[[0.0, 0.0, 1.0]], &streams, &mats).unwrap();
        // Slot 0 keeps the point; slot 1 moves it up by 2 (pivot shift). Weights 128/255 and 127/255.
        let expected_y = 2.0 * (128.0 / 255.0) + (2.0 + 2.0) * (127.0 / 255.0);
        assert!(
            (p[0][1] - expected_y).abs() < 1e-5,
            "{:?} vs {expected_y}",
            p[0]
        );
    }

    #[test]
    fn palette_bone_out_of_range_is_an_error() {
        let (pose, inv) = bind_pose();
        let err = skin_matrices(&pose, &inv, &[7]).unwrap_err();
        assert!(matches!(
            err,
            SkinError::PaletteBoneOutOfRange { bone: 7, .. }
        ));
    }
}
