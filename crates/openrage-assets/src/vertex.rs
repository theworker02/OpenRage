// One bad stride and the entire model goes through the windshield.
//! GTA V legacy vertex declaration decode — ORKB `fmt.vertex-declaration.gta5`.
//!
//! Layout corroborated from public CodeWalker `VertexType` / drawable docs and
//! community format references (blancodagoat §18, rage-formats docs). Clean-room
//! reimplementation — no proprietary code.

use crate::error::{AssetError, Result};
use crate::mesh::{Mesh, SubMesh, Vertex};

/// Common GTAV1 type nibble pack used by most drawables (CodeWalker `GTAV1`).
pub const TYPES_GTAV1: u64 = 0x7755_5555_5599_6996;

/// PNCT (Position+Normal+Colour0+TexCoord0) — CodeWalker `VertexType::Default = 89`.
pub const FLAGS_PNCT: u32 = 89;
pub const STRIDE_PNCT: u16 = 36;

/// PNCTX (+Tangent) — CodeWalker `VertexType::DefaultEx = 16473`.
pub const FLAGS_PNCTX: u32 = 16473;
pub const STRIDE_PNCTX: u16 = 52;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexSemantic {
    Position,
    BlendWeights,
    BlendIndices,
    Normal,
    Colour0,
    Colour1,
    TexCoord0,
    TexCoord1,
    TexCoord2,
    TexCoord3,
    TexCoord4,
    TexCoord5,
    TexCoord6,
    TexCoord7,
    Tangent,
    Binormal,
    Unknown(u8),
}

impl VertexSemantic {
    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Self::Position,
            1 => Self::BlendWeights,
            2 => Self::BlendIndices,
            3 => Self::Normal,
            4 => Self::Colour0,
            5 => Self::Colour1,
            6 => Self::TexCoord0,
            7 => Self::TexCoord1,
            8 => Self::TexCoord2,
            9 => Self::TexCoord3,
            10 => Self::TexCoord4,
            11 => Self::TexCoord5,
            12 => Self::TexCoord6,
            13 => Self::TexCoord7,
            14 => Self::Tangent,
            15 => Self::Binormal,
            v => Self::Unknown(v),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Position => "Position",
            Self::BlendWeights => "BlendWeights",
            Self::BlendIndices => "BlendIndices",
            Self::Normal => "Normal",
            Self::Colour0 => "Colour0",
            Self::Colour1 => "Colour1",
            Self::TexCoord0 => "TexCoord0",
            Self::TexCoord1 => "TexCoord1",
            Self::TexCoord2 => "TexCoord2",
            Self::TexCoord3 => "TexCoord3",
            Self::TexCoord4 => "TexCoord4",
            Self::TexCoord5 => "TexCoord5",
            Self::TexCoord6 => "TexCoord6",
            Self::TexCoord7 => "TexCoord7",
            Self::Tangent => "Tangent",
            Self::Binormal => "Binormal",
            Self::Unknown(_) => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexComponentType {
    Nothing,
    Half2,
    Float,
    Half4,
    FloatUnknown,
    Float2,
    Float3,
    Float4,
    UByte4,
    Colour,
    Rgba8Snorm,
    Unknown(u8),
}

impl VertexComponentType {
    pub fn from_nibble(value: u8) -> Self {
        match value {
            0 => Self::Nothing,
            1 => Self::Half2,
            2 => Self::Float,
            3 => Self::Half4,
            4 => Self::FloatUnknown,
            5 => Self::Float2,
            6 => Self::Float3,
            7 => Self::Float4,
            8 => Self::UByte4,
            9 => Self::Colour,
            10 => Self::Rgba8Snorm,
            v => Self::Unknown(v),
        }
    }

    pub fn nibble(self) -> u8 {
        match self {
            Self::Nothing => 0,
            Self::Half2 => 1,
            Self::Float => 2,
            Self::Half4 => 3,
            Self::FloatUnknown => 4,
            Self::Float2 => 5,
            Self::Float3 => 6,
            Self::Float4 => 7,
            Self::UByte4 => 8,
            Self::Colour => 9,
            Self::Rgba8Snorm => 10,
            Self::Unknown(v) => v,
        }
    }

    pub fn size_in_bytes(self) -> u8 {
        match self {
            Self::Nothing | Self::FloatUnknown | Self::Unknown(_) => 0,
            Self::Half2 | Self::Float | Self::UByte4 | Self::Colour | Self::Rgba8Snorm => 4,
            Self::Half4 | Self::Float2 => 8,
            Self::Float3 => 12,
            Self::Float4 => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexComponent {
    pub semantic: VertexSemantic,
    pub semantic_index: u8,
    pub component_type: VertexComponentType,
    pub offset: u16,
    pub size: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexDeclaration {
    pub flags: u32,
    pub stride: u16,
    pub unknown_6h: u8,
    pub count: u8,
    pub types: u64,
    pub components: Vec<VertexComponent>,
}

impl VertexDeclaration {
    /// Parse the 16-byte declaration block.
    pub fn parse(raw: &[u8]) -> Result<Self> {
        if raw.len() < 16 {
            return Err(AssetError::Message("vertex declaration truncated".into()));
        }
        let flags = u32::from_le_bytes(raw[0..4].try_into().unwrap());
        let stride = u16::from_le_bytes(raw[4..6].try_into().unwrap());
        let unknown_6h = raw[6];
        let count = raw[7];
        let types = u64::from_le_bytes(raw[8..16].try_into().unwrap());

        let mut components = Vec::new();
        let mut offset = 0u16;
        for semantic_index in 0..16u8 {
            if ((flags >> semantic_index) & 1) == 0 {
                continue;
            }
            let component_type =
                VertexComponentType::from_nibble(((types >> (semantic_index * 4)) & 0xF) as u8);
            let size = component_type.size_in_bytes();
            components.push(VertexComponent {
                semantic: VertexSemantic::from_index(semantic_index),
                semantic_index,
                component_type,
                offset,
                size,
            });
            offset = offset
                .checked_add(u16::from(size))
                .ok_or_else(|| AssetError::Message("vertex decl offset overflow".into()))?;
        }

        if offset != 0 && offset != stride {
            return Err(AssetError::Message(format!(
                "vertex declaration stride mismatch: sum={offset} declared={stride}"
            )));
        }
        if count as usize != 0 && count as usize != components.len() {
            // Soft mismatch: still usable; caller can log.
        }

        Ok(Self {
            flags,
            stride,
            unknown_6h,
            count,
            types,
            components,
        })
    }

    pub fn to_bytes(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.flags.to_le_bytes());
        out[4..6].copy_from_slice(&self.stride.to_le_bytes());
        out[6] = self.unknown_6h;
        out[7] = self.count;
        out[8..16].copy_from_slice(&self.types.to_le_bytes());
        out
    }

    pub fn pnct() -> Self {
        Self::parse(&[
            0x59, 0x00, 0x00, 0x00, // flags 89
            0x24, 0x00, // stride 36
            0x00, 0x04, // unk, count
            0x96, 0x69, 0x99, 0x55, 0x55, 0x55, 0x55, 0x77, // TYPES_GTAV1 LE
        ])
        .expect("pnct declaration")
    }

    pub fn pnctx() -> Self {
        Self::parse(&[
            0x59, 0x40, 0x00, 0x00, // flags 16473
            0x34, 0x00, // stride 52
            0x00, 0x05,
            0x96, 0x69, 0x99, 0x55, 0x55, 0x55, 0x55, 0x77,
        ])
        .expect("pnctx declaration")
    }

    pub fn validate_known_presets(&self) -> Option<&'static str> {
        if self.flags == FLAGS_PNCT && self.stride == STRIDE_PNCT {
            Some("PNCT")
        } else if self.flags == FLAGS_PNCTX && self.stride == STRIDE_PNCTX {
            Some("PNCTX")
        } else {
            None
        }
    }
}

/// Decode interleaved vertex + u16 index streams into a normalized [`Mesh`].
pub fn decode_mesh(
    name: &str,
    decl: &VertexDeclaration,
    vertex_data: &[u8],
    vertex_count: u32,
    indices_u16: &[u16],
) -> Result<Mesh> {
    let stride = decl.stride as usize;
    if stride == 0 {
        return Err(AssetError::Message("zero vertex stride".into()));
    }
    let need = (vertex_count as usize)
        .checked_mul(stride)
        .ok_or_else(|| AssetError::Message("vertex buffer size overflow".into()))?;
    if vertex_data.len() < need {
        return Err(AssetError::Message(format!(
            "vertex data short: have {} need {need}",
            vertex_data.len()
        )));
    }

    let mut vertices = Vec::with_capacity(vertex_count as usize);
    for i in 0..vertex_count as usize {
        let base = i * stride;
        let slice = &vertex_data[base..base + stride];
        vertices.push(decode_vertex(decl, slice)?);
    }

    let indices: Vec<u32> = indices_u16.iter().map(|&i| u32::from(i)).collect();
    let index_count = indices.len() as u32;
    Ok(Mesh {
        name: name.into(),
        vertices,
        indices,
        submeshes: vec![SubMesh {
            name: "geom0".into(),
            material_index: 0,
            index_start: 0,
            index_count,
        }],
        orkb_ids: vec![
            "norm.mesh".into(),
            "fmt.vertex-declaration.gta5".into(),
        ],
    })
}

fn decode_vertex(decl: &VertexDeclaration, slice: &[u8]) -> Result<Vertex> {
    let mut v = Vertex::pos(0.0, 0.0, 0.0);
    for c in &decl.components {
        let off = c.offset as usize;
        let size = c.size as usize;
        if off + size > slice.len() {
            return Err(AssetError::Message(format!(
                "component {} past stride",
                c.semantic.as_str()
            )));
        }
        let bytes = &slice[off..off + size];
        match c.semantic {
            VertexSemantic::Position => {
                let p = read_vec3(c.component_type, bytes)?;
                v.position = p;
            }
            VertexSemantic::Normal => {
                v.normal = read_vec3(c.component_type, bytes)?;
            }
            VertexSemantic::Colour0 => {
                let rgba = read_rgba8(c.component_type, bytes)?;
                v.color = [
                    rgba[0] as f32 / 255.0,
                    rgba[1] as f32 / 255.0,
                    rgba[2] as f32 / 255.0,
                    rgba[3] as f32 / 255.0,
                ];
            }
            VertexSemantic::TexCoord0 => {
                let uv = read_vec2(c.component_type, bytes)?;
                // GTA often stores V negated; keep raw and let materials wrap.
                v.uv = uv;
            }
            VertexSemantic::Tangent => {
                v.tangent = read_vec4(c.component_type, bytes)?;
            }
            _ => {}
        }
    }
    Ok(v)
}

fn read_f32(bytes: &[u8], off: usize) -> f32 {
    f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

fn read_vec2(ty: VertexComponentType, bytes: &[u8]) -> Result<[f32; 2]> {
    Ok(match ty {
        VertexComponentType::Float2 => [read_f32(bytes, 0), read_f32(bytes, 4)],
        VertexComponentType::Half2 => [f16_to_f32(u16::from_le_bytes([bytes[0], bytes[1]])), f16_to_f32(u16::from_le_bytes([bytes[2], bytes[3]]))],
        other => {
            return Err(AssetError::Message(format!(
                "unsupported vec2 type {:?}",
                other
            )));
        }
    })
}

fn read_vec3(ty: VertexComponentType, bytes: &[u8]) -> Result<[f32; 3]> {
    Ok(match ty {
        VertexComponentType::Float3 => [read_f32(bytes, 0), read_f32(bytes, 4), read_f32(bytes, 8)],
        VertexComponentType::Float4 => [read_f32(bytes, 0), read_f32(bytes, 4), read_f32(bytes, 8)],
        VertexComponentType::Rgba8Snorm => {
            let s = |b: u8| (b as f32 / 255.0) * 2.0 - 1.0;
            [s(bytes[0]), s(bytes[1]), s(bytes[2])]
        }
        other => {
            return Err(AssetError::Message(format!(
                "unsupported vec3 type {:?}",
                other
            )));
        }
    })
}

fn read_vec4(ty: VertexComponentType, bytes: &[u8]) -> Result<[f32; 4]> {
    Ok(match ty {
        VertexComponentType::Float4 => {
            [read_f32(bytes, 0), read_f32(bytes, 4), read_f32(bytes, 8), read_f32(bytes, 12)]
        }
        VertexComponentType::Half4 => [
            f16_to_f32(u16::from_le_bytes([bytes[0], bytes[1]])),
            f16_to_f32(u16::from_le_bytes([bytes[2], bytes[3]])),
            f16_to_f32(u16::from_le_bytes([bytes[4], bytes[5]])),
            f16_to_f32(u16::from_le_bytes([bytes[6], bytes[7]])),
        ],
        VertexComponentType::Colour | VertexComponentType::UByte4 => {
            let rgba = [bytes[0], bytes[1], bytes[2], bytes[3]];
            [
                rgba[0] as f32 / 255.0,
                rgba[1] as f32 / 255.0,
                rgba[2] as f32 / 255.0,
                rgba[3] as f32 / 255.0,
            ]
        }
        other => {
            return Err(AssetError::Message(format!(
                "unsupported vec4 type {:?}",
                other
            )));
        }
    })
}

fn read_rgba8(ty: VertexComponentType, bytes: &[u8]) -> Result<[u8; 4]> {
    Ok(match ty {
        VertexComponentType::Colour | VertexComponentType::UByte4 => {
            [bytes[0], bytes[1], bytes[2], bytes[3]]
        }
        other => {
            return Err(AssetError::Message(format!(
                "unsupported colour type {:?}",
                other
            )));
        }
    })
}

/// IEEE-754 binary16 → f32 (no external crate).
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1F) as u32;
    let frac = (bits & 0x3FF) as u32;
    let out = if exp == 0 {
        if frac == 0 {
            sign << 31
        } else {
            // subnormal
            let mut f = frac;
            let mut e = 127 - 15 + 1;
            while (f & 0x400) == 0 {
                f <<= 1;
                e -= 1;
            }
            f &= 0x3FF;
            (sign << 31) | (e << 23) | (f << 13)
        }
    } else if exp == 31 {
        (sign << 31) | (0xFF << 23) | (frac << 13)
    } else {
        (sign << 31) | ((exp + (127 - 15)) << 23) | (frac << 13)
    };
    f32::from_bits(out)
}

/// Pack a normalized [`crate::mesh::Mesh`] into PNCT bytes + u16 indices.
/// Rejects simple geometry (quads/cubes) — fixtures must be complex assemblies.
pub fn pack_mesh_pnct(mesh: &crate::mesh::Mesh) -> Result<(Vec<u8>, Vec<u16>)> {
    mesh.assert_not_simple_geometry();
    if mesh.vertices.len() > u16::MAX as usize {
        return Err(AssetError::Message("too many vertices for u16 indices".into()));
    }
    let mut verts = Vec::with_capacity(mesh.vertices.len() * 36);
    for v in &mesh.vertices {
        let colour = [
            (v.color[0].clamp(0.0, 1.0) * 255.0) as u8,
            (v.color[1].clamp(0.0, 1.0) * 255.0) as u8,
            (v.color[2].clamp(0.0, 1.0) * 255.0) as u8,
            (v.color[3].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        verts.extend_from_slice(&pack_pnct(v.position, v.normal, colour, v.uv));
    }
    let mut indices = Vec::with_capacity(mesh.indices.len());
    for &i in &mesh.indices {
        if i > u16::MAX as u32 {
            return Err(AssetError::Message("index exceeds u16".into()));
        }
        indices.push(i as u16);
    }
    Ok((verts, indices))
}

/// Pack a PNCT interleaved vertex (36 bytes).
pub fn pack_pnct(position: [f32; 3], normal: [f32; 3], colour: [u8; 4], uv: [f32; 2]) -> [u8; 36] {
    let mut out = [0u8; 36];
    out[0..4].copy_from_slice(&position[0].to_le_bytes());
    out[4..8].copy_from_slice(&position[1].to_le_bytes());
    out[8..12].copy_from_slice(&position[2].to_le_bytes());
    out[12..16].copy_from_slice(&normal[0].to_le_bytes());
    out[16..20].copy_from_slice(&normal[1].to_le_bytes());
    out[20..24].copy_from_slice(&normal[2].to_le_bytes());
    out[24..28].copy_from_slice(&colour);
    out[28..32].copy_from_slice(&uv[0].to_le_bytes());
    out[32..36].copy_from_slice(&uv[1].to_le_bytes());
    out
}

/// ORAF kind=2 packed geometry: declaration + verts + u16 indices + optional submeshes.
pub fn build_oraf_vertex_pack(
    decl: &VertexDeclaration,
    vertex_data: &[u8],
    vertex_count: u32,
    indices: &[u16],
) -> Vec<u8> {
    build_oraf_vertex_pack_with_submeshes(decl, vertex_data, vertex_count, indices, &[])
}

pub fn build_oraf_vertex_pack_with_submeshes(
    decl: &VertexDeclaration,
    vertex_data: &[u8],
    vertex_count: u32,
    indices: &[u16],
    submeshes: &[crate::mesh::SubMesh],
) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&decl.to_bytes());
    payload.extend_from_slice(&vertex_count.to_le_bytes());
    payload.extend_from_slice(&(indices.len() as u32).to_le_bytes());
    payload.extend_from_slice(vertex_data);
    for i in indices {
        payload.extend_from_slice(&i.to_le_bytes());
    }
    if !submeshes.is_empty() {
        payload.extend_from_slice(b"SMSH");
        payload.extend_from_slice(&(submeshes.len() as u32).to_le_bytes());
        for s in submeshes {
            payload.extend_from_slice(&(s.material_index as u32).to_le_bytes());
            payload.extend_from_slice(&s.index_start.to_le_bytes());
            payload.extend_from_slice(&s.index_count.to_le_bytes());
            let name = s.name.as_bytes();
            let n = (name.len().min(255)) as u8;
            payload.push(n);
            payload.extend_from_slice(&name[..n as usize]);
        }
    }
    payload
}

pub fn parse_oraf_vertex_pack(payload: &[u8]) -> Result<(VertexDeclaration, Mesh)> {
    if payload.len() < 16 + 8 {
        return Err(AssetError::Message("ORAF vertex pack truncated".into()));
    }
    let decl = VertexDeclaration::parse(&payload[0..16])?;
    let vertex_count = u32::from_le_bytes(payload[16..20].try_into().unwrap());
    let index_count = u32::from_le_bytes(payload[20..24].try_into().unwrap()) as usize;
    let stride = decl.stride as usize;
    let vert_bytes = (vertex_count as usize)
        .checked_mul(stride)
        .ok_or_else(|| AssetError::Message("vert size overflow".into()))?;
    let vert_start = 24;
    let vert_end = vert_start + vert_bytes;
    let idx_end = vert_end + index_count * 2;
    if payload.len() < idx_end {
        return Err(AssetError::Message("ORAF vertex pack data short".into()));
    }
    let mut indices = Vec::with_capacity(index_count);
    for i in 0..index_count {
        let o = vert_end + i * 2;
        indices.push(u16::from_le_bytes(payload[o..o + 2].try_into().unwrap()));
    }
    let mut mesh = decode_mesh(
        "oraf_geom",
        &decl,
        &payload[vert_start..vert_end],
        vertex_count,
        &indices,
    )?;
    // Optional SMSH submesh table (multi-part assemblies).
    let mut cursor = idx_end;
    if payload.len() >= cursor + 8 && &payload[cursor..cursor + 4] == b"SMSH" {
        cursor += 4;
        let sc = u32::from_le_bytes(payload[cursor..cursor + 4].try_into().unwrap()) as usize;
        cursor += 4;
        let mut subs = Vec::with_capacity(sc);
        for _ in 0..sc {
            if cursor + 13 > payload.len() {
                return Err(AssetError::Message("ORAF SMSH truncated".into()));
            }
            let material_index =
                u32::from_le_bytes(payload[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;
            let index_start = u32::from_le_bytes(payload[cursor..cursor + 4].try_into().unwrap());
            cursor += 4;
            let index_count = u32::from_le_bytes(payload[cursor..cursor + 4].try_into().unwrap());
            cursor += 4;
            let n = payload[cursor] as usize;
            cursor += 1;
            if cursor + n > payload.len() {
                return Err(AssetError::Message("ORAF SMSH name truncated".into()));
            }
            let name = String::from_utf8_lossy(&payload[cursor..cursor + n]).into_owned();
            cursor += n;
            subs.push(crate::mesh::SubMesh {
                name,
                material_index,
                index_start,
                index_count,
            });
        }
        if !subs.is_empty() {
            mesh.submeshes = subs;
        }
    }
    Ok((decl, mesh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pnct_declaration_offsets() {
        let d = VertexDeclaration::pnct();
        assert_eq!(d.flags, FLAGS_PNCT);
        assert_eq!(d.stride, STRIDE_PNCT);
        assert_eq!(d.components.len(), 4);
        assert_eq!(d.components[0].semantic, VertexSemantic::Position);
        assert_eq!(d.components[0].offset, 0);
        assert_eq!(d.components[1].semantic, VertexSemantic::Normal);
        assert_eq!(d.components[1].offset, 12);
        assert_eq!(d.components[2].semantic, VertexSemantic::Colour0);
        assert_eq!(d.components[2].offset, 24);
        assert_eq!(d.components[3].semantic, VertexSemantic::TexCoord0);
        assert_eq!(d.components[3].offset, 28);
        assert_eq!(d.validate_known_presets(), Some("PNCT"));
    }

    #[test]
    fn pnct_roundtrip_quad() {
        let decl = VertexDeclaration::pnct();
        let mut verts = Vec::new();
        for (p, uv) in [
            ([-1.0f32, -1.0, 0.0], [0.0f32, 1.0]),
            ([1.0, -1.0, 0.0], [1.0, 1.0]),
            ([1.0, 1.0, 0.0], [1.0, 0.0]),
            ([-1.0, 1.0, 0.0], [0.0, 0.0]),
        ] {
            verts.extend_from_slice(&pack_pnct(p, [0.0, 0.0, 1.0], [255, 200, 100, 255], uv));
        }
        let mesh = decode_mesh("q", &decl, &verts, 4, &[0, 1, 2, 0, 2, 3]).unwrap();
        assert_eq!(mesh.vertices.len(), 4);
        assert!((mesh.vertices[0].position[0] + 1.0).abs() < 1e-5);
        assert!((mesh.vertices[2].uv[0] - 1.0).abs() < 1e-5);
        assert!((mesh.vertices[1].color[0] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn f16_basic() {
        assert!((f16_to_f32(0x3C00) - 1.0).abs() < 1e-4); // 1.0
        assert!((f16_to_f32(0x0000)).abs() < 1e-6);
        assert!((f16_to_f32(0xBC00) + 1.0).abs() < 1e-4); // -1.0
    }

    #[test]
    fn oraf_vertex_pack_roundtrip() {
        let decl = VertexDeclaration::pnct();
        let mut verts = Vec::new();
        verts.extend_from_slice(&pack_pnct([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [255, 0, 0, 255], [0.0, 0.0]));
        verts.extend_from_slice(&pack_pnct([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0, 255, 0, 255], [1.0, 0.0]));
        verts.extend_from_slice(&pack_pnct([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0, 0, 255, 255], [0.0, 1.0]));
        let payload = build_oraf_vertex_pack(&decl, &verts, 3, &[0, 1, 2]);
        let (d2, mesh) = parse_oraf_vertex_pack(&payload).unwrap();
        assert_eq!(d2.flags, FLAGS_PNCT);
        assert_eq!(mesh.indices, vec![0, 1, 2]);
        assert!((mesh.vertices[2].position[1] - 1.0).abs() < 1e-5);
    }
}
