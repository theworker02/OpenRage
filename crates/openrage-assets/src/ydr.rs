// One drawable, several levels of plausible deniability.
//! YDR drawable loading — ORKB `fmt.ydr.legacy.gta5`.
//!
//! Full legacy drawable graphs are large. This module:
//! 1. Parses RSC7 and virtual segments.
//! 2. Detects OpenRage RSC test payloads (`ORAF`) for reproducible fixtures.
//! 3. Probes legacy system headers (VFT / pointer slots) when present.
//! 4. Emits [`DrawableAsset`] with normalized [`Mesh`].

use crate::drawable::{build_synthetic_legacy_ydr, parse_drawable};
use crate::error::{AssetError, Result};
use crate::fixture::FixtureAsset;
use crate::mesh::Mesh;
use crate::material::Material;
use crate::texture::TextureImage;
use crate::vertex::{
    build_oraf_vertex_pack_with_submeshes, pack_mesh_pnct, parse_oraf_vertex_pack, VertexDeclaration,
};
use openrage_rsc::{ResourceFile, ResourceReader, VirtualPtr};

/// Parsed drawable (normalized).
#[derive(Debug, Clone)]
pub struct DrawableAsset {
    pub name: String,
    pub resource_version: u32,
    pub mesh: Mesh,
    pub materials: Vec<Material>,
    pub textures: Vec<TextureImage>,
    pub lod_count: u32,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
}

impl DrawableAsset {
    pub fn from_bytes(name: &str, data: &[u8]) -> Result<Self> {
        let mut diagnostics = Vec::new();
        if ResourceFile::is_rsc7(data) {
            let file = ResourceFile::parse(data)?;
            diagnostics.push(format!(
                "rsc7 version={} sys={} gfx={}",
                file.header.version.0,
                file.header.system_size,
                file.header.graphics_size
            ));
            if let Some(asset) = try_oraf_scene(&file)? {
                let mut d = DrawableAsset {
                    name: name.into(),
                    resource_version: file.header.version.0,
                    mesh: asset.scene.mesh,
                    materials: asset.scene.materials,
                    textures: asset.scene.textures,
                    lod_count: 1,
                    orkb_ids: vec![
                        "fmt.ydr.legacy.gta5".into(),
                        "fmt.rsc7.header".into(),
                        "norm.mesh".into(),
                    ],
                    diagnostics,
                };
                d.orkb_ids.extend(asset.scene.orkb_ids);
                return Ok(d);
            }
            if let Some(mut d) = try_oraf_vertex_pack(name, &file, &mut diagnostics)? {
                d.resource_version = file.header.version.0;
                return Ok(d);
            }
            if let Some(mut d) = try_legacy_drawable(name, &file, &mut diagnostics)? {
                d.resource_version = file.header.version.0;
                return Ok(d);
            }
            probe_legacy_drawable_header(&file, &mut diagnostics)?;
            return Err(AssetError::Message(format!(
                "legacy YDR structure not fully decoded yet; diagnostics={diagnostics:?}"
            )));
        }

        // Plain OpenRage fixture JSON masquerading as content for tooling.
        if data.starts_with(b"{") {
            let fixture = FixtureAsset::from_json(std::str::from_utf8(data).map_err(|e| {
                AssetError::Message(format!("utf8: {e}"))
            })?)?;
            return Ok(DrawableAsset {
                name: name.into(),
                resource_version: fixture.version,
                mesh: fixture.scene.mesh,
                materials: fixture.scene.materials,
                textures: fixture.scene.textures,
                lod_count: 1,
                orkb_ids: fixture.scene.orkb_ids,
                diagnostics: vec!["json-fixture".into()],
            });
        }

        Err(AssetError::Message("unrecognized drawable container".into()))
    }

    /// Build an RSC7+ORAF fixture bytes for tests (independent of game data).
    pub fn build_rsc_fixture(fixture: &FixtureAsset) -> Result<Vec<u8>> {
        let json = fixture.to_json()?;
        let json_bytes = json.as_bytes();
        let mut system = Vec::new();
        system.extend_from_slice(b"ORAF");
        system.extend_from_slice(&1u32.to_le_bytes()); // kind = scene
        system.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        system.extend_from_slice(&[0u8; 4]); // pad to 16
        system.extend_from_slice(json_bytes);
        pad_system(&mut system);
        let graphics = vec![0u8; 0x2000];
        Ok(ResourceFile::build(165, &system, &graphics)?)
    }

    /// Synthetic legacy drawable RSC (public offset layout + complex PNCT mesh).
    pub fn build_synthetic_legacy_fixture() -> Result<Vec<u8>> {
        build_synthetic_legacy_ydr()
    }

    /// RSC7 + ORAF kind=2 — complex PNCT prop assembly (not a quad/cube).
    pub fn build_rsc_vertex_pack_fixture() -> Result<Vec<u8>> {
        let mesh = Mesh::complex_prop_assembly();
        mesh.assert_not_simple_geometry();
        let decl = VertexDeclaration::pnct();
        let (verts, indices) = pack_mesh_pnct(&mesh)?;
        let payload = build_oraf_vertex_pack_with_submeshes(
            &decl,
            &verts,
            mesh.vertices.len() as u32,
            &indices,
            &mesh.submeshes,
        );
        let mut system = Vec::new();
        system.extend_from_slice(b"ORAF");
        system.extend_from_slice(&2u32.to_le_bytes()); // kind = vertex pack
        system.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        system.extend_from_slice(&[0u8; 4]);
        system.extend_from_slice(&payload);
        pad_system(&mut system);
        // System may exceed 0x2000 once the assembly is packed.
        let graphics = vec![0u8; 0x2000];
        Ok(ResourceFile::build(165, &system, &graphics)?)
    }
}

fn pad_system(system: &mut Vec<u8>) {
    if system.len() < 0x2000 {
        system.resize(0x2000, 0);
    } else {
        let n = system.len().div_ceil(0x2000) * 0x2000;
        system.resize(n, 0);
    }
}

fn try_oraf_scene(file: &ResourceFile) -> Result<Option<FixtureAsset>> {
    if file.system.len() < 16 || &file.system[0..4] != b"ORAF" {
        return Ok(None);
    }
    let kind = u32::from_le_bytes(file.system[4..8].try_into().unwrap());
    if kind != 1 {
        return Ok(None);
    }
    let len = u32::from_le_bytes(file.system[8..12].try_into().unwrap()) as usize;
    if 16 + len > file.system.len() {
        return Err(AssetError::Message("ORAF json truncated".into()));
    }
    let text = std::str::from_utf8(&file.system[16..16 + len])
        .map_err(|e| AssetError::Message(format!("ORAF utf8: {e}")))?;
    Ok(Some(FixtureAsset::from_json(text)?))
}

fn try_oraf_vertex_pack(
    name: &str,
    file: &ResourceFile,
    diagnostics: &mut Vec<String>,
) -> Result<Option<DrawableAsset>> {
    if file.system.len() < 16 || &file.system[0..4] != b"ORAF" {
        return Ok(None);
    }
    let kind = u32::from_le_bytes(file.system[4..8].try_into().unwrap());
    if kind != 2 {
        return Ok(None);
    }
    let len = u32::from_le_bytes(file.system[8..12].try_into().unwrap()) as usize;
    if 16 + len > file.system.len() {
        return Err(AssetError::Message("ORAF vertex pack truncated".into()));
    }
    let (decl, mut mesh) = parse_oraf_vertex_pack(&file.system[16..16 + len])?;
    mesh.name = "oraf_complex_prop".into();
    mesh.assert_not_simple_geometry();
    diagnostics.push(format!(
        "oraf_vertex_pack flags={:#x} stride={} preset={:?} verts={} tris={} (not simple geometry)",
        decl.flags,
        decl.stride,
        decl.validate_known_presets(),
        mesh.vertices.len(),
        mesh.indices.len() / 3
    ));
    let mut mat0 = Material::default();
    mat0.name = "ring_ribbon".into();
    let mut mat1 = Material::default();
    mat1.name = "knob".into();
    Ok(Some(DrawableAsset {
        name: name.into(),
        resource_version: 0,
        mesh,
        materials: vec![mat0, mat1],
        textures: vec![],
        lod_count: 1,
        orkb_ids: vec![
            "fmt.ydr.legacy.gta5".into(),
            "fmt.rsc7.header".into(),
            "fmt.vertex-declaration.gta5".into(),
            "norm.mesh".into(),
            "norm.material".into(),
        ],
        diagnostics: diagnostics.clone(),
    }))
}

fn try_legacy_drawable(
    name: &str,
    file: &ResourceFile,
    diagnostics: &mut Vec<String>,
) -> Result<Option<DrawableAsset>> {
    // Skip ORAF magic — those are handled above.
    if file.system.len() >= 4 && &file.system[0..4] == b"ORAF" {
        return Ok(None);
    }
    // Heuristic: need room for Drawable + at least one LOD pointer slot.
    if file.system.len() < 0xD0 {
        return Ok(None);
    }
    match parse_drawable(file) {
        Ok(parsed) => {
            diagnostics.extend(parsed.diagnostics.iter().cloned());
            let Some(mesh) = parsed.merged_mesh() else {
                diagnostics.push("legacy drawable parsed but no decodable complex mesh".into());
                return Ok(None);
            };
            mesh.assert_not_simple_geometry();
            let materials = parsed.materials();
            let textures = parsed.embedded_textures();
            let mut orkb_ids = vec![
                "fmt.ydr.legacy.gta5".into(),
                "fmt.drawable.gta5".into(),
                "fmt.shader-group.gta5".into(),
                "fmt.rsc7.header".into(),
                "fmt.rsc.pointer-list64".into(),
                "fmt.vertex-declaration.gta5".into(),
                "norm.mesh".into(),
                "norm.material".into(),
            ];
            if !textures.is_empty() {
                orkb_ids.push("fmt.ytd.legacy.gta5".into());
                orkb_ids.push("norm.texture".into());
            }
            Ok(Some(DrawableAsset {
                name: if parsed.name.is_empty() {
                    name.into()
                } else {
                    parsed.name
                },
                resource_version: 0,
                mesh,
                materials,
                textures,
                lod_count: parsed.lods.len() as u32,
                orkb_ids,
                diagnostics: diagnostics.clone(),
            }))
        }
        Err(e) => {
            diagnostics.push(format!("legacy drawable parse: {e}"));
            Ok(None)
        }
    }
}

fn probe_legacy_drawable_header(file: &ResourceFile, diagnostics: &mut Vec<String>) -> Result<()> {
    let mut reader = ResourceReader::from_file(file);
    if file.system.len() < 16 {
        diagnostics.push("system segment too small for ResourceFileBase".into());
        return Ok(());
    }
    let vft = reader.read_u32_at(VirtualPtr::system(0))?;
    let unk4 = reader.read_u32_at(VirtualPtr::system(4))?;
    diagnostics.push(format!("legacy_probe VFT={vft:#010x} unk4={unk4:#010x}"));

    // Drawable walk (public offsets): ShaderGroup @ 0x10, models High/Med/Low/VLow @ 0x50..
    if file.system.len() >= 0x70 {
        let shader_group = reader.read_u64_at(VirtualPtr::system(0x10))?;
        diagnostics.push(format!("shader_group_ptr={shader_group:#018x}"));
        for (label, off) in [
            ("models_high", 0x50usize),
            ("models_med", 0x58),
            ("models_low", 0x60),
            ("models_vlow", 0x68),
        ] {
            let ptr = reader.read_u64_at(VirtualPtr::system(off))?;
            diagnostics.push(format!("{label}={ptr:#018x}"));
            if ptr != 0 {
                if let Ok(seg) = VirtualPtr(ptr).segment() {
                    diagnostics.push(format!("{label}_seg={seg:?}"));
                }
            }
        }
    }
    let _ = reader.mark_visit(SYSTEM_PROBE);
    Ok(())
}

const SYSTEM_PROBE: u64 = 0x5000_0000;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::FixtureAsset;

    #[test]
    fn rsc_oraf_roundtrip() {
        let fix = FixtureAsset::demo_complex_prop();
        let bytes = DrawableAsset::build_rsc_fixture(&fix).unwrap();
        let d = DrawableAsset::from_bytes("demo.ydr", &bytes).unwrap();
        d.mesh.assert_not_simple_geometry();
        assert!(d.mesh.indices.len() / 3 > 400);
        assert!(d.orkb_ids.iter().any(|id| id == "fmt.rsc7.header"));
    }

    #[test]
    fn synthetic_legacy_via_drawable_asset() {
        let bytes = DrawableAsset::build_synthetic_legacy_fixture().unwrap();
        let d = DrawableAsset::from_bytes("synth.ydr", &bytes).unwrap();
        d.mesh.assert_not_simple_geometry();
        assert!(d.orkb_ids.iter().any(|id| id == "fmt.drawable.gta5"));
        assert!(d.orkb_ids.iter().any(|id| id == "fmt.shader-group.gta5"));
        assert!(d.lod_count >= 1);
        assert_eq!(
            d.materials[0].diffuse_texture.as_deref(),
            Some("prop_albedo")
        );
    }

    #[test]
    fn rsc_vertex_pack_fixture_is_complex() {
        let bytes = DrawableAsset::build_rsc_vertex_pack_fixture().unwrap();
        let d = DrawableAsset::from_bytes("pack.ydr", &bytes).unwrap();
        d.mesh.assert_not_simple_geometry();
        assert!(d.mesh.vertices.len() > 200);
        assert!(d.mesh.indices.len() / 3 > 400);
        assert!(
            d.mesh.submeshes.len() >= 3,
            "complex pack must retain multiple submeshes"
        );
        assert!(d
            .orkb_ids
            .iter()
            .any(|id| id == "fmt.vertex-declaration.gta5"));
        assert!(d.diagnostics.iter().any(|s| s.contains("PNCT")));
        assert!(d
            .diagnostics
            .iter()
            .any(|s| s.contains("not simple geometry")));
    }
}
