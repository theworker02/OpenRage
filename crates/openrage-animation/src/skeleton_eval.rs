// Every bone answers to a parent. Family therapy was cut for performance.
//! Local→model skeleton evaluation — ORKB `beh.skeleton-evaluation`.
//!
//! Independent math (glTF/ozz-style hierarchy). Bone layout input may come from
//! `fmt.skeleton.gta5`; evaluation itself is **not** a Rockstar pose claim.
//!
//! Matrix convention: glam column-vector 4×4. Stored D3D row-major matrices are
//! converted with `Mat4::from_cols_array` (see `fmt.skeleton.gta5`), which places
//! translation in column 3 exactly as the stored row 4 does.

use glam::{Mat4, Quat, Vec3};
use openrage_assets::ParsedSkeleton;
use std::fmt;

#[derive(Debug, Clone)]
pub struct EvaluatedPose {
    pub model_matrices: Vec<Mat4>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkeletonEvalError {
    /// `locals.len()` does not match the bone count.
    LocalsLength { expected: usize, got: usize },
    /// A parent chain returns to a bone already on the walk.
    Cycle { bone: usize },
    /// A parent index points outside the bone array.
    ParentOutOfRange {
        bone: usize,
        parent: i32,
        bones: usize,
    },
}

impl fmt::Display for SkeletonEvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LocalsLength { expected, got } => {
                write!(f, "expected {expected} local transforms, got {got}")
            }
            Self::Cycle { bone } => write!(f, "parent chain from bone {bone} is cyclic"),
            Self::ParentOutOfRange {
                bone,
                parent,
                bones,
            } => write!(f, "bone {bone} parent {parent} outside 0..{bones}"),
        }
    }
}

impl std::error::Error for SkeletonEvalError {}

/// Evaluate the bind pose from each bone's rotation/translation/scale, as CodeWalker's
/// `Bone.UpdateAnimTransform` does. Stored `local_transforms` are not used here; see
/// [`stored_local_deviation`] to compare them.
///
/// CodeWalker applies scale by multiplying the matrix diagonal (`ScaleVector *= scale`),
/// which differs from `T·R·S` when scale ≠ 1 and rotation ≠ identity. Engine behaviour for
/// non-unit bind scale is unknown; this uses `T·R·S`.
pub fn evaluate_bind_pose(skeleton: &ParsedSkeleton) -> Result<EvaluatedPose, SkeletonEvalError> {
    evaluate_locals(skeleton, &bind_locals(skeleton))
}

/// Local bind matrices built from bone TRS.
pub fn bind_locals(skeleton: &ParsedSkeleton) -> Vec<Mat4> {
    skeleton
        .bones
        .iter()
        .map(|b| local_from_trs(b.rotation, b.translation, b.scale))
        .collect()
}

/// Largest absolute element difference between stored (affine-restored) local transforms
/// and TRS-built locals. `None` when the file stores no local transforms.
pub fn stored_local_deviation(skeleton: &ParsedSkeleton) -> Option<f32> {
    if skeleton.local_transforms.len() != skeleton.bones.len() {
        return None;
    }
    let trs = bind_locals(skeleton);
    let mut max = 0f32;
    for (stored, built) in skeleton.local_transforms.iter().zip(&trs) {
        for (a, b) in stored.iter().zip(built.to_cols_array()) {
            max = max.max((a - b).abs());
        }
    }
    Some(max)
}

/// Compose supplied local matrices up the hierarchy. Order of bones in the array
/// does not matter; parents are resolved before children.
pub fn evaluate_locals(
    skeleton: &ParsedSkeleton,
    locals: &[Mat4],
) -> Result<EvaluatedPose, SkeletonEvalError> {
    let n = skeleton.bones.len();
    if locals.len() != n {
        return Err(SkeletonEvalError::LocalsLength {
            expected: n,
            got: locals.len(),
        });
    }
    let parents = resolve_parents(skeleton)?;

    let mut model: Vec<Option<Mat4>> = vec![None; n];
    for start in 0..n {
        // Walk up until a bone whose model matrix is known, or a root, collecting the chain.
        let mut chain = Vec::new();
        let mut cur = start;
        loop {
            if model[cur].is_some() {
                break;
            }
            chain.push(cur);
            if chain.len() > n {
                return Err(SkeletonEvalError::Cycle { bone: start });
            }
            match parents[cur] {
                Some(p) => cur = p,
                None => break,
            }
        }
        // Resolve top-down: each bone's parent is already computed by the time we reach it.
        for &bone in chain.iter().rev() {
            let parent_model = match parents[bone] {
                Some(p) => model[p].expect("parent computed before child"),
                None => Mat4::IDENTITY,
            };
            model[bone] = Some(parent_model * locals[bone]);
        }
    }

    Ok(EvaluatedPose {
        model_matrices: model
            .into_iter()
            .map(|m| m.expect("all bones evaluated"))
            .collect(),
    })
}

fn resolve_parents(skeleton: &ParsedSkeleton) -> Result<Vec<Option<usize>>, SkeletonEvalError> {
    let n = skeleton.bones.len();
    let use_array = skeleton.parent_indices.len() == n;
    let mut out = Vec::with_capacity(n);
    for (i, bone) in skeleton.bones.iter().enumerate() {
        let raw = if use_array {
            i32::from(skeleton.parent_indices[i])
        } else {
            i32::from(bone.parent_index)
        };
        if raw < 0 {
            out.push(None);
        } else if (raw as usize) < n {
            out.push(Some(raw as usize));
        } else {
            return Err(SkeletonEvalError::ParentOutOfRange {
                bone: i,
                parent: raw,
                bones: n,
            });
        }
    }
    Ok(out)
}

/// Model-space joint segments for drawing: one `(parent_joint, child_joint)` per bone with a
/// parent. Joint position is the translation of the bone's model matrix.
pub type BoneSegment = ([f32; 3], [f32; 3]);

pub fn bone_segments(
    skeleton: &ParsedSkeleton,
    pose: &EvaluatedPose,
) -> Result<Vec<BoneSegment>, SkeletonEvalError> {
    let parents = resolve_parents(skeleton)?;
    if pose.model_matrices.len() != parents.len() {
        return Err(SkeletonEvalError::LocalsLength {
            expected: parents.len(),
            got: pose.model_matrices.len(),
        });
    }
    let joint = |i: usize| pose.model_matrices[i].w_axis.truncate().to_array();
    Ok(parents
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (joint(p), joint(i))))
        .collect())
}

pub fn local_from_trs(rotation_xyzw: [f32; 4], translation: [f32; 3], scale: [f32; 3]) -> Mat4 {
    let q = Quat::from_xyzw(
        rotation_xyzw[0],
        rotation_xyzw[1],
        rotation_xyzw[2],
        rotation_xyzw[3],
    )
    .normalize();
    Mat4::from_scale_rotation_translation(
        Vec3::new(scale[0], scale[1], scale[2]),
        q,
        Vec3::new(translation[0], translation[1], translation[2]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_assets::ParsedBone;

    fn bone(name: &str, index: i16, parent: i16, translation: [f32; 3]) -> ParsedBone {
        ParsedBone {
            name: name.into(),
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation,
            scale: [1.0, 1.0, 1.0],
            parent_index: parent,
            next_sibling: -1,
            flags: 0,
            index,
            tag: index as u16,
        }
    }

    fn skel(bones: Vec<ParsedBone>, parents: Vec<i16>) -> ParsedSkeleton {
        ParsedSkeleton {
            bones,
            parent_indices: parents,
            ..Default::default()
        }
    }

    fn skel_two_bone() -> ParsedSkeleton {
        skel(
            vec![
                bone("root", 0, -1, [0.0, 0.0, 0.0]),
                bone("child", 1, 0, [0.0, 2.0, 0.0]),
            ],
            vec![-1, 0],
        )
    }

    #[test]
    fn child_inherits_parent_translation() {
        let pose = evaluate_bind_pose(&skel_two_bone()).unwrap();
        let t = pose.model_matrices[1].to_scale_rotation_translation().2;
        assert!((t.y - 2.0).abs() < 1e-5, "got {t}");
    }

    #[test]
    fn out_of_order_parents_resolve_to_same_pose() {
        // Chain 0 <- 1 <- 2 stored as child-first: bone 0 is the leaf, bone 2 is the root.
        let bones = vec![
            bone("leaf", 0, 1, [0.0, 0.0, 1.0]),
            bone("mid", 1, 2, [0.0, 0.0, 1.0]),
            bone("root", 2, -1, [0.0, 0.0, 1.0]),
        ];
        let s = skel(bones, vec![1, 2, -1]);
        let pose = evaluate_bind_pose(&s).unwrap();
        let z = |i: usize| pose.model_matrices[i].to_scale_rotation_translation().2.z;
        assert!((z(2) - 1.0).abs() < 1e-5);
        assert!((z(1) - 2.0).abs() < 1e-5);
        assert!((z(0) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn bone_segments_join_parent_and_child_joints() {
        let s = skel_two_bone();
        let pose = evaluate_bind_pose(&s).unwrap();
        let segs = bone_segments(&s, &pose).unwrap();
        assert_eq!(segs, vec![([0.0, 0.0, 0.0], [0.0, 2.0, 0.0])]);
    }

    #[test]
    fn cycle_is_an_error_not_identity() {
        let s = skel(
            vec![bone("a", 0, 1, [0.0; 3]), bone("b", 1, 0, [0.0; 3])],
            vec![1, 0],
        );
        assert!(matches!(
            evaluate_bind_pose(&s),
            Err(SkeletonEvalError::Cycle { .. })
        ));
    }

    #[test]
    fn locals_length_mismatch_is_rejected() {
        let s = skel_two_bone();
        assert_eq!(
            evaluate_locals(&s, &[Mat4::IDENTITY]).unwrap_err(),
            SkeletonEvalError::LocalsLength {
                expected: 2,
                got: 1
            }
        );
    }
}
