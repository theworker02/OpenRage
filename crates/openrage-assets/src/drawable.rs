// Declared drawable by a committee that has never seen it.
//! Legacy drawable graph walk — ORKB `fmt.drawable.gta5`, `fmt.rsc.pointer-list64`.
//!
//! Offsets corroborated from public CodeWalker `Drawable.cs` / `ResourceBaseTypes.cs`,
//! blancodagoat §18, and independent rage-formats docs. Clean-room reimplementation.

use crate::error::{AssetError, Result};
use crate::material::Material;
use crate::mesh::Mesh;
use crate::shader::{
    materials_from_shaders, parse_shaders, ParsedShaderFx, DIFFUSE_SAMPLER,
    HARD_ALPHA_BLEND, SPECULAR_INTENSITY_MULT,
};
use crate::skeleton::{parse_skeleton_at, ParsedSkeleton};
use crate::skin::{check_palette, decode_skin_streams, SkinStreams};
use crate::texture::TextureImage;
use crate::vertex::{
    decode_mesh, pack_mesh_pnct, VertexDeclaration, TYPES_GTAV1,
};
use crate::ytd::parse_texture_dictionary_at;
use openrage_core::jenkins_lowercase;
use openrage_rsc::{
    PointerListHeader, ResourceFile, ResourceReader, VirtualPtr, GRAPHICS_BASE, SYSTEM_BASE,
};

/// Plain `rmcDrawable` name pointer offset (CodeWalker / public layout).
pub const DRAWABLE_NAME_OFFSET: u64 = 0xA8;
/// `fragDrawable` keeps name past fragment fields (CodeWalker `Frag.cs`).
pub const FRAG_DRAWABLE_NAME_OFFSET: u64 = 0x130;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodLevel {
    High,
    Medium,
    Low,
    VeryLow,
}

impl LodLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::VeryLow => "verylow",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrawableBounds {
    pub center: [f32; 3],
    pub sphere_radius: f32,
    pub box_min: [f32; 3],
    pub box_max: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct ParsedIndexBuffer {
    pub indices_count: u32,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct ParsedGeometry {
    pub shader_id: u16,
    pub indices_count: u32,
    pub triangles_count: u32,
    pub vertices_count: u16,
    pub vertex_stride: u16,
    pub mesh: Option<Mesh>,
    /// Geometry bone palette (`DrawableGeometry.BoneIds`, pointer @0x68, count @0x72).
    /// `BlendIndices` select slots of this palette; each slot is a position in the skeleton
    /// bone array (not `Bone.tag`).
    pub bone_palette: Vec<u16>,
    /// Skin influences, present only when the declaration carries them and they decode
    /// under the `fmt.skin-streams.gta5` contract. `None` is not "unskinned"; check diagnostics.
    pub skin: Option<SkinStreams>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedModel {
    pub skeleton_binding: u32,
    pub render_mask_flags: u16,
    pub shader_mapping: Vec<u16>,
    pub geometries: Vec<ParsedGeometry>,
}

#[derive(Debug, Clone)]
pub struct ParsedLod {
    pub level: LodLevel,
    pub models: Vec<ParsedModel>,
}

#[derive(Debug, Clone)]
pub struct ParsedShaderGroup {
    pub texture_dictionary_pointer: u64,
    pub shader_count: u16,
    pub shaders: Vec<ParsedShaderFx>,
    pub embedded_textures: Vec<TextureImage>,
}

impl ParsedShaderGroup {
    pub fn materials(&self) -> Vec<Material> {
        materials_from_shaders(&self.shaders)
    }
}

#[derive(Debug, Clone)]
pub struct ParsedDrawable {
    pub name: String,
    pub bounds: DrawableBounds,
    pub lod_distances: [f32; 4],
    pub skeleton: Option<ParsedSkeleton>,
    pub shader_group: Option<ParsedShaderGroup>,
    pub lods: Vec<ParsedLod>,
    pub diagnostics: Vec<String>,
}

impl ParsedDrawable {
    /// Flatten all decoded geometry meshes (High LOD first).
    pub fn primary_mesh(&self) -> Option<Mesh> {
        for lod in &self.lods {
            for model in &lod.models {
                for geom in &model.geometries {
                    if let Some(mesh) = &geom.mesh {
                        return Some(mesh.clone());
                    }
                }
            }
        }
        None
    }

    pub fn merged_mesh(&self) -> Option<Mesh> {
        let mut combined: Option<Mesh> = None;
        for lod in &self.lods {
            for model in &lod.models {
                for geom in &model.geometries {
                    let Some(src) = &geom.mesh else { continue };
                    match &mut combined {
                        None => combined = Some(src.clone()),
                        Some(dst) => {
                            let base = dst.vertices.len() as u32;
                            let index_start = dst.indices.len() as u32;
                            dst.vertices.extend_from_slice(&src.vertices);
                            dst.indices.extend(src.indices.iter().map(|i| i + base));
                            for s in &src.submeshes {
                                dst.submeshes.push(crate::mesh::SubMesh {
                                    name: format!("{}_{}", lod.level.as_str(), s.name),
                                    material_index: s.material_index,
                                    index_start: index_start + s.index_start,
                                    index_count: s.index_count,
                                });
                            }
                        }
                    }
                }
            }
        }
        if let Some(m) = &combined {
            m.assert_not_simple_geometry();
        }
        combined
    }

    pub fn materials(&self) -> Vec<Material> {
        match &self.shader_group {
            Some(sg) => sg.materials(),
            None => vec![Material::default()],
        }
    }

    pub fn embedded_textures(&self) -> Vec<TextureImage> {
        self.shader_group
            .as_ref()
            .map(|sg| sg.embedded_textures.clone())
            .unwrap_or_default()
    }
}

/// Parse a legacy GTA V drawable at the start of the system segment.
pub fn parse_drawable(file: &ResourceFile) -> Result<ParsedDrawable> {
    let mut reader = ResourceReader::from_file(file);
    parse_drawable_at(&mut reader, VirtualPtr::system(0), DRAWABLE_NAME_OFFSET)
}

/// Parse a drawable (or fragDrawable) at an arbitrary virtual address.
pub fn parse_drawable_at(
    reader: &mut ResourceReader,
    root: VirtualPtr,
    name_ptr_offset: u64,
) -> Result<ParsedDrawable> {
    let mut diagnostics = Vec::new();
    reader.mark_visit(root.0)?;

    let shader_group_ptr = reader.read_u64_at(VirtualPtr(root.0 + 0x10))?;
    let skeleton_ptr = reader.read_u64_at(VirtualPtr(root.0 + 0x18))?;
    let bounds = DrawableBounds {
        center: [
            reader.read_f32_at(VirtualPtr(root.0 + 0x20))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x24))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x28))?,
        ],
        sphere_radius: reader.read_f32_at(VirtualPtr(root.0 + 0x2C))?,
        box_min: [
            reader.read_f32_at(VirtualPtr(root.0 + 0x30))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x34))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x38))?,
        ],
        box_max: [
            reader.read_f32_at(VirtualPtr(root.0 + 0x40))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x44))?,
            reader.read_f32_at(VirtualPtr(root.0 + 0x48))?,
        ],
    };

    // High LOD may be empty with fallback at DrawableModelsPointer @ 0xA0 (public CW).
    let high = match reader.read_u64_at(VirtualPtr(root.0 + 0x50))? {
        0 => reader.read_u64_at(VirtualPtr(root.0 + 0xA0))?,
        p => p,
    };
    let lod_ptrs = [
        (LodLevel::High, high),
        (LodLevel::Medium, reader.read_u64_at(VirtualPtr(root.0 + 0x58))?),
        (LodLevel::Low, reader.read_u64_at(VirtualPtr(root.0 + 0x60))?),
        (LodLevel::VeryLow, reader.read_u64_at(VirtualPtr(root.0 + 0x68))?),
    ];
    let lod_distances = [
        reader.read_f32_at(VirtualPtr(root.0 + 0x70))?,
        reader.read_f32_at(VirtualPtr(root.0 + 0x74))?,
        reader.read_f32_at(VirtualPtr(root.0 + 0x78))?,
        reader.read_f32_at(VirtualPtr(root.0 + 0x7C))?,
    ];

    let name_ptr = reader.read_u64_at(VirtualPtr(root.0 + name_ptr_offset))?;
    let name = if name_ptr != 0 {
        reader.string_at(VirtualPtr(name_ptr), 256)?
    } else {
        String::new()
    };

    let skeleton = match parse_skeleton_at(reader, skeleton_ptr, &mut diagnostics) {
        Ok(s) => s,
        Err(e) => {
            diagnostics.push(format!("skeleton: {e}"));
            None
        }
    };

    let shader_group = if shader_group_ptr == 0 {
        None
    } else {
        Some(parse_shader_group(reader, VirtualPtr(shader_group_ptr), &mut diagnostics)?)
    };

    let mut lods = Vec::new();
    for (level, ptr) in lod_ptrs {
        if ptr == 0 {
            continue;
        }
        match parse_lod(reader, level, VirtualPtr(ptr), &mut diagnostics) {
            Ok(lod) if !lod.models.is_empty() => lods.push(lod),
            Ok(_) => {}
            Err(e) => diagnostics.push(format!("lod {} parse: {e}", level.as_str())),
        }
    }

    // Palette entries index the skeleton bone array (CodeWalker Renderable:
    // `bonetransforms[boneids[b]]`). Only checkable when this drawable carries the skeleton.
    if let Some(sk) = &skeleton {
        let bones = sk.bones.len();
        for lod in &mut lods {
            for model in &mut lod.models {
                for geom in &mut model.geometries {
                    if let Some(bad) = geom.bone_palette.iter().find(|&&b| usize::from(b) >= bones) {
                        geom.diagnostics.push(format!(
                            "bone palette entry {bad} outside skeleton bone array 0..{bones}; skin not used"
                        ));
                        geom.skin = None;
                    }
                }
            }
        }
    }

    diagnostics.push(format!(
        "drawable name={name:?} lods={} shader_group={} skeleton={}",
        lods.len(),
        shader_group.is_some(),
        skeleton.as_ref().map(|s| s.bones.len()).unwrap_or(0)
    ));

    Ok(ParsedDrawable {
        name,
        bounds,
        lod_distances,
        skeleton,
        shader_group,
        lods,
        diagnostics,
    })
}

fn parse_shader_group(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedShaderGroup> {
    reader.mark_visit(ptr.0)?;
    let texture_dictionary_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x08))?;
    let shaders_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x10))?;
    let shader_count = reader.read_u16_at(VirtualPtr(ptr.0 + 0x18))?;
    diagnostics.push(format!(
        "shader_group shaders={shader_count} shaders_ptr={shaders_pointer:#x} txd={texture_dictionary_pointer:#x}"
    ));

    let shaders = parse_shaders(reader, shaders_pointer, shader_count, diagnostics)?;

    let embedded_textures = if texture_dictionary_pointer == 0 {
        Vec::new()
    } else {
        match parse_texture_dictionary_at(reader, VirtualPtr(texture_dictionary_pointer), diagnostics)
        {
            Ok(t) => t,
            Err(e) => {
                diagnostics.push(format!("embedded txd: {e}"));
                Vec::new()
            }
        }
    };

    Ok(ParsedShaderGroup {
        texture_dictionary_pointer,
        shader_count,
        shaders,
        embedded_textures,
    })
}

fn parse_lod(
    reader: &mut ResourceReader,
    level: LodLevel,
    ptr: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedLod> {
    let header: PointerListHeader = reader.read_pointer_list_header(ptr)?;
    let n = header.entry_count();
    if n == 0 || n > 4096 {
        diagnostics.push(format!("lod {} empty/invalid count={n}", level.as_str()));
        return Ok(ParsedLod {
            level,
            models: Vec::new(),
        });
    }
    let model_ptrs = reader.read_u64_list(header.entries_pointer, n)?;
    let mut models = Vec::new();
    for mp in model_ptrs {
        if mp == 0 {
            continue;
        }
        match parse_model(reader, VirtualPtr(mp), diagnostics) {
            Ok(m) => models.push(m),
            Err(e) => diagnostics.push(format!("model @{mp:#x}: {e}")),
        }
    }
    Ok(ParsedLod { level, models })
}

fn parse_model(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedModel> {
    reader.mark_visit(ptr.0)?;
    let geometries_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x08))?;
    let geometries_count = reader.read_u16_at(VirtualPtr(ptr.0 + 0x10))? as usize;
    let shader_mapping_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x20))?;
    let skeleton_binding = reader.read_u32_at(VirtualPtr(ptr.0 + 0x28))?;
    let render_mask_flags = reader.read_u16_at(VirtualPtr(ptr.0 + 0x2C))?;

    if geometries_count > 4096 {
        return Err(AssetError::Message("geometry count too large".into()));
    }

    let shader_mapping = if shader_mapping_pointer != 0 {
        reader.read_u16_list(VirtualPtr(shader_mapping_pointer), geometries_count)?
    } else {
        Vec::new()
    };
    let geometry_ptrs = reader.read_u64_list(VirtualPtr(geometries_pointer), geometries_count)?;

    let mut geometries = Vec::new();
    for (i, gp) in geometry_ptrs.into_iter().enumerate() {
        if gp == 0 {
            continue;
        }
        let shader_id = shader_mapping.get(i).copied().unwrap_or(0);
        match parse_geometry(reader, VirtualPtr(gp), shader_id, diagnostics) {
            Ok(g) => geometries.push(g),
            Err(e) => diagnostics.push(format!("geometry @{gp:#x}: {e}")),
        }
    }

    Ok(ParsedModel {
        skeleton_binding,
        render_mask_flags,
        shader_mapping,
        geometries,
    })
}

fn parse_geometry(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    shader_id: u16,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedGeometry> {
    reader.mark_visit(ptr.0)?;
    let vertex_buffer_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x18))?;
    let index_buffer_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x38))?;
    let indices_count = reader.read_u32_at(VirtualPtr(ptr.0 + 0x58))?;
    let triangles_count = reader.read_u32_at(VirtualPtr(ptr.0 + 0x5C))?;
    let mut vertices_count = reader.read_u16_at(VirtualPtr(ptr.0 + 0x60))?;
    let vertex_stride = reader.read_u16_at(VirtualPtr(ptr.0 + 0x70))?;
    let inline_data_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x78))?;
    let bone_ids_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x68))?;
    let bone_ids_count = reader.read_u16_at(VirtualPtr(ptr.0 + 0x72))?;

    let mut geom_diag = Vec::new();
    let bone_palette = match read_bone_palette(reader, bone_ids_pointer, bone_ids_count) {
        Ok(p) => p,
        Err(e) => {
            geom_diag.push(format!("bone palette @{bone_ids_pointer:#x}: {e}"));
            Vec::new()
        }
    };
    let (vb_data, vb_stride, vb_count, decl) = parse_vertex_buffer(
        reader,
        VirtualPtr(vertex_buffer_pointer),
        VirtualPtr(inline_data_pointer),
        vertices_count as u32,
        vertex_stride,
        &mut geom_diag,
    )?;
    if vertices_count == 0 {
        vertices_count = vb_count.min(u16::MAX as u32) as u16;
    }

    let index_buffer = parse_index_buffer(reader, VirtualPtr(index_buffer_pointer), &mut geom_diag)?;

    let skin = match (&vb_data, &decl) {
        (Some(data), Some(decl)) => match decode_skin_streams(decl, data, vb_count) {
            Ok(Some(s)) if bone_palette.is_empty() => {
                geom_diag.push(format!(
                    "skin streams ({} verts) present but bone palette empty; skin not used",
                    s.vertex_count()
                ));
                None
            }
            Ok(Some(s)) => match check_palette(&s, &bone_palette) {
                Ok(()) => Some(s),
                Err(e) => {
                    geom_diag.push(format!("skin palette check: {e}"));
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                geom_diag.push(format!("skin decode: {e}"));
                None
            }
        },
        _ => None,
    };

    let mesh = if let (Some(data), Some(decl), Some(ib)) = (&vb_data, &decl, &index_buffer) {
        let indices_u16: Vec<u16> = ib
            .indices
            .iter()
            .filter_map(|&i| u16::try_from(i).ok())
            .collect();
        match decode_mesh("legacy_geom", decl, data, vb_count, &indices_u16) {
            Ok(mut m) => {
                for s in &mut m.submeshes {
                    s.material_index = shader_id as usize;
                }
                if m.is_simple_geometry() {
                    geom_diag.push("decoded mesh is simple geometry".into());
                    None
                } else {
                    Some(m)
                }
            }
            Err(e) => {
                geom_diag.push(format!("vertex decode: {e}"));
                None
            }
        }
    } else {
        None
    };

    diagnostics.extend(geom_diag.iter().cloned());
    Ok(ParsedGeometry {
        shader_id,
        indices_count,
        triangles_count,
        vertices_count,
        vertex_stride: if vertex_stride != 0 {
            vertex_stride
        } else {
            vb_stride
        },
        mesh,
        bone_palette,
        skin,
        diagnostics: geom_diag,
    })
}

/// Read `DrawableGeometry.BoneIds` (u16 palette). Null pointer or zero count is an empty palette.
fn read_bone_palette(reader: &mut ResourceReader, ptr: u64, count: u16) -> Result<Vec<u16>> {
    if ptr == 0 || count == 0 {
        return Ok(Vec::new());
    }
    let raw = reader.read_bytes_at(VirtualPtr(ptr), usize::from(count) * 2)?;
    Ok(raw
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect())
}

fn parse_vertex_buffer(
    reader: &mut ResourceReader,
    vb_ptr: VirtualPtr,
    inline_ptr: VirtualPtr,
    inline_count: u32,
    inline_stride: u16,
    diagnostics: &mut Vec<String>,
) -> Result<(Option<Vec<u8>>, u16, u32, Option<VertexDeclaration>)> {
    if !vb_ptr.is_null() {
        if let Ok(()) = reader.mark_visit(vb_ptr.0) {
            let legacy_stride = reader.read_u16_at(VirtualPtr(vb_ptr.0 + 0x08))?;
            let data1 = reader.read_u64_at(VirtualPtr(vb_ptr.0 + 0x10))?;
            let legacy_count = reader.read_u32_at(VirtualPtr(vb_ptr.0 + 0x18))?;
            let data2 = reader.read_u64_at(VirtualPtr(vb_ptr.0 + 0x20))?;
            let info = reader.read_u64_at(VirtualPtr(vb_ptr.0 + 0x30))?;

            let decl = if info != 0 {
                match read_declaration(reader, VirtualPtr(info)) {
                    Ok(d) => Some(d),
                    Err(e) => {
                        diagnostics.push(format!("vertex decl: {e}"));
                        None
                    }
                }
            } else {
                None
            };

            for (label, ptr) in [("data1", data1), ("data2", data2)] {
                if ptr == 0 || legacy_count == 0 || legacy_stride == 0 {
                    continue;
                }
                let len = (legacy_count as usize).saturating_mul(legacy_stride as usize);
                match reader.read_bytes_at(VirtualPtr(ptr), len) {
                    Ok(data) => {
                        diagnostics.push(format!(
                            "vertex_buffer via {label} count={legacy_count} stride={legacy_stride}"
                        ));
                        return Ok((Some(data), legacy_stride, legacy_count, decl));
                    }
                    Err(e) => diagnostics.push(format!("vertex {label}: {e}")),
                }
            }
        }
    }

    // Geometry-inline stream fallback (public layout).
    if !inline_ptr.is_null() && inline_count > 0 && inline_stride > 0 {
        let len = (inline_count as usize).saturating_mul(inline_stride as usize);
        if let Ok(data) = reader.read_bytes_at(inline_ptr, len) {
            diagnostics.push(format!(
                "vertex_buffer inline count={inline_count} stride={inline_stride}"
            ));
            return Ok((Some(data), inline_stride, inline_count, None));
        }
    }

    Ok((None, inline_stride, inline_count, None))
}

fn read_declaration(reader: &mut ResourceReader, ptr: VirtualPtr) -> Result<VertexDeclaration> {
    let raw = reader.read_bytes_at(ptr, 16)?;
    VertexDeclaration::parse(&raw)
}

fn parse_index_buffer(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<Option<ParsedIndexBuffer>> {
    if ptr.is_null() {
        return Ok(None);
    }
    reader.mark_visit(ptr.0)?;
    let indices_count = reader.read_u32_at(VirtualPtr(ptr.0 + 0x08))?;
    let legacy_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x10))?;
    if legacy_pointer != 0 && indices_count > 0 {
        let bytes = reader.read_bytes_at(VirtualPtr(legacy_pointer), indices_count as usize * 2)?;
        let indices: Vec<u32> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]) as u32)
            .collect();
        diagnostics.push(format!("index_buffer legacy count={indices_count}"));
        return Ok(Some(ParsedIndexBuffer {
            indices_count,
            indices,
        }));
    }
    Ok(None)
}

// ─── Synthetic legacy RSC fixture (complex geometry, public offsets) ─────────

/// Build an RSC7 resource whose system segment uses the public Drawable layout
/// and whose graphics stream holds a **complex** PNCT mesh (not a quad/triangle).
pub fn build_synthetic_legacy_ydr() -> Result<Vec<u8>> {
    let mesh = Mesh::complex_prop_assembly();
    mesh.assert_not_simple_geometry();
    let (vert_bytes, indices) = pack_mesh_pnct(&mesh)?;
    let vertex_count = mesh.vertices.len() as u32;
    let index_count = indices.len() as u32;
    let stride = 36u16;

    let mut system = vec![0u8; 0x1000];
    let mut graphics = Vec::with_capacity(vert_bytes.len() + indices.len() * 2);
    graphics.extend_from_slice(&vert_bytes);
    let index_gfx_off = graphics.len();
    for i in &indices {
        graphics.extend_from_slice(&i.to_le_bytes());
    }
    // Round graphics up for page packing
    while graphics.len() % 0x200 != 0 {
        graphics.push(0);
    }

    // Drawable root
    write_u32(&mut system, 0x04, 1);
    write_u64(&mut system, 0x10, SYSTEM_BASE + 0x600); // ShaderGroup
    write_u64(&mut system, 0x18, SYSTEM_BASE + 0xA00); // Skeleton
    write_f32(&mut system, 0x20, 0.0); // center
    write_f32(&mut system, 0x24, 0.0);
    write_f32(&mut system, 0x28, 0.0);
    write_f32(&mut system, 0x2C, 3.0); // sphere radius
    write_f32(&mut system, 0x30, -2.0); // box min
    write_f32(&mut system, 0x34, -1.0);
    write_f32(&mut system, 0x38, -2.0);
    write_f32(&mut system, 0x40, 2.0); // box max
    write_f32(&mut system, 0x44, 1.0);
    write_f32(&mut system, 0x48, 2.0);
    write_u64(&mut system, 0x50, SYSTEM_BASE + 0x200); // High LOD list
    write_f32(&mut system, 0x70, 120.0);
    write_f32(&mut system, 0x74, 60.0);
    write_f32(&mut system, 0x78, 30.0);
    write_f32(&mut system, 0x7C, 15.0);
    write_u64(&mut system, 0xA8, SYSTEM_BASE + 0x400); // name
    {
        let name = b"openrage_prop\0";
        system[0x400..0x400 + name.len()].copy_from_slice(name);
    }

    // Pointer list header → one model
    write_u64(&mut system, 0x200, SYSTEM_BASE + 0x210);
    write_u16(&mut system, 0x208, 1);
    write_u16(&mut system, 0x20A, 1);
    write_u64(&mut system, 0x210, SYSTEM_BASE + 0x240);

    // DrawableModel
    write_u32(&mut system, 0x240, 0x4066_5C98); // VFT placeholder (not relied upon)
    write_u32(&mut system, 0x244, 1);
    write_u64(&mut system, 0x248, SYSTEM_BASE + 0x280); // geometries ptr list
    write_u16(&mut system, 0x250, 1);
    write_u16(&mut system, 0x252, 1);
    write_u64(&mut system, 0x258, 0); // bounds ptr unused
    write_u64(&mut system, 0x260, SYSTEM_BASE + 0x290); // shader mapping
    write_u32(&mut system, 0x268, 0);
    write_u16(&mut system, 0x26C, 0x00FF);
    write_u16(&mut system, 0x26E, 1);
    write_u64(&mut system, 0x280, SYSTEM_BASE + 0x300); // geometry[0]
    write_u16(&mut system, 0x290, 0); // shader id 0

    // DrawableGeometry
    write_u64(&mut system, 0x300 + 0x18, SYSTEM_BASE + 0x480);
    write_u64(&mut system, 0x300 + 0x38, SYSTEM_BASE + 0x580);
    write_u32(&mut system, 0x300 + 0x58, index_count);
    write_u32(&mut system, 0x300 + 0x5C, index_count / 3);
    write_u16(&mut system, 0x300 + 0x60, vertex_count as u16);
    write_u16(&mut system, 0x300 + 0x62, 3);
    write_u16(&mut system, 0x300 + 0x70, stride);
    write_u64(&mut system, 0x300 + 0x78, GRAPHICS_BASE); // inline also points at verts

    // VertexBuffer
    write_u16(&mut system, 0x480 + 0x08, stride);
    write_u64(&mut system, 0x480 + 0x10, GRAPHICS_BASE);
    write_u32(&mut system, 0x480 + 0x18, vertex_count);
    write_u64(&mut system, 0x480 + 0x30, SYSTEM_BASE + 0x760);

    // VertexDeclaration PNCT / GTAV1
    write_u32(&mut system, 0x760, 89);
    write_u16(&mut system, 0x764, stride);
    write_u8(&mut system, 0x766, 0);
    write_u8(&mut system, 0x767, 4);
    write_u64(&mut system, 0x768, TYPES_GTAV1);

    // IndexBuffer
    write_u32(&mut system, 0x580 + 0x08, index_count);
    write_u64(
        &mut system,
        0x580 + 0x10,
        GRAPHICS_BASE + index_gfx_off as u64,
    );

    // ShaderGroup + ShaderFX with DiffuseSampler + SPS vector params.
    // 0x600 ShaderGroup, 0x640 ptrs, 0x650 ShaderFX, 0x680 params (3×16),
    // 0x6B0 vector values (2×16), 0x6D0 hashes (3×u32), 0x800 TextureBase.
    write_u32(&mut system, 0x600, 0);
    write_u32(&mut system, 0x604, 1);
    write_u64(&mut system, 0x608, 0);
    write_u64(&mut system, 0x610, SYSTEM_BASE + 0x640);
    write_u16(&mut system, 0x618, 1);
    write_u16(&mut system, 0x61A, 1);
    write_u64(&mut system, 0x640, SYSTEM_BASE + 0x650);

    write_u64(&mut system, 0x650, SYSTEM_BASE + 0x680);
    write_u32(&mut system, 0x658, jenkins_lowercase("normal"));
    write_u32(&mut system, 0x65C, 0);
    write_u8(&mut system, 0x660, 3); // ParameterCount
    write_u8(&mut system, 0x661, 0);
    write_u16(&mut system, 0x662, 32768);
    write_u16(&mut system, 0x664, 48);
    write_u16(&mut system, 0x666, 80);
    write_u32(&mut system, 0x668, jenkins_lowercase("normal.sps"));
    write_u32(&mut system, 0x66C, 0);
    write_u32(&mut system, 0x670, 0xFF00);
    write_u16(&mut system, 0x674, 0);
    write_u8(&mut system, 0x676, 0);
    write_u8(&mut system, 0x677, 1);

    // Param[0] texture, Param[1..2] float4
    write_u8(&mut system, 0x680, 0);
    write_u64(&mut system, 0x688, SYSTEM_BASE + 0x800);
    write_u8(&mut system, 0x690, 1);
    write_u64(&mut system, 0x698, SYSTEM_BASE + 0x6B0);
    write_u8(&mut system, 0x6A0, 1);
    write_u64(&mut system, 0x6A8, SYSTEM_BASE + 0x6C0);
    // Vector payloads
    write_f32(&mut system, 0x6B0, 1.0); // HardAlphaBlend.x
    write_f32(&mut system, 0x6C0, 0.5); // specularIntensityMult.x
    write_f32(&mut system, 0x6C4, 0.0);
    // hashes after 3*16 records + 2*16 values = 0x680+0x50 = 0x6D0
    write_u32(&mut system, 0x6D0, DIFFUSE_SAMPLER);
    write_u32(&mut system, 0x6D4, HARD_ALPHA_BLEND);
    write_u32(&mut system, 0x6D8, SPECULAR_INTENSITY_MULT);

    write_u64(&mut system, 0x800 + 0x28, SYSTEM_BASE + 0x880);
    {
        let name = b"prop_albedo\0";
        system[0x880..0x880 + name.len()].copy_from_slice(name);
    }

    // Skeleton @0xA00 (112 bytes) + bones block @0xB00
    write_u64(&mut system, 0xA00 + 0x20, SYSTEM_BASE + 0xB00); // BonesPointer
    write_u64(&mut system, 0xA00 + 0x38, SYSTEM_BASE + 0xC00); // ParentIndices
    write_u16(&mut system, 0xA00 + 0x5C, 1);
    write_u16(&mut system, 0xA00 + 0x5E, 2); // BonesCount
    // Bones block: 16-byte header then 2×80 Bone
    write_bone(
        &mut system,
        0xB10,
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
        -1,
        0,
        0,
        SYSTEM_BASE + 0xC20,
    );
    write_bone(
        &mut system,
        0xB10 + 80,
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        0,
        1,
        11816,
        SYSTEM_BASE + 0xC30,
    );
    write_i16(&mut system, 0xC00, -1);
    write_i16(&mut system, 0xC02, 0);
    {
        let root = b"root\0";
        let child = b"spine\0";
        system[0xC20..0xC20 + root.len()].copy_from_slice(root);
        system[0xC30..0xC30 + child.len()].copy_from_slice(child);
    }

    // Stored matrices as CodeWalker `Skeleton.BuildTransformations` writes them (D3D row-major):
    // Transformations @0x30 = local with Column4 replaced by an arbitrary TransformUnk;
    // TransformationsInverted @0x28 = inverse global with Column4 = 0 (so M44 = 0).
    write_u64(&mut system, 0xA00 + 0x30, SYSTEM_BASE + 0xD00);
    write_u64(&mut system, 0xA00 + 0x28, SYSTEM_BASE + 0xD80);
    write_d3d_translation(&mut system, 0xD00, [0.0, 0.0, 0.0], FIXTURE_TRANSFORM_UNK);
    write_d3d_translation(&mut system, 0xD40, [0.0, 1.0, 0.0], FIXTURE_TRANSFORM_UNK);
    write_d3d_translation(&mut system, 0xD80, [0.0, 0.0, 0.0], [0.0; 4]);
    write_d3d_translation(&mut system, 0xDC0, [0.0, -1.0, 0.0], [0.0; 4]);

    // Geometry bone palette: two slots → skeleton bones 0 and 1.
    write_u64(&mut system, 0x300 + 0x68, SYSTEM_BASE + 0xE00);
    write_u16(&mut system, 0x300 + 0x72, 2);
    write_u16(&mut system, 0xE00, 0);
    write_u16(&mut system, 0xE02, 1);

    Ok(ResourceFile::build(165, &system, &graphics)?)
}

/// Fourth-column value written into the fixture's stored local transforms.
pub const FIXTURE_TRANSFORM_UNK: [f32; 4] = [0.0, 4.0, -3.0, 0.0];

/// Identity-rotation D3D matrix: Row4 = translation, Column4 (M14, M24, M34, M44) = `column4`.
fn write_d3d_translation(data: &mut [u8], offset: usize, translation: [f32; 3], column4: [f32; 4]) {
    let mut m = [0f32; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[12] = translation[0];
    m[13] = translation[1];
    m[14] = translation[2];
    m[3] = column4[0];
    m[7] = column4[1];
    m[11] = column4[2];
    m[15] = column4[3];
    for (i, v) in m.iter().enumerate() {
        write_f32(data, offset + i * 4, *v);
    }
}

fn write_bone(
    data: &mut [u8],
    offset: usize,
    rotation: [f32; 4],
    translation: [f32; 3],
    parent: i16,
    index: i16,
    tag: u16,
    name_ptr: u64,
) {
    for (i, v) in rotation.iter().enumerate() {
        write_f32(data, offset + i * 4, *v);
    }
    write_f32(data, offset + 16, translation[0]);
    write_f32(data, offset + 20, translation[1]);
    write_f32(data, offset + 24, translation[2]);
    write_f32(data, offset + 32, 1.0);
    write_f32(data, offset + 36, 1.0);
    write_f32(data, offset + 40, 1.0);
    write_f32(data, offset + 44, 1.0);
    write_i16(data, offset + 48, -1); // next sibling
    write_i16(data, offset + 50, parent);
    write_u64(data, offset + 56, name_ptr);
    write_u16(data, offset + 64, 0); // flags
    write_i16(data, offset + 66, index);
    write_u16(data, offset + 68, tag);
    write_i16(data, offset + 70, index); // Index2
}

fn write_u8(data: &mut [u8], offset: usize, value: u8) {
    data[offset] = value;
}
fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}
fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn write_u64(data: &mut [u8], offset: usize, value: u64) {
    data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}
fn write_f32(data: &mut [u8], offset: usize, value: f32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn write_i16(data: &mut [u8], offset: usize, value: i16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_legacy_ydr_complex_mesh() {
        let bytes = build_synthetic_legacy_ydr().unwrap();
        let file = ResourceFile::parse(&bytes).unwrap();
        let d = parse_drawable(&file).unwrap();
        assert_eq!(d.name, "openrage_prop");
        assert!(!d.lods.is_empty());
        let mesh = d.merged_mesh().expect("decoded mesh");
        mesh.assert_not_simple_geometry();
        assert!(mesh.vertices.len() > 200);
        assert!(mesh.indices.len() / 3 > 400);
        let sg = d.shader_group.as_ref().expect("shader group");
        assert_eq!(sg.shaders.len(), 1);
        assert_eq!(
            sg.shaders[0].diffuse_texture_name(),
            Some("prop_albedo")
        );
        let mats = d.materials();
        assert_eq!(mats[0].diffuse_texture.as_deref(), Some("prop_albedo"));
        assert!(mats[0].transparent, "HardAlphaBlend.x=1 → transparent");
        assert!((mats[0].metallic - 0.5).abs() < 1e-5);
        assert!(mats[0]
            .shader_params
            .iter()
            .any(|(k, _)| k == "HardAlphaBlend"));
        assert!(mats[0]
            .shader_params
            .iter()
            .any(|(k, _)| k == "specularIntensityMult"));
        let sk = d.skeleton.as_ref().expect("skeleton");
        assert_eq!(sk.bones.len(), 2);
        assert_eq!(sk.bones[0].name, "root");
        assert_eq!(sk.bones[1].tag, 11816);
        assert_eq!(sk.parent_indices[1], 0);
        let palette = &d.lods[0].models[0].geometries[0].bone_palette;
        assert_eq!(palette, &vec![0u16, 1]);
    }

    #[test]
    fn stored_skeleton_matrices_are_made_affine_and_unknown_column_kept() {
        let bytes = build_synthetic_legacy_ydr().unwrap();
        let d = parse_drawable(&ResourceFile::parse(&bytes).unwrap()).unwrap();
        let sk = d.skeleton.as_ref().unwrap();
        assert_eq!(sk.transform_unk, vec![FIXTURE_TRANSFORM_UNK; 2]);
        for m in sk.local_transforms.iter().chain(&sk.inverse_binds) {
            assert_eq!([m[3], m[7], m[11], m[15]], [0.0, 0.0, 0.0, 1.0]);
        }
        // Translation survives in memory row 4 (glam column 3).
        assert_eq!(sk.local_transforms[1][13], 1.0);
        assert_eq!(sk.inverse_binds[1][13], -1.0);
    }

    #[test]
    fn palette_entry_beyond_skeleton_is_reported() {
        let bytes = build_synthetic_legacy_ydr().unwrap();
        let mut file = ResourceFile::parse(&bytes).unwrap();
        // Slot 1 → bone 7 on a two-bone skeleton.
        file.system[0xE02..0xE04].copy_from_slice(&7u16.to_le_bytes());
        let d = parse_drawable(&file).unwrap();
        let g = &d.lods[0].models[0].geometries[0];
        assert!(g
            .diagnostics
            .iter()
            .any(|m| m.contains("outside skeleton bone array")));
    }

    #[test]
    fn pointer_list_helpers() {
        let mut sys = vec![0u8; 0x40];
        write_u64(&mut sys, 0x00, SYSTEM_BASE + 0x20);
        write_u16(&mut sys, 0x08, 2);
        write_u16(&mut sys, 0x0A, 2);
        write_u64(&mut sys, 0x20, SYSTEM_BASE + 0x100);
        write_u64(&mut sys, 0x28, SYSTEM_BASE + 0x200);
        let mut r = ResourceReader::from_segments(sys, vec![]);
        let h = r
            .read_pointer_list_header(VirtualPtr::system(0))
            .unwrap();
        assert_eq!(h.entry_count(), 2);
        let list = r.read_u64_list(h.entries_pointer, 2).unwrap();
        assert_eq!(list[0], SYSTEM_BASE + 0x100);
    }
}
