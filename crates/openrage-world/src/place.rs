// Measure twice. Put the hospital underground once.
//! Static world-block placements → merged render scene.
//!
//! ORKB `beh.static-placements`. Prefer decoded drawable fixtures from an
//! asset root (`.ydr` / `.ydd` / `.yft` via `DrawableLibrary`). Optional
//! AssetType placeholders remain as fallback for authoring without files.

use crate::ResolveError;
use crate::drawable_lib::{DrawableLibrary, MeshSource};
use crate::resolve::{ResolveReport, ResolvedEntity, WorldBlockFixture};
use crate::ytyp::AssetType;
use openrage_assets::{FixtureScene, Material, Mesh, TextureImage};
use openrage_streaming::lod_parent_indices;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacementInstance {
    pub entity_index: usize,
    pub archetype_name: String,
    pub asset_type: AssetType,
    pub position: [f32; 3],
    /// True when a mesh was instanced (drawable file or placeholder).
    pub drew_mesh: bool,
    pub mesh_source: Option<MeshSource>,
    pub asset_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacementScene {
    pub scene: FixtureScene,
    pub instances: Vec<PlacementInstance>,
    pub skipped_assetless: usize,
    pub drawable_instances: usize,
    pub placeholder_instances: usize,
}

#[derive(Debug, Clone, Default)]
pub struct PlacementOptions {
    /// Directory containing `{asset}.ydr` / `.ydd` / `.yft` fixtures.
    pub asset_root: Option<PathBuf>,
    /// If a drawable file is missing, fall back to AssetType placeholders.
    pub allow_placeholder_fallback: bool,
}

impl PlacementOptions {
    pub fn require_drawables(asset_root: impl Into<PathBuf>) -> Self {
        Self {
            asset_root: Some(asset_root.into()),
            allow_placeholder_fallback: false,
        }
    }

    pub fn placeholders_only() -> Self {
        Self {
            asset_root: None,
            allow_placeholder_fallback: true,
        }
    }
}

/// OpenRage stand-in mesh for an archetype asset type (CI / viewer fallback).
pub fn placeholder_mesh(asset_type: AssetType) -> Option<Mesh> {
    match asset_type {
        AssetType::Drawable => {
            let mut m = Mesh::complex_prop_assembly();
            m.apply_trs([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.35, 0.35, 0.35]);
            m.name = "placeholder_drawable".into();
            Some(m)
        }
        AssetType::DrawableDictionary => {
            let m = Mesh::uv_sphere(16, 24, 0.55);
            let ribbon = Mesh::twisted_ribbon(24, 4, 1.2, 0.12);
            let mut combined = Mesh {
                name: "placeholder_ydd".into(),
                vertices: Vec::new(),
                indices: Vec::new(),
                submeshes: Vec::new(),
                orkb_ids: vec!["norm.mesh".into()],
            };
            combined.append_submesh(&m, 0, "head");
            combined.append_submesh(&ribbon, 0, "accent");
            for v in &mut combined.vertices {
                v.color = [
                    v.color[0] * 0.55,
                    v.color[1] * 0.75 + 0.2,
                    v.color[2] * 0.4 + 0.55,
                    1.0,
                ];
            }
            Some(combined)
        }
        AssetType::Fragment => {
            let mut m = Mesh::uv_torus(24, 12, 0.7, 0.22);
            for v in &mut m.vertices {
                v.color = [0.95, 0.55, 0.2, 1.0];
            }
            let mut knob = Mesh::uv_sphere(10, 14, 0.2);
            for v in &mut knob.vertices {
                v.position[0] += 0.9;
            }
            let mut combined = Mesh {
                name: "placeholder_fragment".into(),
                vertices: Vec::new(),
                indices: Vec::new(),
                submeshes: Vec::new(),
                orkb_ids: vec!["norm.mesh".into()],
            };
            combined.append_submesh(&m, 0, "torus");
            combined.append_submesh(&knob, 0, "knob");
            Some(combined)
        }
        AssetType::Assetless | AssetType::Uninitialized => None,
    }
}

fn scale_from_entity(scale_xy: [f32; 2]) -> [f32; 3] {
    let sx = if scale_xy[0] == 0.0 { 1.0 } else { scale_xy[0] };
    let sy = if scale_xy[1] == 0.0 { 1.0 } else { scale_xy[1] };
    [sx, sy, 1.0]
}

/// Default asset root: `<world.json parent>/drawables`.
pub fn default_asset_root_for(world_json: &Path) -> PathBuf {
    world_json
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("drawables")
}

/// Build a single merged [`FixtureScene`] from a resolve report + source entities.
pub fn build_placement_scene(
    report: &ResolveReport,
    entities: &[crate::ymap::EntityPlacement],
) -> Result<PlacementScene, ResolveError> {
    build_placement_scene_with_options(report, entities, &PlacementOptions::placeholders_only())
}

pub fn build_placement_scene_with_options(
    report: &ResolveReport,
    entities: &[crate::ymap::EntityPlacement],
    opts: &PlacementOptions,
) -> Result<PlacementScene, ResolveError> {
    let mut owned_lib = opts
        .asset_root
        .as_ref()
        .map(|r| DrawableLibrary::new(r.clone()));
    build_placement_scene_with_library(
        report,
        entities,
        owned_lib.as_mut(),
        opts.allow_placeholder_fallback,
        opts.asset_root.is_some(),
    )
}

/// Build placements using an already-warmed [`DrawableLibrary`] (streaming path).
pub fn build_placement_scene_with_library(
    report: &ResolveReport,
    entities: &[crate::ymap::EntityPlacement],
    mut library: Option<&mut DrawableLibrary>,
    allow_placeholder_fallback: bool,
    require_drawable: bool,
) -> Result<PlacementScene, ResolveError> {
    let mut textures: Vec<TextureImage> = Vec::new();
    let mut tex_names = std::collections::BTreeSet::new();
    let push_tex = |textures: &mut Vec<TextureImage>,
                    tex_names: &mut std::collections::BTreeSet<String>,
                    t: TextureImage| {
        if tex_names.insert(t.name.clone()) {
            textures.push(t);
        }
    };

    let mut mesh = Mesh {
        name: format!("{}_placements", report.ymap_name),
        vertices: Vec::new(),
        indices: Vec::new(),
        submeshes: Vec::new(),
        orkb_ids: vec!["norm.mesh".into(), "beh.static-placements".into()],
    };

    let mut instances = Vec::new();
    let mut skipped_assetless = 0usize;
    let mut drawable_instances = 0usize;
    let mut placeholder_instances = 0usize;
    let mut extra_orkb: Vec<String> = Vec::new();

    // Prefer HD children over coarser LOD parents when both are in this scene.
    let suppressed = lod_parent_indices(
        report
            .entities
            .iter()
            .map(|e| (e.entity_index, e.parent_index)),
    );

    for resolved in &report.entities {
        let Some(ent) = entities.get(resolved.entity_index) else {
            return Err(ResolveError::Message(format!(
                "entity_index {} missing from ymap entity list",
                resolved.entity_index
            )));
        };

        if suppressed.contains(&resolved.entity_index) {
            skipped_assetless += 1;
            instances.push(PlacementInstance {
                entity_index: resolved.entity_index,
                archetype_name: resolved.archetype_name.clone(),
                asset_type: resolved.asset_type,
                position: resolved.position,
                drew_mesh: false,
                mesh_source: None,
                asset_path: None,
            });
            continue;
        }

        let loaded = resolve_mesh(
            resolved,
            library.as_deref_mut(),
            allow_placeholder_fallback,
            require_drawable,
        )?;
        let Some(loaded) = loaded else {
            skipped_assetless += 1;
            instances.push(PlacementInstance {
                entity_index: resolved.entity_index,
                archetype_name: resolved.archetype_name.clone(),
                asset_type: resolved.asset_type,
                position: resolved.position,
                drew_mesh: false,
                mesh_source: None,
                asset_path: None,
            });
            continue;
        };

        match loaded.source {
            MeshSource::Placeholder => placeholder_instances += 1,
            _ => drawable_instances += 1,
        }
        for id in &loaded.orkb_ids {
            if !extra_orkb.iter().any(|x| x == id) {
                extra_orkb.push(id.clone());
            }
        }
        for t in loaded.textures {
            push_tex(&mut textures, &mut tex_names, t);
        }

        // Shrink bulky decoded props so the authored block stays framed.
        let mut local = loaded.mesh;
        if matches!(loaded.source, MeshSource::Ydr | MeshSource::Yft) {
            local.apply_trs([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.35, 0.35, 0.35]);
        } else if loaded.source == MeshSource::YddEntry {
            local.apply_trs([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.45, 0.45, 0.45]);
        }
        let scale = scale_from_entity(ent.scale_xy);
        let placed = local.transformed(resolved.position, ent.rotation_xyzw, scale);
        mesh.append_submesh(
            &placed,
            0,
            &format!("e{}_{}", resolved.entity_index, resolved.archetype_name),
        );

        instances.push(PlacementInstance {
            entity_index: resolved.entity_index,
            archetype_name: resolved.archetype_name.clone(),
            asset_type: resolved.asset_type,
            position: resolved.position,
            drew_mesh: true,
            mesh_source: Some(loaded.source),
            asset_path: loaded.asset_path.map(|p| p.display().to_string()),
        });
    }

    if mesh.vertices.is_empty() {
        // Valid when streaming culled every drawable (or all assetless).
        if textures.is_empty() {
            textures.push(TextureImage::checker("block_albedo", 64));
        }
        let mut mat = Material::default();
        mat.name = "block_shared".into();
        mat.diffuse_texture = Some(textures[0].name.clone());
        let mut orkb_ids = report.orkb_ids.clone();
        orkb_ids.push("beh.static-placements".into());
        return Ok(PlacementScene {
            scene: FixtureScene {
                name: report.ymap_name.clone(),
                mesh,
                materials: vec![mat],
                textures,
                orkb_ids,
            },
            instances,
            skipped_assetless,
            drawable_instances,
            placeholder_instances,
        });
    }
    mesh.assert_not_simple_geometry();

    if textures.is_empty() {
        textures.push(TextureImage::checker("block_albedo", 64));
    }
    let mut mat = Material::default();
    mat.name = "block_shared".into();
    mat.diffuse_texture = Some(textures[0].name.clone());

    let mut orkb_ids = report.orkb_ids.clone();
    orkb_ids.push("beh.static-placements".into());
    orkb_ids.push("sys.render".into());
    orkb_ids.push("norm.mesh".into());
    orkb_ids.push("norm.texture".into());
    orkb_ids.push("norm.material".into());
    for id in extra_orkb {
        if !orkb_ids.iter().any(|x| x == &id) {
            orkb_ids.push(id);
        }
    }

    Ok(PlacementScene {
        scene: FixtureScene {
            name: report.ymap_name.clone(),
            mesh,
            materials: vec![mat],
            textures,
            orkb_ids,
        },
        instances,
        skipped_assetless,
        drawable_instances,
        placeholder_instances,
    })
}

struct ResolvedMesh {
    mesh: Mesh,
    textures: Vec<TextureImage>,
    source: MeshSource,
    asset_path: Option<PathBuf>,
    orkb_ids: Vec<String>,
}

fn resolve_mesh(
    resolved: &ResolvedEntity,
    lib: Option<&mut DrawableLibrary>,
    allow_placeholder_fallback: bool,
    require_drawable: bool,
) -> Result<Option<ResolvedMesh>, ResolveError> {
    if matches!(
        resolved.asset_type,
        AssetType::Assetless | AssetType::Uninitialized
    ) {
        return Ok(None);
    }

    if let Some(lib) = lib {
        match lib.mesh_for_entity(resolved) {
            Ok(Some(loaded)) => {
                return Ok(Some(ResolvedMesh {
                    mesh: loaded.mesh,
                    textures: loaded.textures,
                    source: loaded.source,
                    asset_path: loaded.asset_path,
                    orkb_ids: loaded.orkb_ids,
                }));
            }
            Ok(None) => return Ok(None),
            Err(e) if allow_placeholder_fallback => {
                tracing::warn!("drawable lookup failed ({e}); using placeholder");
            }
            Err(e) => return Err(e),
        }
    }

    if !allow_placeholder_fallback && require_drawable {
        return Err(ResolveError::Message(format!(
            "no drawable file for '{}' and placeholder fallback disabled",
            resolved.archetype_name
        )));
    }

    let Some(mesh) = placeholder_mesh(resolved.asset_type) else {
        return Ok(None);
    };
    Ok(Some(ResolvedMesh {
        mesh,
        textures: Vec::new(),
        source: MeshSource::Placeholder,
        asset_path: None,
        orkb_ids: vec!["beh.static-placements".into()],
    }))
}

/// Load a world-block fixture and build the static placement scene.
pub fn placement_scene_from_path(path: impl AsRef<Path>) -> Result<PlacementScene, ResolveError> {
    let path = path.as_ref();
    let root = default_asset_root_for(path);
    let opts = if root.is_dir() {
        PlacementOptions {
            asset_root: Some(root),
            allow_placeholder_fallback: false,
        }
    } else {
        PlacementOptions::placeholders_only()
    };
    placement_scene_from_path_with_options(path, &opts)
}

pub fn placement_scene_from_path_with_options(
    path: impl AsRef<Path>,
    opts: &PlacementOptions,
) -> Result<PlacementScene, ResolveError> {
    let fixture = WorldBlockFixture::from_path(path)?;
    placement_scene_from_fixture_with_options(&fixture, opts)
}

pub fn placement_scene_from_fixture(
    fixture: &WorldBlockFixture,
) -> Result<PlacementScene, ResolveError> {
    placement_scene_from_fixture_with_options(fixture, &PlacementOptions::placeholders_only())
}

pub fn placement_scene_from_fixture_with_options(
    fixture: &WorldBlockFixture,
    opts: &PlacementOptions,
) -> Result<PlacementScene, ResolveError> {
    let report = fixture.resolve()?;
    build_placement_scene_with_options(&report, &fixture.ymap.entities, opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_fixture_uses_drawable_files() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block.json"
        );
        let placed = placement_scene_from_path(path).unwrap();
        assert_eq!(placed.instances.len(), 4);
        // MLO assetless + LOD parent suppressed while HD child is present.
        assert_eq!(placed.skipped_assetless, 2);
        assert_eq!(placed.drawable_instances, 2);
        assert_eq!(placed.placeholder_instances, 0);
        assert!(
            placed
                .instances
                .iter()
                .any(|i| i.mesh_source == Some(MeshSource::Ydr))
        );
        assert!(
            placed
                .instances
                .iter()
                .any(|i| i.mesh_source == Some(MeshSource::YddEntry))
        );
        assert!(!placed.scene.mesh.is_simple_geometry());
    }

    #[test]
    fn placeholders_cover_drawable_kinds() {
        assert!(placeholder_mesh(AssetType::Drawable).is_some());
        assert!(placeholder_mesh(AssetType::DrawableDictionary).is_some());
        assert!(placeholder_mesh(AssetType::Fragment).is_some());
        assert!(placeholder_mesh(AssetType::Assetless).is_none());
    }

    #[test]
    fn placeholder_fallback_still_works() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/world/openrage_block.json"
        );
        let opts = PlacementOptions {
            asset_root: Some(PathBuf::from("does/not/exist")),
            allow_placeholder_fallback: true,
        };
        let placed = placement_scene_from_path_with_options(path, &opts).unwrap();
        assert_eq!(placed.placeholder_instances, 2);
        assert_eq!(placed.drawable_instances, 0);
    }
}
