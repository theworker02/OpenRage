// The window is the only thing standing between this city and a headless existence.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! OpenRage Asset Viewer — Phase 2.
//!
//! Headless mode (`--headless-png`) always works in CI.
//! `--character` opens a window (or headless follow-cam PNG) wired to the
//! AABB capsule controller (`beh.aabb-character-controller`).
//! Built-in demos are complex prop assemblies — never quads/cubes.

mod character_play;
mod street_view;

use anyhow::{Context, Result};
use clap::Parser;
use glam::{Mat4, Quat, Vec3};
use openrage_animation::{
    IndependentClip, TrsKey, bone_segments, evaluate_bind_pose, sample_clip, skin_matrices,
    skin_vertices,
};
use openrage_assets::{
    DrawableAsset, FixtureAsset, Mesh, ParsedDrawable, ParsedSkeleton, SkinStreams,
    TextureDictionaryAsset, build_synthetic_legacy_ydr, parse_drawable,
};
use openrage_math::Vec3 as OrVec3;
use openrage_physics::PhysicsSystem;
use openrage_render::{
    CameraMode, DrawMode, GpuSkinInput, OverlayVertex, Renderer, apply_skinned_vertices,
};
use openrage_rsc::ResourceFile;
use openrage_world::{
    YbnDocument, default_streaming_for_block, placement_scene_from_path, stream_place_world,
};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "openrage-viewer", about = "OpenRage asset viewer")]
struct Args {
    /// Run an authored traffic JSON scene with the live game runtime.
    #[arg(long,conflicts_with_all=["character","world","demo","path","skin_gpu","skeleton","collision","stream_camera"])]
    traffic: Option<PathBuf>,
    /// Take the wanted target's wheel with WASD.
    #[arg(long, requires = "traffic")]
    drive: bool,
    /// Queue a patrol response for a scene with a wanted_patrol roster.
    #[arg(long,requires="traffic",value_parser=clap::value_parser!(u8).range(1..=5))]
    wanted: Option<u8>,
    /// Asset path (.orasset.json, .ydr RSC/ORAF, .ytd)
    path: Option<PathBuf>,
    /// Built-in demo: prop | torus | sphere | vertex-pack | legacy | skin | block
    #[arg(long)]
    demo: Option<String>,
    /// World-block JSON fixture (YMAP+YTYP) → static placements
    #[arg(long)]
    world: Option<PathBuf>,
    /// Stream-camera X,Y,Z for world-block residency (loads/unloads drawables)
    #[arg(long)]
    stream_camera: Option<String>,
    /// Sector ring count when --stream-camera is set
    #[arg(long, default_value_t = 1)]
    stream_ring: i32,
    /// Write a PNG without opening a window (CI / servers)
    #[arg(long)]
    headless_png: Option<PathBuf>,
    #[arg(long, default_value_t = 512)]
    width: u32,
    #[arg(long, default_value_t = 512)]
    height: u32,
    #[arg(long)]
    wireframe: bool,
    #[arg(long, default_value_t = 0.6)]
    yaw: f32,
    #[arg(long, default_value_t = 0.35)]
    pitch: f32,
    #[arg(long)]
    distance: Option<f32>,
    #[arg(long)]
    bounds: bool,
    #[arg(long, default_value = "orbit")]
    camera: String,
    /// Overlay the drawable's skeleton bind pose (legacy RSC .ydr or --demo legacy)
    #[arg(long)]
    skeleton: bool,
    /// Skin the mesh with the GPU compute path before draw (`beh.skinning-gpu`).
    /// Required for `--demo skin`. On a .ydr with decoded skin streams, skins the
    /// bind pose. Synthetic influences are used only by `--demo skin`.
    #[arg(long)]
    skin_gpu: bool,
    /// Sample the OpenRage traffic simulation or skin demo animation at this time in seconds.
    /// This is deliberately not a YCD sequence decoder.
    #[arg(long)]
    animation_time: Option<f32>,
    /// Overlay YBN foundation AABB wireframes (`fmt.ybn.foundation`).
    /// Optional path to a bounds JSON; defaults to the openrage_block fixture.
    #[arg(long)]
    collision: Option<Option<PathBuf>>,
    /// Play AABB character controller (follow-cam). Windowed unless `--headless-png`.
    /// Defaults world to `--demo block` + block bounds when unset.
    #[arg(long)]
    character: bool,
}

const BONE_COLOR: [f32; 4] = [1.0, 0.25, 0.0, 1.0];
const JOINT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const AABB_COLOR: [f32; 4] = [0.15, 0.95, 1.0, 1.0];

fn default_collision_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/world/openrage_block_bounds.json")
}

fn collision_overlay(edges: &[([f32; 3], [f32; 3])]) -> Vec<OverlayVertex> {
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

/// Bind-pose skeleton as overlay lines: parent→child bones plus a small cross per joint.
fn skeleton_overlay(skeleton: &ParsedSkeleton, cross: f32) -> Result<Vec<OverlayVertex>> {
    let pose = evaluate_bind_pose(skeleton)?;
    let mut v = Vec::new();
    for (a, b) in bone_segments(skeleton, &pose)? {
        v.push(OverlayVertex {
            position: a,
            color: BONE_COLOR,
        });
        v.push(OverlayVertex {
            position: b,
            color: BONE_COLOR,
        });
    }
    for m in &pose.model_matrices {
        let j = m.w_axis.truncate();
        for axis in [glam::Vec3::X, glam::Vec3::Y, glam::Vec3::Z] {
            v.push(OverlayVertex {
                position: (j - axis * cross).to_array(),
                color: JOINT_COLOR,
            });
            v.push(OverlayVertex {
                position: (j + axis * cross).to_array(),
                color: JOINT_COLOR,
            });
        }
    }
    Ok(v)
}

fn load_skeleton(
    path: Option<&std::path::Path>,
    demo: Option<&str>,
) -> Result<Option<ParsedSkeleton>> {
    let bytes = match (demo, path) {
        (Some("legacy"), _) => build_synthetic_legacy_ydr()?,
        (Some(_), _) => return Ok(None),
        (None, Some(p))
            if p.extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("ydr"))
                == Some(true) =>
        {
            std::fs::read(p)?
        }
        _ => return Ok(None),
    };
    if !ResourceFile::is_rsc7(&bytes) {
        return Ok(None);
    }
    Ok(parse_drawable(&ResourceFile::parse(&bytes)?)?.skeleton)
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let mut args = Args::parse();
    if let Some(path) = &args.traffic {
        return street_view::run(path, &args);
    }
    let want_gpu_skin = args.skin_gpu || args.demo.as_deref() == Some("skin");
    if args.demo.as_deref() == Some("skin") && !args.skin_gpu {
        // `--demo skin` always implies the GPU path; keep the flag discoverable.
        println!("note: --demo skin enables GPU skinning (beh.skinning-gpu)");
    }

    if args.character {
        if args.demo.is_none() && args.path.is_none() && args.world.is_none() {
            args.demo = Some("block".into());
        }
        if args.collision.is_none() {
            args.collision = Some(None);
        }
    }

    let mut scene = load_scene(
        args.path.as_deref(),
        args.demo.as_deref(),
        args.world.as_deref(),
        args.stream_camera.as_deref(),
        args.stream_ring,
    )?;
    if scene.mesh.vertices.is_empty() {
        println!("note: empty mesh (streaming culled all drawables, or no geometry)");
    } else {
        scene.mesh.assert_not_simple_geometry();
    }
    println!("OpenRage Viewer");
    println!("ORKB: {}", scene.orkb_ids.join(", "));
    println!(
        "mesh={} verts={} tris≈{} submeshes={} textures={} materials={}",
        scene.mesh.name,
        scene.mesh.vertices.len(),
        scene.mesh.indices.len() / 3,
        scene.mesh.submeshes.len(),
        scene.textures.len(),
        scene.materials.len()
    );

    if args.character {
        let bounds_path = args
            .collision
            .clone()
            .flatten()
            .unwrap_or_else(default_collision_fixture);
        let (phys, bounds_overlay) = character_play::load_physics_bounds(&bounds_path)?;
        println!(
            "character solids={} from {} (skip *_proxy)",
            phys.solid_aabbs().len(),
            bounds_path.display()
        );
        if let Some(out) = args.headless_png.as_ref() {
            let mut renderer = Renderer::new_headless().context("creating wgpu renderer")?;
            if args.wireframe {
                renderer.draw_mode = DrawMode::Wireframe;
            }
            renderer.load_scene(&scene)?;
            return character_play::run_character_headless(
                renderer,
                phys,
                bounds_overlay,
                args.width,
                args.height,
                out,
                90,
            );
        }
        return character_play::run_character_windowed(scene, phys, bounds_overlay);
    }

    let mut renderer = Renderer::new_headless().context("creating wgpu renderer")?;
    if args.wireframe {
        renderer.draw_mode = DrawMode::Wireframe;
    }
    renderer.camera.mode = match args.camera.as_str() {
        "fly" => CameraMode::Fly,
        _ => CameraMode::Orbit,
    };
    renderer.camera.yaw = args.yaw;
    renderer.camera.pitch = args.pitch;

    if want_gpu_skin {
        scene = gpu_skin_scene(
            &renderer,
            scene,
            args.path.as_deref(),
            args.demo.as_deref(),
            args.animation_time,
        )?;
    }

    if let Some(aabb) = scene.mesh.aabb() {
        if args.bounds {
            println!(
                "bounds min={:?} max={:?} center={:?} radius={:.3}",
                aabb.min,
                aabb.max,
                aabb.center(),
                aabb.radius()
            );
        }
        if let Some(d) = args.distance {
            renderer.camera.distance = d;
            renderer.camera.target = glam::Vec3::from_array(aabb.center());
            renderer.camera.sync_orbit_eye();
        } else {
            renderer.camera.frame_aabb(aabb.min, aabb.max);
            renderer.camera.yaw = args.yaw;
            renderer.camera.pitch = args.pitch;
            renderer.camera.sync_orbit_eye();
        }
    } else {
        renderer.camera.sync_orbit_eye();
    }

    renderer.load_scene(&scene)?;

    let mut overlay: Vec<OverlayVertex> = Vec::new();

    if args.skeleton {
        match load_skeleton(args.path.as_deref(), args.demo.as_deref())? {
            Some(sk) => {
                let cross = scene.mesh.aabb().map(|a| a.radius() * 0.03).unwrap_or(0.05);
                overlay.extend(skeleton_overlay(&sk, cross)?);
                println!(
                    "skeleton overlay: {} bones (bind pose from bone TRS; ORKB fmt.skeleton.gta5, beh.skeleton-evaluation)",
                    sk.bones.len()
                );
            }
            None => println!("skeleton overlay: no skeleton in this asset"),
        }
    }

    if let Some(collision_opt) = &args.collision {
        let path = collision_opt
            .clone()
            .unwrap_or_else(default_collision_fixture);
        let doc = YbnDocument::from_path(&path)
            .with_context(|| format!("loading collision fixture {}", path.display()))?;
        let mut phys = PhysicsSystem::default();
        phys.load_ybn_fixture(doc);
        let edges = phys.debug_aabb_edges();
        let n_bounds = phys.bound_count();
        overlay.extend(collision_overlay(&edges));
        if let Some(u) = phys.union_aabb() {
            // Prefer framing the collision extents when the mesh is a generic demo.
            if args.demo.is_some() || args.path.is_none() {
                renderer
                    .camera
                    .frame_aabb([u.min.x, u.min.y, u.min.z], [u.max.x, u.max.y, u.max.z]);
                renderer.camera.yaw = args.yaw;
                renderer.camera.pitch = args.pitch;
                renderer.camera.sync_orbit_eye();
            }
        }
        println!(
            "collision overlay: {n_bounds} bound(s), {} edges from {} (ORKB fmt.ybn.foundation)",
            edges.len(),
            path.display()
        );
    }

    if !overlay.is_empty() {
        renderer.set_overlay_lines(&overlay)?;
    }

    let rgba = renderer.render_to_rgba(args.width, args.height)?;
    let out = args
        .headless_png
        .unwrap_or_else(|| PathBuf::from("openrage-viewer-out.png"));
    image::save_buffer(
        &out,
        &rgba,
        args.width,
        args.height,
        image::ColorType::Rgba8,
    )?;
    println!(
        "wrote {} ({}x{}) frames={} gpu_bytes≈{} cam_dist={:.2}",
        out.display(),
        args.width,
        args.height,
        renderer.stats.frames,
        renderer.stats.gpu_bytes_est,
        renderer.camera.distance
    );
    Ok(())
}

/// Skin the scene mesh on the renderer's device, then replace positions/normals.
///
/// - `--demo skin`: OpenRAGE synthetic influences + posed three-bone rig (not retail data).
/// - otherwise: bind-pose skin from a .ydr that already decoded skin streams.
fn gpu_skin_scene(
    renderer: &Renderer,
    mut scene: openrage_assets::FixtureScene,
    path: Option<&std::path::Path>,
    demo: Option<&str>,
    animation_time: Option<f32>,
) -> Result<openrage_assets::FixtureScene> {
    let skinner = renderer.gpu_skinner();
    let positions: Vec<[f32; 3]> = scene.mesh.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<[f32; 3]> = scene.mesh.vertices.iter().map(|v| v.normal).collect();

    let (streams, matrices, label) = if demo == Some("skin") {
        let streams = synthetic_demo_influences(positions.len());
        let (pose, inverse, label) = match animation_time {
            Some(time) => {
                let (pose, inverse) = synthetic_demo_animated_rig(time);
                (
                    pose,
                    inverse,
                    "OpenRAGE-authored sampled clip + synthetic influences (not YCD/retail)",
                )
            }
            None => {
                let (pose, inverse) = synthetic_demo_rig();
                (
                    pose,
                    inverse,
                    "OpenRAGE synthetic influences + posed 3-bone rig (not retail)",
                )
            }
        };
        let matrices =
            skin_matrices(&pose, &inverse, &[0, 1, 2]).context("synthetic skin matrices")?;
        (streams, matrices, label)
    } else {
        let Some(drawable) = load_drawable_for_skin(path, demo)? else {
            anyhow::bail!(
                "--skin-gpu needs --demo skin, or a .ydr with decoded skin streams + skeleton"
            );
        };
        let sk = drawable
            .skeleton
            .as_ref()
            .context("drawable has no skeleton")?;
        let geom = drawable
            .lods
            .first()
            .and_then(|l| l.models.first())
            .and_then(|m| m.geometries.first())
            .context("drawable has no geometry")?;
        let streams = geom
            .skin
            .clone()
            .context("drawable geometry has no skin streams")?;
        if geom.bone_palette.is_empty() {
            anyhow::bail!("drawable geometry has empty bone palette");
        }
        if streams.vertex_count() != positions.len() {
            anyhow::bail!(
                "skin streams cover {} verts but merged mesh has {}",
                streams.vertex_count(),
                positions.len()
            );
        }
        let pose = evaluate_bind_pose(sk).context("bind pose")?;
        let inverse: Vec<Mat4> = sk.inverse_binds.iter().map(Mat4::from_cols_array).collect();
        let matrices = skin_matrices(&pose.model_matrices, &inverse, &geom.bone_palette)
            .context("bind-pose skin matrices")?;
        (
            streams,
            matrices,
            "bind-pose skin from drawable streams (beh.skinning-gpu)",
        )
    };

    let skin: Vec<[f32; 16]> = matrices.skin.iter().map(|s| s.to_cols_array()).collect();
    let normal: Vec<[f32; 9]> = matrices.normal.iter().map(|s| s.to_cols_array()).collect();
    let (gpu_p, gpu_n) = skinner
        .skin(&GpuSkinInput {
            positions: &positions,
            normals: &normals,
            indices: &streams.indices,
            weights: &streams.weights,
            skin: &skin,
            normal: &normal,
        })
        .context("GPU skin dispatch")?;

    // Cross-check against the CPU reference on the same inputs (viewer diagnostics only).
    let (cpu_p, cpu_n) =
        skin_vertices(&positions, &normals, &streams, &matrices).context("CPU skin reference")?;
    let mut max_p = 0f32;
    let mut max_n = 0f32;
    for i in 0..cpu_p.len() {
        for k in 0..3 {
            max_p = max_p.max((gpu_p[i][k] - cpu_p[i][k]).abs());
            max_n = max_n.max((gpu_n[i][k] - cpu_n[i][k]).abs());
        }
    }
    println!(
        "gpu skin: {label}; verts={}; max |Δpos| vs CPU {max_p:e}, max |Δnrm| {max_n:e} (ORKB beh.skinning-gpu)",
        gpu_p.len()
    );
    if max_p > 1e-4 || max_n > 1e-4 {
        anyhow::bail!("GPU/CPU skin mismatch: Δpos={max_p}, Δnrm={max_n}");
    }

    scene.mesh = apply_skinned_vertices(&scene.mesh, &gpu_p, &gpu_n)?;
    if !scene.orkb_ids.iter().any(|id| id == "beh.skinning-gpu") {
        scene.orkb_ids.push("beh.skinning-gpu".into());
    }
    Ok(scene)
}

/// Deterministic synthetic influences for `--demo skin` (weights sum to 255).
fn synthetic_demo_influences(n: usize) -> SkinStreams {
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
        let idx = [0u8, 1, 2, (next() % 3) as u8];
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

/// OpenRAGE posed three-bone rig for `--demo skin` (same shape as the GPU cross-check).
fn synthetic_demo_rig() -> (Vec<Mat4>, Vec<Mat4>) {
    let bind: Vec<Mat4> = (0..3)
        .map(|i| Mat4::from_translation(Vec3::new(0.0, i as f32, 0.0)))
        .collect();
    let inverse: Vec<Mat4> = bind.iter().map(|m| m.inverse()).collect();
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

/// Sample a tiny authored clip over the demo hierarchy. This exists to exercise the
/// independent sampler end-to-end; it makes no statement about YCD encoding or flags.
fn synthetic_demo_animated_rig(time: f32) -> (Vec<Mat4>, Vec<Mat4>) {
    let clip = IndependentClip {
        name: "openrage_demo_wave".into(),
        duration: 1.0,
        tracks: vec![
            vec![
                key(0.0, [0.0; 3], Quat::IDENTITY),
                key(1.0, [0.15, 0.0, -0.1], Quat::from_rotation_y(0.8)),
            ],
            vec![
                key(0.0, [0.0, 1.0, 0.0], Quat::IDENTITY),
                key(1.0, [0.0, 1.0, 0.0], Quat::from_rotation_z(-0.65)),
            ],
            vec![
                key(0.0, [0.0, 1.0, 0.0], Quat::IDENTITY),
                key(1.0, [0.0, 1.0, 0.0], Quat::from_rotation_x(0.75)),
            ],
        ],
    };
    let locals = sample_clip(&clip, time.rem_euclid(clip.duration));
    let pose = vec![
        locals[0],
        locals[0] * locals[1],
        locals[0] * locals[1] * locals[2],
    ];
    let bind: Vec<Mat4> = (0..3)
        .map(|i| Mat4::from_translation(Vec3::new(0.0, i as f32, 0.0)))
        .collect();
    let inverse = bind.iter().map(|m| m.inverse()).collect();
    (pose, inverse)
}

fn key(time: f32, translation: [f32; 3], rotation: Quat) -> TrsKey {
    TrsKey {
        time,
        translation,
        rotation: rotation.to_array(),
        scale: [1.0; 3],
    }
}

fn load_drawable_for_skin(
    path: Option<&std::path::Path>,
    demo: Option<&str>,
) -> Result<Option<ParsedDrawable>> {
    let bytes = match (demo, path) {
        (Some("legacy"), _) => build_synthetic_legacy_ydr()?,
        (Some(_), _) => return Ok(None),
        (None, Some(p))
            if p.extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("ydr"))
                == Some(true) =>
        {
            std::fs::read(p)?
        }
        _ => return Ok(None),
    };
    if !ResourceFile::is_rsc7(&bytes) {
        return Ok(None);
    }
    Ok(Some(parse_drawable(&ResourceFile::parse(&bytes)?)?))
}

fn default_world_block_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/world/openrage_block.json")
}

fn parse_stream_camera(s: &str) -> Result<OrVec3> {
    let parts: Vec<_> = s.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        anyhow::bail!("--stream-camera must be x,y,z (got '{s}')");
    }
    Ok(OrVec3::new(
        parts[0].parse()?,
        parts[1].parse()?,
        parts[2].parse()?,
    ))
}

fn load_world_block(
    path: &std::path::Path,
    stream_camera: Option<&str>,
    stream_ring: i32,
) -> Result<openrage_assets::FixtureScene> {
    if let Some(cam_s) = stream_camera {
        let cam = parse_stream_camera(cam_s)?;
        let mut streaming = default_streaming_for_block();
        streaming.sector_ring = stream_ring;
        let (placed, report) = stream_place_world(path, cam, streaming)
            .with_context(|| format!("stream-place {}", path.display()))?;
        println!(
            "world stream: camera=({:.1},{:.1},{:.1}) sector={:?} resident={} loaded={} evicted={} meshes={} async_fetched={} decode_blocking={} source={} (ORKB sys.streaming-load)",
            report.residency.camera[0],
            report.residency.camera[1],
            report.residency.camera[2],
            report.residency.sector,
            report.residency.resident_entities,
            report.loaded_assets,
            report.evicted_assets,
            report.placed_meshes,
            report.async_fetched,
            report.decode_blocking,
            report.byte_source
        );
        for d in &report.residency.decisions {
            match d.reject {
                None => println!("  [{}] {} RESIDENT", d.entity_index, d.label),
                Some(r) => println!("  [{}] {} reject={r:?}", d.entity_index, d.label),
            }
        }
        for i in &placed.instances {
            println!(
                "  place [{}] {} source={:?}",
                i.entity_index, i.archetype_name, i.mesh_source
            );
        }
        let mut scene = placed.scene;
        for id in report.orkb_ids {
            if !scene.orkb_ids.iter().any(|x| x == &id) {
                scene.orkb_ids.push(id);
            }
        }
        return Ok(scene);
    }

    let placed = placement_scene_from_path(path)
        .with_context(|| format!("building placements from {}", path.display()))?;
    println!(
        "world block: {} — {} instance(s), {} drawable file(s), {} placeholder(s), {} assetless skipped (ORKB beh.static-placements)",
        placed.scene.name,
        placed.instances.len(),
        placed.drawable_instances,
        placed.placeholder_instances,
        placed.skipped_assetless
    );
    for i in &placed.instances {
        println!(
            "  [{}] {} type={:?} pos={:?} source={:?} path={:?}",
            i.entity_index, i.archetype_name, i.asset_type, i.position, i.mesh_source, i.asset_path
        );
    }
    Ok(placed.scene)
}

fn load_scene(
    path: Option<&std::path::Path>,
    demo: Option<&str>,
    world: Option<&std::path::Path>,
    stream_camera: Option<&str>,
    stream_ring: i32,
) -> Result<openrage_assets::FixtureScene> {
    if let Some(world) = world {
        return load_world_block(world, stream_camera, stream_ring);
    }
    if let Some(demo) = demo {
        return Ok(match demo {
            "block" => {
                return load_world_block(
                    &default_world_block_fixture(),
                    stream_camera,
                    stream_ring,
                );
            }
            "prop" | "quad" | "cube" => {
                // quad/cube aliases kept but resolve to the complex prop.
                FixtureAsset::demo_complex_prop().scene
            }
            "torus" => {
                let mut scene = FixtureAsset::demo_complex_prop().scene;
                scene.mesh = Mesh::uv_torus(36, 18, 1.2, 0.38);
                scene.mesh.assert_not_simple_geometry();
                scene.name = "demo_torus".into();
                scene.mesh.name = "uv_torus".into();
                scene
            }
            "sphere" => {
                let mut scene = FixtureAsset::demo_complex_prop().scene;
                scene.mesh = Mesh::uv_sphere(24, 36, 1.0);
                scene.mesh.assert_not_simple_geometry();
                scene.name = "demo_sphere".into();
                scene
            }
            "vertex-pack" => {
                let bytes = DrawableAsset::build_rsc_vertex_pack_fixture()?;
                let d = DrawableAsset::from_bytes("vertex-pack.ydr", &bytes)?;
                d.mesh.assert_not_simple_geometry();
                let textures = if d.textures.is_empty() {
                    FixtureAsset::demo_complex_prop().scene.textures
                } else {
                    d.textures
                };
                openrage_assets::FixtureScene {
                    name: d.name,
                    mesh: d.mesh,
                    materials: d.materials,
                    textures,
                    orkb_ids: d.orkb_ids,
                }
            }
            "legacy" => {
                let bytes = DrawableAsset::build_synthetic_legacy_fixture()?;
                let d = DrawableAsset::from_bytes("legacy.ydr", &bytes)?;
                d.mesh.assert_not_simple_geometry();
                let textures = FixtureAsset::demo_complex_prop().scene.textures;
                openrage_assets::FixtureScene {
                    name: d.name,
                    mesh: d.mesh,
                    materials: d.materials,
                    textures,
                    orkb_ids: d.orkb_ids,
                }
            }
            // OpenRAGE synthetic skinned demo. GPU skin runs after the renderer is created.
            "skin" => {
                let mut scene = FixtureAsset::demo_complex_prop().scene;
                scene.name = "demo_gpu_skin".into();
                scene.orkb_ids.push("beh.skinning-gpu".into());
                scene
            }
            other => {
                anyhow::bail!(
                    "unknown demo '{other}' (prop|torus|sphere|vertex-pack|legacy|skin|block)"
                )
            }
        });
    }

    let Some(path) = path else {
        return Ok(FixtureAsset::demo_complex_prop().scene);
    };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "json" | "orasset" => Ok(FixtureAsset::read_path(path)?.scene),
        "ydr" => {
            let data = std::fs::read(path)?;
            let d = DrawableAsset::from_bytes(
                path.file_name().and_then(|s| s.to_str()).unwrap_or("ydr"),
                &data,
            )?;
            d.mesh.assert_not_simple_geometry();
            Ok(openrage_assets::FixtureScene {
                name: d.name,
                mesh: d.mesh,
                materials: d.materials,
                textures: d.textures,
                orkb_ids: d.orkb_ids,
            })
        }
        "ytd" => {
            let data = std::fs::read(path)?;
            let dict = TextureDictionaryAsset::from_bytes(
                path.file_name().and_then(|s| s.to_str()).unwrap_or("ytd"),
                &data,
            )?;
            let mut scene = FixtureAsset::demo_complex_prop().scene;
            if let Some(t) = dict.textures.first() {
                scene.textures = dict.textures.clone();
                if let Some(m) = scene.materials.first_mut() {
                    m.diffuse_texture = Some(t.name.clone());
                }
            }
            scene.orkb_ids.extend(dict.orkb_ids);
            Ok(scene)
        }
        _ => anyhow::bail!("unsupported extension .{ext}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_demo_clip_changes_the_skin_pose() {
        let (start, _) = synthetic_demo_animated_rig(0.0);
        let (middle, _) = synthetic_demo_animated_rig(0.5);
        assert_ne!(start[0].to_cols_array(), middle[0].to_cols_array());
        assert_ne!(start[2].to_cols_array(), middle[2].to_cols_array());
    }

    #[test]
    fn authored_demo_clip_loops_deterministically() {
        let (a, _) = synthetic_demo_animated_rig(0.25);
        let (b, _) = synthetic_demo_animated_rig(1.25);
        assert_eq!(a[1].to_cols_array(), b[1].to_cols_array());
    }
}
