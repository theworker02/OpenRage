// Stand perfectly still. The estate needs a before picture.
//! Bind pose and skinning on a parsed synthetic YDR whose stored skeleton matrices use the
//! CodeWalker-documented layout (unknown Column4 on locals, M44 = 0 on inverse binds).

use glam::{Mat4, Vec3};
use openrage_animation::{evaluate_bind_pose, skin_matrices, stored_local_deviation};
use openrage_assets::{build_synthetic_legacy_ydr, parse_drawable};
use openrage_rsc::ResourceFile;

fn parsed() -> openrage_assets::ParsedDrawable {
    let bytes = build_synthetic_legacy_ydr().unwrap();
    parse_drawable(&ResourceFile::parse(&bytes).unwrap()).unwrap()
}

#[test]
fn bind_pose_skin_is_identity_with_file_inverse_binds() {
    let d = parsed();
    let sk = d.skeleton.as_ref().unwrap();
    let pose = evaluate_bind_pose(sk).unwrap();
    let inv: Vec<Mat4> = sk.inverse_binds.iter().map(Mat4::from_cols_array).collect();
    let palette = &d.lods[0].models[0].geometries[0].bone_palette;
    let m = skin_matrices(&pose.model_matrices, &inv, palette).unwrap();
    let p = Vec3::new(0.3, 1.7, -0.4);
    for s in &m.skin {
        assert!((s.transform_point3(p) - p).length() < 1e-5, "{s:?}");
    }
}

#[test]
fn raw_inverse_bind_with_m44_zero_would_drop_translation() {
    // Guards the affine restore: with M44 = 0 the child's model translation is lost.
    let d = parsed();
    let sk = d.skeleton.as_ref().unwrap();
    let pose = evaluate_bind_pose(sk).unwrap();
    let mut raw = sk.inverse_binds[1];
    raw[15] = 0.0;
    let skin = pose.model_matrices[1] * Mat4::from_cols_array(&raw);
    let p = Vec3::ZERO;
    assert!((skin.transform_point3(p) - p).length() > 0.5);
}

#[test]
fn stored_locals_match_bone_trs() {
    let d = parsed();
    let dev = stored_local_deviation(d.skeleton.as_ref().unwrap()).unwrap();
    assert!(dev < 1e-6, "deviation {dev}");
}
