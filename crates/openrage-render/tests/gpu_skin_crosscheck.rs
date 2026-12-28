// Two skeletons enter. Exactly the same vertices should leave.
//! GPU skinning must reproduce the CPU reference (`beh.skinning-cpu-reference`).
//! Skips (with a message) only when no wgpu adapter exists on the machine.

use glam::{Mat4, Quat, Vec3};
use openrage_animation::{skin_matrices, skin_vertices};
use openrage_assets::{Mesh, SkinStreams};
use openrage_render::{GpuSkinInput, GpuSkinner};

const TOL: f32 = 1e-4;

fn skinner() -> Option<GpuSkinner> {
    match GpuSkinner::new_headless() {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("wgpu adapter unavailable ({e}) — GPU skin cross-check skipped");
            None
        }
    }
}

/// Deterministic influences: up to four slots, weights summing to 255, some zero.
fn influences(n: usize, slots: u8) -> SkinStreams {
    let mut state = 0x2545_F491u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    let mut indices = Vec::with_capacity(n);
    let mut weights = Vec::with_capacity(n);
    for _ in 0..n {
        let idx = [0, 1, 2, 3].map(|_| (next() % u32::from(slots)) as u8);
        let a = (next() % 256) as u8;
        let b = (next() % (256 - u32::from(a))) as u8;
        let c = if next() % 3 == 0 {
            0
        } else {
            (next() % (256 - u32::from(a) - u32::from(b))) as u8
        };
        let d = 255 - a - b - c;
        indices.push(idx);
        weights.push([a, b, c, d]);
    }
    SkinStreams { indices, weights }
}

/// Three-bone chain, bind globals at y = 0, 1, 2; posed with rotations and a translation.
fn rig() -> (Vec<Mat4>, Vec<Mat4>) {
    let bind: Vec<Mat4> = (0..3)
        .map(|i| Mat4::from_translation(Vec3::new(0.0, i as f32, 0.0)))
        .collect();
    let inverse = bind.iter().map(|m| m.inverse()).collect();
    let l0 = Mat4::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(0.2, 0.0, -0.1));
    let l1 = Mat4::from_rotation_translation(Quat::from_rotation_z(0.6), Vec3::Y);
    let l2 = Mat4::from_scale_rotation_translation(
        Vec3::splat(1.1),
        Quat::from_rotation_x(-0.8),
        Vec3::Y,
    );
    let g0 = l0;
    let g1 = g0 * l1;
    let g2 = g1 * l2;
    (vec![g0, g1, g2], inverse)
}

#[test]
fn gpu_matches_cpu_reference_on_posed_rig() {
    let Some(gpu) = skinner() else { return };
    let mesh = Mesh::complex_prop_assembly();
    let positions: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.normal).collect();
    let streams = influences(positions.len(), 3);
    let (pose, inverse) = rig();
    let m = skin_matrices(&pose, &inverse, &[0, 1, 2]).unwrap();
    let (cpu_p, cpu_n) = skin_vertices(&positions, &normals, &streams, &m).unwrap();

    let skin: Vec<[f32; 16]> = m.skin.iter().map(|s| s.to_cols_array()).collect();
    let normal: Vec<[f32; 9]> = m.normal.iter().map(|s| s.to_cols_array()).collect();
    let (gpu_p, gpu_n) = gpu
        .skin(&GpuSkinInput {
            positions: &positions,
            normals: &normals,
            indices: &streams.indices,
            weights: &streams.weights,
            skin: &skin,
            normal: &normal,
        })
        .unwrap();

    assert_eq!(gpu_p.len(), cpu_p.len());
    let mut max_p = 0f32;
    let mut max_n = 0f32;
    for i in 0..cpu_p.len() {
        for k in 0..3 {
            max_p = max_p.max((gpu_p[i][k] - cpu_p[i][k]).abs());
            max_n = max_n.max((gpu_n[i][k] - cpu_n[i][k]).abs());
        }
    }
    eprintln!(
        "gpu vs cpu on {}: {} verts, max |Δpos| {max_p:e}, max |Δnrm| {max_n:e}",
        gpu.adapter().unwrap_or("unknown adapter"),
        cpu_p.len()
    );
    assert!(max_p < TOL, "position deviation {max_p}");
    assert!(max_n < TOL, "normal deviation {max_n}");
}

/// Viewer draw path: skin on the renderer's shared device, upload the result, draw a frame.
#[test]
fn gpu_skin_on_renderer_device_then_draw() {
    use openrage_assets::{FixtureAsset, TextureImage};
    use openrage_render::{apply_skinned_vertices, Renderer};

    let Ok(mut renderer) = Renderer::new_headless() else {
        eprintln!("wgpu adapter unavailable — GPU skin viewer-path test skipped");
        return;
    };
    let skinner = renderer.gpu_skinner();
    let mesh = Mesh::complex_prop_assembly();
    let positions: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.normal).collect();
    let streams = influences(positions.len(), 3);
    let (pose, inverse) = rig();
    let m = skin_matrices(&pose, &inverse, &[0, 1, 2]).unwrap();
    let skin: Vec<[f32; 16]> = m.skin.iter().map(|s| s.to_cols_array()).collect();
    let normal: Vec<[f32; 9]> = m.normal.iter().map(|s| s.to_cols_array()).collect();
    let (gpu_p, gpu_n) = skinner
        .skin(&GpuSkinInput {
            positions: &positions,
            normals: &normals,
            indices: &streams.indices,
            weights: &streams.weights,
            skin: &skin,
            normal: &normal,
        })
        .unwrap();
    let skinned = apply_skinned_vertices(&mesh, &gpu_p, &gpu_n).unwrap();
    assert!(skinned.orkb_ids.iter().any(|id| id == "beh.skinning-gpu"));

    let mut scene = FixtureAsset::demo_complex_prop().scene;
    scene.mesh = skinned;
    scene.orkb_ids.push("beh.skinning-gpu".into());
    if scene.textures.is_empty() {
        scene.textures.push(TextureImage::checker("fallback", 4));
    }
    renderer.load_scene(&scene).unwrap();
    renderer.camera.frame_aabb(
        scene.mesh.aabb().unwrap().min,
        scene.mesh.aabb().unwrap().max,
    );
    let rgba = renderer.render_to_rgba(64, 64).unwrap();
    // Clear colour is dark blue-grey; a lit mesh should raise at least some channels.
    let lit = rgba
        .chunks(4)
        .filter(|px| px[0] > 40 || px[1] > 40 || px[2] > 40)
        .count();
    assert!(
        lit > 16,
        "expected skinned mesh pixels in the frame, got {lit} lit"
    );
}

#[test]
fn gpu_rejects_slot_outside_palette_before_dispatch() {
    let Some(gpu) = skinner() else { return };
    let err = gpu
        .skin(&GpuSkinInput {
            positions: &[[0.0; 3]],
            normals: &[[0.0, 1.0, 0.0]],
            indices: &[[5, 0, 0, 0]],
            weights: &[[255, 0, 0, 0]],
            skin: &[Mat4::IDENTITY.to_cols_array()],
            normal: &[glam::Mat3::IDENTITY.to_cols_array()],
        })
        .unwrap_err();
    assert!(err.to_string().contains("outside palette"), "{err}");
}
