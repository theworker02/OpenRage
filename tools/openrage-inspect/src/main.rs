// The inspector has a flashlight and a deeply unhealthy interest in offsets.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

mod traffic_replay;
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use openrage_animation::{IndependentClip, TrsKey, validate_drawable_skin};
use openrage_assets::{
    AssetKind, DrawableAsset, DrawableDictionaryAsset, FixtureAsset, FragmentAsset, ParsedDrawable,
    ParsedSkeleton, SkinStreams, TextureDictionaryAsset, parse_drawable,
};
use openrage_interop::{GltfExportOptions, GltfExportRequest, write_glb};
use openrage_math::Vec3;
use openrage_rpf::RpfArchive;
use openrage_rsc::ResourceFile;
use openrage_runtime::{
    CinematicContext, CinematicTarget, Engine, EngineConfig, InputSnapshot, LiveEditRegistry,
    StaticCameraProbe, TuneValue,
};
use openrage_streaming::{StreamingBudget, StreamingSystem};
use openrage_vfs::VirtualFs;
use openrage_world::{
    VehicleMetaDocument, WorldBlockFixture, WorldStreamer, candidates_from_report,
    default_asset_root_for, import_yft_fragment, stream_place_world_vfs,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(
    name = "openrage",
    about = "OpenRage — clean-room Rage-compatible tools & runtime",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Info {
        archive: PathBuf,
    },
    List {
        archive: PathBuf,
        #[arg(default_value = "")]
        path: String,
        #[arg(short, long)]
        recursive: bool,
    },
    Extract {
        archive: PathBuf,
        #[arg(required_unless_present = "all")]
        path: Option<String>,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        all: bool,
    },
    Probe {
        file: PathBuf,
    },
    Runtime {
        archives: Vec<PathBuf>,
    },
    /// Structural skin/skeleton checks on a user-supplied .ydr/.yft/.ydd (no data leaves the machine).
    ValidateSkin {
        file: PathBuf,
    },
    /// Resolve a world-block JSON fixture (YMAP + YTYP) to drawable/texture deps.
    ResolveWorld {
        /// Path to tests/fixtures/world/*.json (or any WorldBlockFixture JSON)
        file: PathBuf,
    },
    /// Sector-grid + LOD residency report for a world-block fixture (`sys.streaming-budgets`).
    StreamWorld {
        /// Path to a WorldBlockFixture JSON
        file: PathBuf,
        /// Camera X,Y,Z (comma-separated)
        #[arg(long, default_value = "0,0,0")]
        camera: String,
        /// Sector cell size in metres
        #[arg(long, default_value_t = 64.0)]
        cell_size: f32,
        /// Chebyshev sector rings around the camera cell
        #[arg(long, default_value_t = 1)]
        sector_ring: i32,
        /// Max resident entities
        #[arg(long, default_value_t = 256)]
        max_entities: usize,
        /// Also load/unload drawable fixtures for resident entities (`sys.streaming-load`)
        #[arg(long)]
        load: bool,
        /// Load via VFS loose mount of this directory (instead of direct asset root)
        #[arg(long)]
        vfs_loose: Option<PathBuf>,
        /// Mount an unencrypted/OPEN .rpf into the VFS (repeatable; used with --load)
        #[arg(long)]
        vfs_rpf: Vec<PathBuf>,
    },
    /// Export normalized assets to glTF 2.0 binary (.glb) for Blender / Unreal / Unity.
    ExportGltf {
        /// Input: .ydr / .orasset.json, or omit with --demo
        file: Option<PathBuf>,
        /// Built-in demo: prop | skin
        #[arg(long)]
        demo: Option<String>,
        /// Output .glb path
        #[arg(short, long)]
        out: PathBuf,
        /// Keep Z-up (skip the OpenRage_YUp root rotation)
        #[arg(long)]
        z_up: bool,
        /// Do not embed PNG textures
        #[arg(long)]
        no_textures: bool,
    },
    /// Step an OpenRage capsule character against YBN fixture AABBs (`beh.aabb-character-controller`).
    SimCharacter {
        /// Bounds JSON (default: openrage_block_bounds fixture)
        #[arg(long)]
        bounds: Option<PathBuf>,
        /// Start feet position X,Y,Z
        #[arg(long, default_value = "-1,2,0.5")]
        start: String,
        /// Wish direction X,Y (planar); Z ignored
        #[arg(long, default_value = "1,0")]
        wish: String,
        /// Simulation seconds
        #[arg(long, default_value_t = 2.0)]
        seconds: f32,
        /// Fixed step Hz
        #[arg(long, default_value_t = 60.0)]
        hz: f32,
        /// Jump on first grounded frame
        #[arg(long)]
        jump: bool,
    },
    /// Step an OpenRage arcade AABB vehicle (`beh.aabb-vehicle-controller`).
    SimVehicle {
        #[arg(long)]
        bounds: Option<PathBuf>,
        /// Start center X,Y,Z
        #[arg(long, default_value = "-2,2,0.45")]
        start: String,
        /// Initial yaw radians (π/2 faces +X)
        #[arg(long, default_value_t = std::f32::consts::FRAC_PI_2)]
        yaw: f32,
        /// Throttle in [-1, 1]
        #[arg(long, default_value_t = 1.0)]
        throttle: f32,
        /// Steer in [-1, 1]
        #[arg(long, default_value_t = 0.0)]
        steer: f32,
        #[arg(long, default_value_t = 2.0)]
        seconds: f32,
        #[arg(long, default_value_t = 60.0)]
        hz: f32,
    },
    /// Run a synthetic OpenRage script IR JSON fixture (`sys.script-vm`).
    RunScript {
        /// Path to tests/fixtures/scripts/*.json
        file: PathBuf,
        /// Simulated seconds
        #[arg(long, default_value_t = 1.0)]
        seconds: f32,
        /// Fixed step Hz
        #[arg(long, default_value_t = 60.0)]
        hz: f32,
        /// Max IR ops per tick
        #[arg(long, default_value_t = 256)]
        max_ops: usize,
    },
    /// Compile an internal OpenScript source file into synthetic IR and optionally run it.
    CompileScript {
        /// Path to an OpenRage-authored .ors source file
        file: PathBuf,
        /// Run the compiled program after static validation
        #[arg(long)]
        run: bool,
        /// Simulated seconds when --run is set
        #[arg(long, default_value_t = 1.0)]
        seconds: f32,
        /// Fixed step Hz when --run is set
        #[arg(long, default_value_t = 60.0)]
        hz: f32,
        /// Max IR ops per tick when --run is set
        #[arg(long, default_value_t = 256)]
        max_ops: usize,
    },
    /// Import the supported named-field subset of an XML vehicle metadata file.
    ImportVehicleMeta {
        file: PathBuf,
    },
    /// Import documented legacy YFT physics-child anchors into an OpenRage binding.
    ImportYft {
        file: PathBuf,
        /// OpenRage-owned archetype name that receives the imported anchors.
        #[arg(long)]
        archetype: String,
    },
    /// Inspect, batch-edit, save, or load validated local live-tuning values.
    LiveEdit {
        /// Apply `id=value`; repeat for an atomic batch.
        #[arg(long)]
        set: Vec<String>,
        /// Load a versioned local JSON preset before applying --set values.
        #[arg(long)]
        load: Option<PathBuf>,
        /// Write the resulting state as a versioned local JSON preset.
        #[arg(long)]
        save: Option<PathBuf>,
        #[arg(long, default_value = "cli-preset")]
        preset_name: String,
    },
    /// Simulate the original OpenRage idle/manual cinematic policy with optional static bounds.
    SimCinematic {
        /// Semantic YBN JSON fixture. Omit for an empty scene.
        #[arg(long)]
        bounds: Option<PathBuf>,
        /// Camera focus in world coordinates (x,y,z).
        #[arg(long, default_value = "0,0,0", allow_hyphen_values = true)]
        anchor: String,
        #[arg(long, default_value_t = 30.0)]
        idle_seconds: f32,
        #[arg(long, default_value_t = 31.0)]
        seconds: f32,
        #[arg(long, default_value_t = 10.0)]
        hz: f32,
        #[arg(long)]
        manual: bool,
        #[arg(long)]
        on_path: bool,
    },
    /// Step OpenRage clock + weather (`sys.weather-time`).
    SimWeather(WeatherArgs),
    /// Move an authored responder towards a fixed incident with optional static obstacles.
    SimIncident(IncidentArgs),
    /// Replay an authored road network and its traffic at 60 Hz.
    SimTraffic {
        /// Path to an OpenRage traffic scene in JSON.
        scene: PathBuf,
        #[arg(long,default_value_t=20,value_parser=clap::value_parser!(u16).range(0..=300))]
        seconds: u16,
        /// Close a junction before departure. Repeat to close more.
        #[arg(long)]
        close: Vec<u16>,
        /// Write a standalone offline animated replay to a new file (up to 60 seconds).
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Inspect one local wanted report and its dispatch eligibility.
    SimWanted {
        #[arg(long, default_value_t = 1)]
        level: u8,
        #[arg(long, default_value_t = 5)]
        cap: u8,
        /// Police service ID (1 patrol, 2 helicopter, 4 SWAT car, 6 riders, 8 roadblock, 13 SWAT helicopter, 14 boat).
        #[arg(long, default_value_t = 1)]
        service: u8,
        /// Use a 15-second response instead of 5 seconds.
        #[arg(long)]
        delayed: bool,
        /// Disable dispatch for the local player.
        #[arg(long)]
        no_dispatch: bool,
        #[arg(long, default_value_t = 5.0)]
        seconds: f32,
    },
}

#[derive(Debug, clap::Args)]
struct IncidentArgs {
    /// Route around static boxes on a level plane (up to 16 solids).
    #[arg(long)]
    detour: bool,
    /// OpenRage JSON collision fixture. Volumes ending in _proxy are ignored.
    #[arg(long)]
    bounds: Option<PathBuf>,
    #[arg(long, default_value = "0,0,0", allow_hyphen_values = true)]
    start: String,
    #[arg(long, default_value = "30,0,0", allow_hyphen_values = true)]
    target: String,
    /// Police service ID from sim-wanted.
    #[arg(long, default_value_t = 1)]
    service: u8,
    /// World units per second.
    #[arg(long, default_value_t = 10.0)]
    speed: f32,
    #[arg(long, default_value_t = 2.0)]
    radius: f32,
    #[arg(long, default_value_t = 3.0)]
    seconds: f32,
}

#[derive(Debug, clap::Args)]
struct WeatherArgs {
    #[arg(long, default_value_t = 12)]
    hour: u32,
    #[arg(long, default_value_t = 0)]
    minute: u32,
    #[arg(long, default_value_t = 0)]
    second: u32,
    /// Signed game seconds applied before stepping.
    #[arg(long, allow_negative_numbers = true, default_value_t = 0)]
    add_seconds: i32,
    /// Freeze time of day while the forecast changes.
    #[arg(long)]
    paused: bool,
    /// Real seconds to reach the target (default 5).
    #[arg(long, conflicts_with = "now")]
    blend_seconds: Option<f32>,
    /// Target weather name (CLEAR, RAIN, FOG, …)
    #[arg(long, default_value = "RAIN")]
    weather: String,
    /// Instant snap instead of blend
    #[arg(long)]
    now: bool,
    #[arg(long, default_value_t = 30.0)]
    seconds: f32,
    #[arg(long, default_value_t = 10.0)]
    hz: f32,
    /// Game hours per real second (default matches runtime 1/60)
    #[arg(long, default_value_t = 0.016_666_668)]
    time_scale: f32,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    match Cli::parse().command {
        Commands::Info { archive } => cmd_info(archive),
        Commands::List {
            archive,
            path,
            recursive,
        } => cmd_list(archive, path, recursive),
        Commands::Extract {
            archive,
            path,
            out,
            all,
        } => cmd_extract(archive, path, out, all),
        Commands::Probe { file } => cmd_probe(file),
        Commands::Runtime { archives } => cmd_runtime(archives),
        Commands::ValidateSkin { file } => cmd_validate_skin(file),
        Commands::ResolveWorld { file } => cmd_resolve_world(file),
        Commands::StreamWorld {
            file,
            camera,
            cell_size,
            sector_ring,
            max_entities,
            load,
            vfs_loose,
            vfs_rpf,
        } => cmd_stream_world(
            file,
            camera,
            cell_size,
            sector_ring,
            max_entities,
            load,
            vfs_loose,
            vfs_rpf,
        ),
        Commands::ExportGltf {
            file,
            demo,
            out,
            z_up,
            no_textures,
        } => cmd_export_gltf(file, demo, out, z_up, no_textures),
        Commands::SimCharacter {
            bounds,
            start,
            wish,
            seconds,
            hz,
            jump,
        } => cmd_sim_character(bounds, start, wish, seconds, hz, jump),
        Commands::SimVehicle {
            bounds,
            start,
            yaw,
            throttle,
            steer,
            seconds,
            hz,
        } => cmd_sim_vehicle(bounds, start, yaw, throttle, steer, seconds, hz),
        Commands::RunScript {
            file,
            seconds,
            hz,
            max_ops,
        } => cmd_run_script(file, seconds, hz, max_ops),
        Commands::CompileScript {
            file,
            run,
            seconds,
            hz,
            max_ops,
        } => cmd_compile_script(file, run, seconds, hz, max_ops),
        Commands::ImportVehicleMeta { file } => cmd_import_vehicle_meta(file),
        Commands::ImportYft { file, archetype } => cmd_import_yft(file, archetype),
        Commands::LiveEdit {
            set,
            load,
            save,
            preset_name,
        } => cmd_live_edit(set, load, save, preset_name),
        Commands::SimCinematic {
            idle_seconds,
            seconds,
            hz,
            manual,
            on_path,
            bounds,
            anchor,
        } => cmd_sim_cinematic(idle_seconds, seconds, hz, manual, on_path, bounds, &anchor),
        Commands::SimTraffic {
            scene,
            seconds,
            close,
            html,
        } => cmd_sim_traffic(scene, seconds, close, html),
        Commands::SimIncident(args) => cmd_sim_incident(args),
        Commands::SimWeather(args) => cmd_sim_weather(args),
        Commands::SimWanted {
            level,
            cap,
            service,
            delayed,
            no_dispatch,
            seconds,
        } => {
            use openrage_runtime::{PoliceService, WantedSystem};
            if !seconds.is_finite() || seconds < 0.0 {
                bail!("expected finite nonnegative elapsed seconds");
            }
            let service = PoliceService::try_from(service).map_err(anyhow::Error::msg)?;
            let mut wanted = WantedSystem::default();
            wanted.set_maximum(cap).map_err(anyhow::Error::msg)?;
            wanted.enable_player_dispatch(!no_dispatch);
            wanted
                .report(level, delayed, service)
                .map_err(anyhow::Error::msg)?;
            wanted.apply_now();
            wanted.tick(seconds);
            let state = if wanted.level() == 0 {
                "clear"
            } else if no_dispatch {
                "disabled"
            } else if wanted.take_dispatch().is_some() {
                "ready"
            } else {
                "waiting"
            };
            println!(
                "t={seconds:.3} stars={} service={service:?} dispatch={state}",
                wanted.level()
            );
            Ok(())
        }
    }
}

fn cmd_sim_cinematic(
    idle_seconds: f32,
    seconds: f32,
    hz: f32,
    manual: bool,
    on_path: bool,
    bounds: Option<PathBuf>,
    anchor: &str,
) -> Result<()> {
    let anchor = parse_vec3(anchor)?;
    if ![anchor.x, anchor.y, anchor.z, idle_seconds, seconds, hz]
        .into_iter()
        .all(f32::is_finite)
        || seconds < 0.0
        || !(4.0..=1000.0).contains(&hz)
        || seconds * hz > 1_000_000.0
    {
        bail!("expected finite coordinates and timing, 4..1000 Hz and 0..1000000 simulation steps");
    }
    let mut engine = Engine::new(EngineConfig::default());
    if let Some(path) = bounds {
        let doc = openrage_world::YbnDocument::from_path(&path)
            .with_context(|| format!("reading bounds {}", path.display()))?;
        engine.physics.load_ybn_fixture(doc);
    }
    let probe = StaticCameraProbe::from_physics(&engine.physics).map_err(anyhow::Error::msg)?;
    engine
        .apply_live_edit(
            "cinematic.idle-seconds",
            TuneValue::Float(idle_seconds.clamp(1.0, 600.0)),
        )
        .map_err(|error| anyhow::anyhow!(error))?;
    let context = CinematicContext {
        on_path,
        ..Default::default()
    };
    if manual {
        engine.cinematic.request_manual(context);
    }
    let dt = 1.0 / hz;
    let steps = (seconds * hz).ceil() as usize;
    let target = CinematicTarget {
        anchor,
        velocity: Vec3::ZERO,
        forward: Vec3::new(0.0, 1.0, 0.0),
    };
    let mut frame = engine.tick_cinematic(0.0, InputSnapshot::default(), context, target, &probe);
    for step in 0..steps {
        let elapsed = (seconds - step as f32 / hz).clamp(0.0, dt);
        frame = engine.tick_cinematic(elapsed, InputSnapshot::default(), context, target, &probe);
    }
    println!(
        "state={:?} blend={:.2} hud_opacity={:.2} letterbox={:.2}",
        frame.state, frame.blend, frame.hud_opacity, frame.letterbox
    );
    if let Some(shot) = frame.shot {
        println!(
            "shot={:?} eye=({:.1},{:.1},{:.1})",
            shot.kind, shot.eye.x, shot.eye.y, shot.eye.z
        );
    }
    println!(
        "auto_cruise={} ORKB: sys.cinematic-director",
        frame.auto_cruise.is_some()
    );
    Ok(())
}

fn cmd_live_edit(
    set: Vec<String>,
    load: Option<PathBuf>,
    save: Option<PathBuf>,
    preset_name: String,
) -> Result<()> {
    let mut engine = Engine::new(EngineConfig::default());
    if let Some(path) = load {
        let preset =
            LiveEditRegistry::read_preset(&path).map_err(|error| anyhow::anyhow!(error))?;
        engine
            .apply_live_edit_preset(&preset)
            .map_err(|error| anyhow::anyhow!(error))?;
    }
    let mut edits = Vec::new();
    for change in set {
        let (id, raw) = change.split_once('=').context("--set must be id=value")?;
        let property = engine
            .live_edit
            .property(id)
            .context("unknown live-edit property")?;
        let value = match &property.value {
            TuneValue::Bool(_) => TuneValue::Bool(raw.parse().context("expected true or false")?),
            TuneValue::Float(_) => TuneValue::Float(raw.parse().context("expected a float")?),
            TuneValue::Choice(_) => TuneValue::Choice(raw.into()),
        };
        edits.push((id.to_owned(), value));
    }
    engine
        .apply_live_edit_batch(&edits)
        .map_err(|error| anyhow::anyhow!(error))?;
    if let Some(path) = save {
        let preset = engine.live_edit.preset(preset_name);
        LiveEditRegistry::write_preset(&path, &preset).map_err(|error| anyhow::anyhow!(error))?;
        println!("saved {}", path.display());
    }
    let snapshot = engine.live_edit.snapshot();
    println!(
        "revision={} overlays={:?}",
        snapshot.revision, snapshot.overlays
    );
    for property in snapshot.properties {
        println!(
            "{} [{}] {:?} live_safe={}",
            property.id, property.group, property.value, property.live_safe
        );
    }
    println!("ORKB: sys.live-edit");
    for event in engine.live_edit.audit() {
        println!(
            "audit revision={} {}={:?}",
            event.revision, event.id, event.value
        );
    }
    Ok(())
}

fn cmd_import_vehicle_meta(file: PathBuf) -> Result<()> {
    let document = VehicleMetaDocument::from_path(&file)
        .with_context(|| format!("importing vehicle metadata {}", file.display()))?;
    println!("vehicles={}", document.vehicles.len());
    for vehicle in document.vehicles {
        println!(
            "  model={} handling={} layout={} class={} audio={}",
            vehicle.model_name,
            vehicle.handling_name.as_deref().unwrap_or("-"),
            vehicle.layout_name.as_deref().unwrap_or("-"),
            vehicle.vehicle_class.as_deref().unwrap_or("-"),
            vehicle.audio_name.as_deref().unwrap_or("-"),
        );
    }
    println!("ORKB: fmt.vehicle-meta-xml");
    Ok(())
}

fn cmd_import_yft(file: PathBuf, archetype: String) -> Result<()> {
    let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let imported = import_yft_fragment(archetype, &bytes)
        .with_context(|| format!("importing YFT {}", file.display()))?;
    println!(
        "fragment={} anchors={}",
        imported.binding.fragment_ref,
        imported.binding.bones.len()
    );
    for bone in &imported.binding.bones {
        let translation = bone.local_offset.translation();
        println!(
            "  {} at ({:.3}, {:.3}, {:.3})",
            bone.name, translation.x, translation.y, translation.z
        );
    }
    println!("ORKB: {}", imported.source_orkb_ids.join(", "));
    Ok(())
}

fn cmd_resolve_world(file: PathBuf) -> Result<()> {
    let fixture = WorldBlockFixture::from_path(&file)
        .with_context(|| format!("loading world fixture {}", file.display()))?;
    let report = fixture
        .resolve()
        .with_context(|| format!("resolving {}", file.display()))?;
    println!(
        "ymap={} entities={}",
        report.ymap_name,
        report.entities.len()
    );
    println!("ORKB: {}", report.orkb_ids.join(", "));
    for e in &report.entities {
        println!(
            "  [{}] archetype={} type={:?} lod={:.1} deps={}",
            e.entity_index,
            e.archetype_name,
            e.asset_type,
            e.lod_dist,
            e.dependencies.len()
        );
        for d in &e.dependencies {
            println!("      - {:?} {}", d.kind, d.name);
        }
    }
    println!("unique_dependencies={}:", report.unique_dependencies.len());
    for d in &report.unique_dependencies {
        println!("  {:?} {}", d.kind, d.name);
    }
    Ok(())
}

fn parse_vec3(s: &str) -> Result<Vec3> {
    let parts: Vec<_> = s.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        bail!("expected x,y,z (got '{s}')");
    }
    Ok(Vec3::new(
        parts[0].parse()?,
        parts[1].parse()?,
        parts[2].parse()?,
    ))
}

fn parse_vec2_xy(s: &str) -> Result<Vec3> {
    let parts: Vec<_> = s.split(',').map(str::trim).collect();
    if parts.len() != 2 {
        bail!("wish must be x,y (got '{s}')");
    }
    Ok(Vec3::new(parts[0].parse()?, parts[1].parse()?, 0.0))
}

fn default_block_bounds() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/world/openrage_block_bounds.json")
}

fn cmd_sim_character(
    bounds: Option<PathBuf>,
    start: String,
    wish: String,
    seconds: f32,
    hz: f32,
    jump: bool,
) -> Result<()> {
    use openrage_physics::PhysicsSystem;
    use openrage_world::YbnDocument;

    let path = bounds.unwrap_or_else(default_block_bounds);
    let doc = YbnDocument::from_path(&path)
        .with_context(|| format!("reading bounds {}", path.display()))?;
    let mut phys = PhysicsSystem::default();
    phys.load_ybn_fixture(doc);
    phys.vehicle.position = Vec3::new(-5.0, -5.0, 0.45);
    phys.character.position = parse_vec3(&start)?;
    let wish_xy = parse_vec2_xy(&wish)?;
    let hz = hz.max(1.0);
    let dt = 1.0 / hz;
    let steps = ((seconds.max(0.0) * hz).ceil() as usize).max(1);
    let mut jumped = false;
    let mut last = phys.step_character(Vec3::ZERO, false, 0.0, &[]);
    for i in 0..steps {
        let do_jump = jump && !jumped && phys.character.on_ground;
        if do_jump {
            jumped = true;
        }
        last = phys.step_character(wish_xy, do_jump, dt, &[]);
        if i == 0 || i + 1 == steps || i % (hz as usize).max(1) == 0 {
            println!(
                "t={:.2} pos=({:.3},{:.3},{:.3}) vel=({:.2},{:.2},{:.2}) ground={} hits={}",
                (i as f32 + 1.0) * dt,
                last.position[0],
                last.position[1],
                last.position[2],
                last.velocity[0],
                last.velocity[1],
                last.velocity[2],
                last.on_ground,
                last.hits
            );
        }
    }
    println!(
        "solids={} (skipped *_proxy) ORKB: {}",
        phys.solid_aabbs().len(),
        last.orkb_ids.join(", ")
    );
    Ok(())
}

fn cmd_sim_traffic(
    scene: PathBuf,
    seconds: u16,
    close: Vec<u16>,
    html: Option<PathBuf>,
) -> Result<()> {
    use std::io::Read;
    let mut raw = String::new();
    std::fs::File::open(&scene)
        .with_context(|| format!("opening {}", scene.display()))?
        .take(1_048_577)
        .read_to_string(&mut raw)
        .with_context(|| format!("reading {}", scene.display()))?;
    let mut engine = Engine::new(Default::default());
    engine.traffic = openrage_runtime::TrafficSystem::from_json(&raw)?;
    for node in close {
        engine.traffic.set_node_enabled(node, false)?;
    }
    if engine.traffic.drivers().next().is_none() {
        bail!("traffic replay needs at least one vehicle");
    }
    let mut replay = html
        .as_ref()
        .map(|path| traffic_replay::Replay::new(path, seconds, &engine.traffic))
        .transpose()?;
    for second in 0..=seconds {
        if let Some(recording) = &mut replay {
            if second > 0 {
                for _ in 0..20 {
                    engine.tick_gameplay(0.05);
                    recording.capture(&engine.traffic);
                }
            }
        } else if second > 0 {
            engine.tick_gameplay(1.);
        }
        for car in engine.traffic.drivers() {
            let p = car.body.position;
            let next = car
                .next_node()
                .map_or_else(|| "-".to_string(), |n| n.to_string());
            println!(
                "t={second} car={} node={} next={next} state={:?} xy={:.2},{:.2} yaw={:.2} speed={:.2} lane={:?} passes={} yield_ticks={}",
                car.id,
                car.node,
                car.state,
                p.x,
                p.y,
                car.body.yaw,
                car.body.speed,
                car.lane,
                car.overtakes,
                car.yield_ticks
            );
        }
    }
    if let Some(r) = replay {
        r.finish()?;
    }
    Ok(())
}

fn cmd_sim_incident(args: IncidentArgs) -> Result<()> {
    use openrage_runtime::{IncidentTarget, PoliceService};
    use openrage_world::{AssetType, RuntimeArchetype};
    let start = parse_vec3(&args.start)?;
    let target = parse_vec3(&args.target)?;
    let service = PoliceService::try_from(args.service).map_err(anyhow::Error::msg)?;
    if !(0.0..=3600.0).contains(&args.seconds) {
        bail!("elapsed seconds must be in 0..=3600");
    }
    let mut engine = Engine::new(Default::default());
    if let Some(path) = args.bounds {
        let bounds = openrage_world::YbnDocument::from_path(&path)
            .with_context(|| format!("reading bounds {}", path.display()))?;
        engine.physics.load_ybn_fixture(bounds);
        StaticCameraProbe::from_physics(&engine.physics).map_err(anyhow::Error::msg)?;
    }
    engine
        .world
        .live_entities
        .register_archetype(RuntimeArchetype::new(
            "fixture_responder",
            AssetType::Fragment,
        ))
        .context("registering synthetic responder")?;
    let id = engine.create_incident(IncidentTarget::Point(target), args.radius, service, 1)?;
    engine.set_incident_detours(id, args.detour)?;
    let unit = engine.spawn_responder(id, service, "fixture_responder", start, args.speed)?;
    // With a stationary goal a single step covers the whole interval.
    if args.seconds > 0.0 {
        engine.tick_gameplay(args.seconds);
    }
    if args.detour {
        match engine
            .incident(id)
            .and_then(|incident| incident.route_state(unit))
        {
            Some(state) => println!("route={state:?}"),
            None => println!("route=Pending"),
        }
    }
    let p = engine
        .world
        .live_entities
        .entity(unit)
        .context("responder disappeared")?
        .transform
        .translation();
    let distance = (f64::from(target.x) - f64::from(p.x))
        .hypot(f64::from(target.y) - f64::from(p.y))
        .hypot(f64::from(target.z) - f64::from(p.z));
    println!(
        "service={service:?} t={:.3} position={:.3},{:.3},{:.3} distance={distance:.3}",
        args.seconds, p.x, p.y, p.z
    );
    Ok(())
}

fn cmd_sim_weather(args: WeatherArgs) -> Result<()> {
    use openrage_runtime::{WeatherKind, WeatherSystem};
    let WeatherArgs {
        hour,
        minute,
        second,
        add_seconds,
        paused,
        blend_seconds,
        weather,
        now,
        seconds,
        hz,
        time_scale,
    } = args;
    if hour >= 24 || minute >= 60 || second >= 60 {
        bail!("expected a clock from 00:00:00 through 23:59:59");
    }
    if !seconds.is_finite()
        || seconds < 0.0
        || !time_scale.is_finite()
        || !(1.0..=1000.0).contains(&hz)
        || f64::from(seconds) * f64::from(hz) > 1_000_000.0
    {
        bail!("expected finite timing, 1..1000 Hz and 0..1000000 simulation steps");
    }
    let kind =
        WeatherKind::parse(&weather).with_context(|| format!("unknown weather `{weather}`"))?;
    let mut w = WeatherSystem {
        time_scale,
        paused,
        ..Default::default()
    };
    w.set_clock(hour, minute, second);
    w.add_to_clock_time(0, 0, add_seconds);
    w.blend_over(
        kind,
        if now {
            0.0
        } else {
            blend_seconds.unwrap_or(5.0)
        },
    )
    .map_err(anyhow::Error::msg)?;

    let duration = f64::from(seconds);
    let hz = f64::from(hz);
    let steps = (duration * hz).ceil() as usize;
    let mut elapsed = 0.0;
    let mut next_report = 0.0;
    for i in 0..=steps {
        let end = (i as f64 / hz).min(duration);
        if i > 0 {
            w.tick((end - elapsed) as f32);
        }
        elapsed = end;
        if elapsed >= next_report || i == steps {
            next_report += 1.0;
            println!(
                "t={elapsed:.3} clock={:02}:{:02}:{:02} weather={} blend={:.2} -> {}",
                w.hour(),
                w.minute(),
                w.second(),
                w.current,
                w.transition,
                w.next
            );
        }
    }
    println!("active={} ORKB: sys.weather-time", w.active_weather());
    Ok(())
}

fn cmd_run_script(file: PathBuf, seconds: f32, hz: f32, max_ops: usize) -> Result<()> {
    use openrage_script::ScriptProgram;

    let program = ScriptProgram::from_path(&file)
        .map_err(|e| anyhow::anyhow!("loading script {}: {e}", file.display()))?;
    run_script_program(program, seconds, hz, max_ops)
}

fn cmd_compile_script(
    file: PathBuf,
    run: bool,
    seconds: f32,
    hz: f32,
    max_ops: usize,
) -> Result<()> {
    use openrage_script::{ScriptSystem, compile_openscript};

    let source = std::fs::read_to_string(&file)
        .with_context(|| format!("reading OpenScript source {}", file.display()))?;
    let sys = ScriptSystem::new().map_err(|e| anyhow::anyhow!("native host: {e}"))?;
    let program = compile_openscript(&source, &sys.host.registry)
        .map_err(|e| anyhow::anyhow!("compiling {}: {e}", file.display()))?;
    println!(
        "compiled OpenScript program={} ir_ops={} ORKB: {}",
        program.name,
        program.code.len(),
        program.orkb_ids.join(", ")
    );
    if run {
        run_script_program(program, seconds, hz, max_ops)?;
    }
    Ok(())
}

fn run_script_program(
    program: openrage_script::ScriptProgram,
    seconds: f32,
    hz: f32,
    max_ops: usize,
) -> Result<()> {
    use openrage_script::{ScriptSystem, ThreadState};

    let orkb = program.orkb_ids.clone();
    let name = program.name.clone();
    let mut sys = ScriptSystem::new().map_err(|e| anyhow::anyhow!("native host: {e}"))?;
    sys.load(program);

    let hz = hz.max(1.0);
    let dt_ms = ((1000.0 / hz).round() as u32).max(1);
    let steps = ((seconds.max(0.0) * hz).ceil() as usize).max(1);
    for i in 0..steps {
        if let Err(e) = sys.tick_ms(dt_ms, max_ops) {
            println!("fault at step {i}: {e}");
            break;
        }
        if matches!(
            sys.thread_state(),
            Some(ThreadState::Halted | ThreadState::Faulted) | None
        ) {
            break;
        }
    }
    println!(
        "script={name} state={:?} ticks={} ORKB: {}",
        sys.thread_state(),
        sys.ticks,
        orkb.join(", ")
    );
    for line in sys.host_log() {
        println!("  native: {line}");
    }
    Ok(())
}

fn cmd_sim_vehicle(
    bounds: Option<PathBuf>,
    start: String,
    yaw: f32,
    throttle: f32,
    steer: f32,
    seconds: f32,
    hz: f32,
) -> Result<()> {
    use openrage_physics::PhysicsSystem;
    use openrage_world::YbnDocument;

    let path = bounds.unwrap_or_else(default_block_bounds);
    let doc = YbnDocument::from_path(&path)
        .with_context(|| format!("reading bounds {}", path.display()))?;
    let mut phys = PhysicsSystem::default();
    phys.load_ybn_fixture(doc);
    phys.vehicle.position = parse_vec3(&start)?;
    phys.vehicle.yaw = yaw;
    let hz = hz.max(1.0);
    let dt = 1.0 / hz;
    let steps = ((seconds.max(0.0) * hz).ceil() as usize).max(1);
    let mut last = phys.step_vehicle(0.0, 0.0, 0.0, &[]);
    for i in 0..steps {
        last = phys.step_vehicle(throttle, steer, dt, &[]);
        if i == 0 || i + 1 == steps || i % (hz as usize).max(1) == 0 {
            println!(
                "t={:.2} pos=({:.3},{:.3},{:.3}) yaw={:.2} speed={:.2} ground={} hits={}",
                (i as f32 + 1.0) * dt,
                last.position[0],
                last.position[1],
                last.position[2],
                last.yaw,
                last.speed,
                last.on_ground,
                last.hits
            );
        }
    }
    println!(
        "solids={} ORKB: {}",
        phys.solid_aabbs().len(),
        last.orkb_ids.join(", ")
    );
    Ok(())
}

fn cmd_stream_world(
    file: PathBuf,
    camera: String,
    cell_size: f32,
    sector_ring: i32,
    max_entities: usize,
    load: bool,
    vfs_loose: Option<PathBuf>,
    vfs_rpf: Vec<PathBuf>,
) -> Result<()> {
    let fixture = WorldBlockFixture::from_path(&file)
        .with_context(|| format!("loading world fixture {}", file.display()))?;
    let report = fixture
        .resolve()
        .with_context(|| format!("resolving {}", file.display()))?;
    let cam = parse_vec3(&camera)?;

    let mut streaming = StreamingSystem {
        grid: openrage_streaming::SectorGrid::new(cell_size),
        sector_ring,
        budget: StreamingBudget {
            max_entities,
            ..StreamingBudget::default()
        },
        ..StreamingSystem::default()
    };

    if load {
        let (placed, sp) = if vfs_loose.is_some() || !vfs_rpf.is_empty() {
            let mut vfs = VirtualFs::new();
            if let Some(loose) = vfs_loose {
                vfs.mount_loose("loose", &loose)
                    .with_context(|| format!("mount loose {}", loose.display()))?;
            } else {
                let root = default_asset_root_for(&file);
                vfs.mount_loose("loose", &root)
                    .with_context(|| format!("mount loose {}", root.display()))?;
            }
            for (i, rpf) in vfs_rpf.iter().enumerate() {
                let name = rpf
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("rpf{i}"));
                vfs.mount_rpf(&name, rpf)
                    .with_context(|| format!("mount rpf {}", rpf.display()))?;
            }
            stream_place_world_vfs(&file, Arc::new(vfs), cam, streaming)
                .with_context(|| format!("stream-load vfs {}", file.display()))?
        } else {
            let root = default_asset_root_for(&file);
            let mut streamer = WorldStreamer::new(root, streaming);
            streamer
                .sync_place(&fixture, cam)
                .with_context(|| format!("stream-load {}", file.display()))?
        };
        println!(
            "ymap={} camera=({:.1},{:.1},{:.1}) sector={:?} ring={sector_ring} cell={cell_size}",
            report.ymap_name, cam.x, cam.y, cam.z, sp.residency.sector
        );
        println!(
            "resident={} loaded_assets={} evicted={} placed_meshes={} async_io={} async_fetched={} decode_blocking={} source={}",
            sp.residency.resident_entities,
            sp.loaded_assets,
            sp.evicted_assets,
            sp.placed_meshes,
            sp.async_io,
            sp.async_fetched,
            sp.decode_blocking,
            sp.byte_source
        );
        println!("ORKB: {}", sp.orkb_ids.join(", "));
        for d in &sp.residency.decisions {
            match d.reject {
                None => println!("  [{}] {} RESIDENT", d.entity_index, d.label),
                Some(r) => println!("  [{}] {} reject={r:?}", d.entity_index, d.label),
            }
        }
        println!(
            "placement drawable_instances={} placeholder_instances={}",
            placed.drawable_instances, placed.placeholder_instances
        );
        return Ok(());
    }

    let candidates = candidates_from_report(&report);
    let residency = streaming.update_residency(cam, &candidates);

    println!(
        "ymap={} camera=({:.1},{:.1},{:.1}) sector={:?} ring={sector_ring} cell={cell_size}",
        report.ymap_name, cam.x, cam.y, cam.z, residency.sector
    );
    println!(
        "resident entities={} drawables={} textures={}",
        residency.resident_entities, residency.resident_drawables, residency.resident_texture_dicts
    );
    println!("ORKB: {}", residency.orkb_ids.join(", "));
    for d in &residency.decisions {
        match d.reject {
            None => println!("  [{}] {} RESIDENT", d.entity_index, d.label),
            Some(r) => println!("  [{}] {} reject={r:?}", d.entity_index, d.label),
        }
    }
    Ok(())
}

fn cmd_export_gltf(
    file: Option<PathBuf>,
    demo: Option<String>,
    out: PathBuf,
    z_up: bool,
    no_textures: bool,
) -> Result<()> {
    let options = GltfExportOptions {
        y_up: !z_up,
        embed_textures: !no_textures,
    };

    match demo.as_deref() {
        Some("prop") => {
            let scene = FixtureAsset::demo_complex_prop().scene;
            write_glb(
                &out,
                &GltfExportRequest {
                    name: "demo_prop",
                    mesh: &scene.mesh,
                    materials: &scene.materials,
                    textures: &scene.textures,
                    skeleton: None,
                    skin: None,
                    bone_palette: None,
                    clips: &[],
                    options,
                },
            )?;
            println!(
                "wrote {} (demo prop, {} verts) — import in Blender/Unreal/Unity",
                out.display(),
                scene.mesh.vertices.len()
            );
            Ok(())
        }
        Some("skin") => {
            let scene = FixtureAsset::demo_complex_prop().scene;
            let n = scene.mesh.vertices.len();
            let streams = SkinStreams {
                indices: vec![[0, 1, 0, 0]; n],
                weights: vec![[200, 55, 0, 0]; n],
            };
            let palette = [0u16, 1];
            let skeleton = demo_two_bone_skeleton();
            let clip = demo_wave_clip();
            write_glb(
                &out,
                &GltfExportRequest {
                    name: "demo_skin",
                    mesh: &scene.mesh,
                    materials: &scene.materials,
                    textures: &scene.textures,
                    skeleton: Some(&skeleton),
                    skin: Some(&streams),
                    bone_palette: Some(&palette),
                    clips: &[clip],
                    options,
                },
            )?;
            println!(
                "wrote {} (OpenRAGE synthetic skin+clip, {} verts) — not retail data",
                out.display(),
                n
            );
            Ok(())
        }
        Some(other) => bail!("unknown --demo '{other}' (prop|skin)"),
        None => {
            let Some(path) = file else {
                bail!("pass a .ydr/.orasset.json path, or --demo prop|skin");
            };
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            match ext.as_str() {
                "json" | "orasset" => {
                    let asset = FixtureAsset::read_path(&path)?;
                    write_glb(
                        &out,
                        &GltfExportRequest {
                            name: &asset.scene.name,
                            mesh: &asset.scene.mesh,
                            materials: &asset.scene.materials,
                            textures: &asset.scene.textures,
                            skeleton: None,
                            skin: None,
                            bone_palette: None,
                            clips: &[],
                            options,
                        },
                    )?;
                }
                "ydr" => {
                    let data = std::fs::read(&path)?;
                    let d = DrawableAsset::from_bytes(
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("ydr"),
                        &data,
                    )?;
                    // Prefer parsed drawable graph for skin/skeleton when RSC.
                    let (skeleton, skin, palette) = if ResourceFile::is_rsc7(&data) {
                        let parsed = parse_drawable(&ResourceFile::parse(&data)?)?;
                        extract_skin_export(&parsed)
                    } else {
                        (None, None, None)
                    };
                    let skel_ref = skeleton.as_ref();
                    let skin_ref = skin.as_ref();
                    let pal_ref = palette.as_deref();
                    write_glb(
                        &out,
                        &GltfExportRequest {
                            name: &d.name,
                            mesh: &d.mesh,
                            materials: &d.materials,
                            textures: &d.textures,
                            skeleton: skel_ref,
                            skin: skin_ref,
                            bone_palette: pal_ref,
                            clips: &[],
                            options,
                        },
                    )?;
                }
                other => bail!("export-gltf supports .ydr / .orasset.json (got .{other})"),
            }
            println!("wrote {} from {}", out.display(), path.display());
            Ok(())
        }
    }
}

fn extract_skin_export(
    d: &ParsedDrawable,
) -> (
    Option<ParsedSkeleton>,
    Option<SkinStreams>,
    Option<Vec<u16>>,
) {
    let skeleton = d.skeleton.clone();
    let geom = d
        .lods
        .first()
        .and_then(|l| l.models.first())
        .and_then(|m| m.geometries.first());
    match geom {
        Some(g) if g.skin.is_some() && !g.bone_palette.is_empty() && skeleton.is_some() => {
            (skeleton, g.skin.clone(), Some(g.bone_palette.clone()))
        }
        _ => (skeleton, None, None),
    }
}

fn demo_two_bone_skeleton() -> ParsedSkeleton {
    use openrage_assets::ParsedBone;
    ParsedSkeleton {
        bones: vec![
            ParsedBone {
                name: "root".into(),
                rotation: [0.0, 0.0, 0.0, 1.0],
                translation: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                parent_index: -1,
                next_sibling: -1,
                flags: 0,
                index: 0,
                tag: 0,
            },
            ParsedBone {
                name: "spine".into(),
                rotation: [0.0, 0.0, 0.0, 1.0],
                translation: [0.0, 1.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                parent_index: 0,
                next_sibling: -1,
                flags: 0,
                index: 1,
                tag: 11816,
            },
        ],
        parent_indices: vec![-1, 0],
        local_transforms: vec![glam::Mat4::IDENTITY.to_cols_array(); 2],
        inverse_binds: vec![
            glam::Mat4::IDENTITY.to_cols_array(),
            glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.0, 0.0)).to_cols_array(),
        ],
        transform_unk: vec![[0.0; 4]; 2],
        diagnostics: Vec::new(),
    }
}

fn demo_wave_clip() -> IndependentClip {
    IndependentClip {
        name: "wave".into(),
        duration: 1.0,
        tracks: vec![
            vec![TrsKey {
                time: 0.0,
                translation: [0.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0, 1.0, 1.0],
            }],
            vec![
                TrsKey {
                    time: 0.0,
                    translation: [0.0, 1.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                },
                TrsKey {
                    time: 1.0,
                    translation: [0.0, 1.0, 0.0],
                    rotation: [0.0, 0.0, 0.70710677, 0.70710677],
                    scale: [1.0, 1.0, 1.0],
                },
            ],
        ],
    }
}

fn cmd_validate_skin(file: PathBuf) -> Result<()> {
    let data = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let name = file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    let ext = file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let drawables: Vec<(String, ParsedDrawable)> = match ext.as_str() {
        "ydr" => vec![(name.clone(), parse_drawable(&ResourceFile::parse(&data)?)?)],
        "yft" => {
            let frag = FragmentAsset::from_bytes(&name, &data)?;
            let mut v: Vec<_> = frag
                .drawable
                .into_iter()
                .map(|d| (format!("{name} main"), d))
                .collect();
            v.extend(
                frag.extra_drawables
                    .into_iter()
                    .enumerate()
                    .map(|(i, d)| (format!("{name} extra[{i}]"), d)),
            );
            v
        }
        "ydd" => DrawableDictionaryAsset::from_bytes(&name, &data)?
            .entries
            .into_iter()
            .map(|e| (format!("{name} {}", e.name), e.drawable))
            .collect(),
        other => bail!("validate-skin supports .ydr, .yft, .ydd (got .{other})"),
    };
    if drawables.is_empty() {
        bail!("no drawable decoded from {}", file.display());
    }

    let mut failures = 0;
    for (label, d) in &drawables {
        println!("== {label}");
        let report = validate_drawable_skin(d);
        for c in &report.checks {
            println!("  [{:<4}] {:<42} {}", c.status.to_string(), c.id, c.detail);
        }
        failures += report.failures();
    }
    println!();
    println!("Structural consistency under OpenRAGE's documented reading only");
    println!("(fmt.skeleton.gta5, fmt.skin-streams.gta5, beh.skinning-cpu-reference).");
    println!(
        "Engine comparison: PENDING (exp.observer-skin-bind-pose). A clean report is not a parity claim."
    );
    if failures > 0 {
        bail!("{failures} check(s) failed");
    }
    Ok(())
}

fn cmd_info(archive: PathBuf) -> Result<()> {
    let header = RpfArchive::peek_header(&archive)
        .with_context(|| format!("reading header from {}", archive.display()))?;
    println!("path:       {}", archive.display());
    println!("magic:      RPF7 ({:#010x})", header.magic);
    println!("entries:    {}", header.entry_count);
    println!("names_len:  {}", header.names_length);
    println!("encryption: {:?}", header.encryption);
    Ok(())
}

fn cmd_list(archive: PathBuf, path: String, recursive: bool) -> Result<()> {
    let arch = RpfArchive::open(&archive)?;
    if recursive {
        for (p, entry) in arch.walk_files() {
            let kind = AssetKind::from_path(&p);
            if let openrage_rpf::EntryKind::File {
                size,
                uncompressed_size,
                ..
            } = entry.kind
            {
                println!("{p}\t{size}\t{uncompressed_size}\t{}", kind.as_str());
            }
        }
        return Ok(());
    }
    for entry in arch.list(&path)? {
        let marker = match entry.kind {
            openrage_rpf::EntryKind::Directory { child_count, .. } => {
                format!("DIR\t{child_count}")
            }
            openrage_rpf::EntryKind::File {
                size,
                uncompressed_size,
                ..
            } => format!("FILE\t{size}\tunc={uncompressed_size}"),
        };
        println!(
            "{}\t{marker}\t{}",
            entry.name,
            AssetKind::from_path(&entry.name).as_str()
        );
    }
    Ok(())
}

fn cmd_extract(archive: PathBuf, path: Option<String>, out: PathBuf, all: bool) -> Result<()> {
    let arch = RpfArchive::open(&archive)?;
    if all {
        std::fs::create_dir_all(&out)?;
        let mut count = 0u64;
        let mut bytes = 0u64;
        for (rel, _) in arch.walk_files() {
            let n = arch.extract_file(&rel, out.join(&rel))?;
            count += 1;
            bytes += n;
        }
        println!(
            "extracted {count} files ({bytes} bytes) → {}",
            out.display()
        );
        return Ok(());
    }
    let path = path.expect("path required unless --all");
    let n = arch.extract_file(&path, &out)?;
    println!("wrote {n} bytes → {}", out.display());
    Ok(())
}

fn cmd_probe(file: PathBuf) -> Result<()> {
    let data = std::fs::read(&file)?;
    let name = file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let kind = AssetKind::from_path(name);
    println!("path:   {}", file.display());
    println!("size:   {}", data.len());
    println!("kind:   {}", kind.as_str());

    if ResourceFile::is_rsc7(&data) {
        let res = ResourceFile::parse(&data)?;
        println!("rsc:    RSC7");
        println!("ver:    {}", res.header.version.0);
        println!(
            "sys:    flags={:#010x} size={}",
            res.header.system_flags, res.header.system_size
        );
        println!(
            "gfx:    flags={:#010x} size={}",
            res.header.graphics_flags, res.header.graphics_size
        );
        println!("orkb:   fmt.rsc7.header, fmt.rsc7.page-flags");
    }

    match kind {
        AssetKind::Drawable => match DrawableAsset::from_bytes(name, &data) {
            Ok(d) => {
                println!(
                    "ydr:    mesh={} verts={} orkb={:?}",
                    d.mesh.name,
                    d.mesh.vertices.len(),
                    d.orkb_ids
                );
            }
            Err(e) => println!("ydr:    {e}"),
        },
        AssetKind::TextureDictionary => match TextureDictionaryAsset::from_bytes(name, &data) {
            Ok(t) => println!(
                "ytd:    textures={} orkb={:?}",
                t.textures.len(),
                t.orkb_ids
            ),
            Err(e) => println!("ytd:    {e}"),
        },
        _ => {}
    }
    Ok(())
}

fn cmd_runtime(archives: Vec<PathBuf>) -> Result<()> {
    if archives.is_empty() {
        bail!("pass at least one .rpf path");
    }
    let mut engine = Engine::new(EngineConfig::default());
    for (i, path) in archives.iter().enumerate() {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("mount{i}"));
        engine.mount_archive(&name, path)?;
    }
    engine.tick(1.0 / 60.0);
    println!(
        "runtime ok — {} mount(s), {} entries indexed",
        engine.vfs.mount_names().count(),
        engine.streaming.entries_indexed
    );
    Ok(())
}
