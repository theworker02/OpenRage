// Light goes in. The art director asks for it in a different black.
//! ShaderFX / ShaderGroup parameter walk — ORKB `fmt.shader-group.gta5`.
//!
//! Offsets from public CodeWalker `Drawable.cs` (ShaderFX 48-byte legacy block,
//! ShaderParameter 16-byte records) and corroborating rage-formats / blancodagoat
//! notes. SPS vector param hashes match CodeWalker `MetaName` (Jenkins OAAT on
//! camelCase names, **not** lowercased). Clean-room — no Rockstar visual parity.

use crate::error::Result;
use crate::material::Material;
use openrage_core::jenkins_lowercase;
use openrage_rsc::{ResourceReader, VirtualPtr, GRAPHICS_BASE, SYSTEM_BASE};

/// `jenkins_lowercase("diffusesampler")` — albedo map parameter.
pub const DIFFUSE_SAMPLER: u32 = 0xF1FE_2B71;
/// `jenkins_lowercase("bumpsampler")` — normal map parameter.
pub const BUMP_SAMPLER: u32 = 0x46B7_C64F;
/// `jenkins_lowercase("specsampler")` — specular map parameter.
pub const SPEC_SAMPLER: u32 = 0x6087_99C6;
/// `jenkins_lowercase("texturesampler")` — legacy albedo fallback (GTA IV pipeline).
pub const TEXTURE_SAMPLER: u32 = 0x2B51_70FD;

// MetaName-style camelCase hashes (CodeWalker ShaderParamNames / JenkHash UTF8).
pub const HARD_ALPHA_BLEND: u32 = 0xFF18_E45A;
pub const SPECULAR_INTENSITY_MULT: u32 = 0x9531_8A7D;
pub const SPECULAR_FALLOFF_MULT: u32 = 0x7A34_C9E0;
pub const SPECULAR_FRESNEL: u32 = 0x719E_302A;
pub const BUMPINESS: u32 = 0xF671_2B81;
pub const WETNESS_MULTIPLIER: u32 = 0xD082_7BC6;
pub const MAT_MATERIAL_COLOR_SCALE: u32 = 0xDDEF_4EC6;
pub const USE_TESSELLATION: u32 = 0xCDD0_E26F;
pub const EMISSIVE_MULTIPLIER: u32 = 0x157F_7539;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderLayout {
    Legacy,
    Gen9,
}

#[derive(Debug, Clone)]
pub enum ShaderParameterValue {
    Texture { name: String, name_hash: u32 },
    Vectors(Vec<[f32; 4]>),
    Pointer,
}

#[derive(Debug, Clone)]
pub struct ShaderParameter {
    pub name_hash: u32,
    pub data_type: u8,
    pub data_pointer: u64,
    pub value: ShaderParameterValue,
}

#[derive(Debug, Clone)]
pub struct ParsedShaderFx {
    pub layout: ShaderLayout,
    pub name_hash: u32,
    pub file_name_hash: u32,
    /// Gen9 preset hash when layout is Gen9 (`0x6D657461` = "meta" is common).
    pub gen9_preset: u32,
    pub render_bucket: u8,
    pub render_bucket_mask: u32,
    pub parameter_count: u8,
    pub texture_parameter_count: u8,
    pub parameters: Vec<ShaderParameter>,
}

impl ParsedShaderFx {
    pub fn texture_parameter(&self, param_hash: u32) -> Option<&str> {
        for p in &self.parameters {
            if p.name_hash != param_hash {
                continue;
            }
            if let ShaderParameterValue::Texture { name, .. } = &p.value {
                return Some(name.as_str());
            }
        }
        None
    }

    pub fn vector_x(&self, param_hash: u32) -> Option<f32> {
        for p in &self.parameters {
            if p.name_hash != param_hash {
                continue;
            }
            if let ShaderParameterValue::Vectors(vs) = &p.value {
                return vs.first().map(|v| v[0]);
            }
        }
        None
    }

    pub fn vector4(&self, param_hash: u32) -> Option<[f32; 4]> {
        for p in &self.parameters {
            if p.name_hash != param_hash {
                continue;
            }
            if let ShaderParameterValue::Vectors(vs) = &p.value {
                return vs.first().copied();
            }
        }
        None
    }

    pub fn diffuse_texture_name(&self) -> Option<&str> {
        self.texture_parameter(DIFFUSE_SAMPLER)
            .or_else(|| self.texture_parameter(TEXTURE_SAMPLER))
    }

    pub fn bump_texture_name(&self) -> Option<&str> {
        self.texture_parameter(BUMP_SAMPLER)
    }

    /// Map one ShaderFX to a normalized [`Material`] (approximation only).
    pub fn to_material(&self, index: usize) -> Material {
        let mut mat = Material::default();
        mat.name = format!("shader_{index}_{:#010x}", self.name_hash);
        mat.diffuse_texture = self.diffuse_texture_name().map(str::to_owned);
        mat.normal_texture = self.bump_texture_name().map(str::to_owned);
        mat.shader_params.push((
            "name_hash".into(),
            format!("{:#010x}", self.name_hash),
        ));
        mat.shader_params.push((
            "file_name_hash".into(),
            format!("{:#010x}", self.file_name_hash),
        ));
        mat.shader_params
            .push(("render_bucket".into(), self.render_bucket.to_string()));
        mat.shader_params
            .push(("layout".into(), format!("{:?}", self.layout)));
        if self.gen9_preset != 0 {
            mat.shader_params
                .push(("gen9_preset".into(), format!("{:#010x}", self.gen9_preset)));
        }
        if let Some(name) = self.texture_parameter(SPEC_SAMPLER) {
            mat.shader_params
                .push(("specsampler".into(), name.to_owned()));
        }

        // SPS vector semantics (CodeWalker Renderable.cs / FbxConverter defaults).
        if let Some(v) = self.vector4(MAT_MATERIAL_COLOR_SCALE) {
            // X = diffuse scale, W often alpha scale.
            mat.base_color = [
                mat.base_color[0] * v[0],
                mat.base_color[1] * v[0],
                mat.base_color[2] * v[0],
                mat.base_color[3] * if v[3] != 0.0 { v[3] } else { 1.0 },
            ];
            mat.shader_params
                .push(("matMaterialColorScale".into(), format!("{v:?}")));
        }
        if let Some(x) = self.vector_x(HARD_ALPHA_BLEND) {
            mat.transparent = x >= 0.5;
            if mat.transparent {
                mat.alpha_cutoff = Some(0.5);
            }
            mat.shader_params
                .push(("HardAlphaBlend".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(SPECULAR_INTENSITY_MULT) {
            // Higher intensity → more metal-like approximation.
            mat.metallic = x.clamp(0.0, 1.0);
            mat.shader_params
                .push(("specularIntensityMult".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(SPECULAR_FALLOFF_MULT) {
            // Larger falloff → tighter highlight → lower roughness approx.
            mat.roughness = (1.0 / (1.0 + x.max(0.0) * 0.05)).clamp(0.04, 1.0);
            mat.shader_params
                .push(("specularFalloffMult".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(SPECULAR_FRESNEL) {
            mat.shader_params
                .push(("specularFresnel".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(BUMPINESS) {
            mat.shader_params.push(("bumpiness".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(WETNESS_MULTIPLIER) {
            mat.shader_params
                .push(("wetnessMultiplier".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(USE_TESSELLATION) {
            mat.shader_params
                .push(("useTessellation".into(), x.to_string()));
        }
        if let Some(x) = self.vector_x(EMISSIVE_MULTIPLIER) {
            mat.emissive = [x, x, x];
            mat.shader_params
                .push(("emissiveMultiplier".into(), x.to_string()));
        }

        for p in &self.parameters {
            if let ShaderParameterValue::Vectors(vs) = &p.value {
                if let Some(v) = vs.first() {
                    if p.name_hash == jenkins_lowercase("diffuse")
                        || p.name_hash == jenkins_lowercase("matdiffuse")
                    {
                        mat.base_color = *v;
                    }
                }
            }
        }
        mat.orkb_ids.push("fmt.shader-group.gta5".into());
        mat
    }
}

/// Parse a contiguous ShaderFX pointer array and each ShaderFX block.
pub fn parse_shaders(
    reader: &mut ResourceReader,
    shaders_pointer: u64,
    shader_count: u16,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<ParsedShaderFx>> {
    parse_shaders_with_layout(reader, shaders_pointer, shader_count, ShaderLayout::Legacy, diagnostics)
}

pub fn parse_shaders_with_layout(
    reader: &mut ResourceReader,
    shaders_pointer: u64,
    shader_count: u16,
    preferred: ShaderLayout,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<ParsedShaderFx>> {
    if shaders_pointer == 0 || shader_count == 0 {
        return Ok(Vec::new());
    }
    let n = shader_count as usize;
    if n > 4096 {
        diagnostics.push(format!("shader_count too large ({n})"));
        return Ok(Vec::new());
    }
    let ptrs = reader.read_u64_list(VirtualPtr(shaders_pointer), n)?;
    let mut out = Vec::new();
    for (i, p) in ptrs.into_iter().enumerate() {
        if p == 0 {
            continue;
        }
        match parse_shader_fx(reader, VirtualPtr(p), preferred, diagnostics) {
            Ok(fx) => out.push(fx),
            Err(e) => diagnostics.push(format!("shader[{i}] @{p:#x}: {e}")),
        }
    }
    Ok(out)
}

fn parse_shader_fx(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    preferred: ShaderLayout,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedShaderFx> {
    reader.mark_visit(ptr.0)?;
    match preferred {
        ShaderLayout::Gen9 => parse_shader_fx_gen9(reader, ptr, diagnostics),
        ShaderLayout::Legacy => {
            // Heuristic: Gen9 stores name hash at +0x00 and preset at +0x04;
            // legacy stores ParametersPointer (system VA) at +0x00.
            let first = reader.read_u64_at(ptr)?;
            if looks_like_gen9_shader_header(first) {
                diagnostics.push("shaderfx: gen9 header heuristic matched".into());
                return parse_shader_fx_gen9(reader, ptr, diagnostics);
            }
            parse_shader_fx_legacy(reader, ptr, first, diagnostics)
        }
    }
}

fn looks_like_gen9_shader_header(first_u64: u64) -> bool {
    // Legacy ParametersPointer is a system/graphics VA. Gen9 packs two u32 hashes
    // at +0x00/+0x04, so both halves are non-zero and the u64 is not a VA.
    let lo = first_u64 as u32;
    let hi = (first_u64 >> 32) as u32;
    if lo == 0 || hi == 0 {
        return false;
    }
    let in_system = first_u64 >= SYSTEM_BASE && first_u64 < SYSTEM_BASE + 0x1000_0000;
    let in_graphics = first_u64 >= GRAPHICS_BASE && first_u64 < GRAPHICS_BASE + 0x1000_0000;
    !in_system && !in_graphics
}

fn parse_shader_fx_legacy(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    parameters_pointer: u64,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedShaderFx> {
    let name_hash = reader.read_u32_at(VirtualPtr(ptr.0 + 0x08))?;
    let parameter_count = reader.read_bytes_at(VirtualPtr(ptr.0 + 0x10), 1)?[0];
    let render_bucket = reader.read_bytes_at(VirtualPtr(ptr.0 + 0x11), 1)?[0];
    let file_name_hash = reader.read_u32_at(VirtualPtr(ptr.0 + 0x18))?;
    let render_bucket_mask = reader.read_u32_at(VirtualPtr(ptr.0 + 0x20))?;
    let texture_parameter_count = reader.read_bytes_at(VirtualPtr(ptr.0 + 0x27), 1)?[0];

    let parameters =
        parse_shader_parameters(reader, parameters_pointer, parameter_count, diagnostics)?;
    diagnostics.push(format!(
        "shaderfx legacy name={name_hash:#010x} file={file_name_hash:#010x} params={}",
        parameters.len()
    ));

    Ok(ParsedShaderFx {
        layout: ShaderLayout::Legacy,
        name_hash,
        file_name_hash,
        gen9_preset: 0,
        render_bucket,
        render_bucket_mask,
        parameter_count,
        texture_parameter_count,
        parameters,
    })
}

/// Gen9 ShaderFX (64 bytes) — CodeWalker `Drawable.cs` Gen9 branch.
/// Full ParamInfos/CBuffer decode is deferred; header fields are recorded.
fn parse_shader_fx_gen9(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedShaderFx> {
    let name_hash = reader.read_u32_at(ptr)?;
    let gen9_preset = reader.read_u32_at(VirtualPtr(ptr.0 + 0x04))?;
    let _parameters_pointer = reader.read_u64_at(VirtualPtr(ptr.0 + 0x08))?;
    let _tex_refs = reader.read_u64_at(VirtualPtr(ptr.0 + 0x10))?;
    let _unknown_params = reader.read_u64_at(VirtualPtr(ptr.0 + 0x18))?;
    let _param_infos = reader.read_u64_at(VirtualPtr(ptr.0 + 0x20))?;
    let render_bucket = reader.read_bytes_at(VirtualPtr(ptr.0 + 0x39), 1)?[0];
    let render_bucket_mask = reader.read_u32_at(VirtualPtr(ptr.0 + 0x3C))?;

    diagnostics.push(format!(
        "shaderfx gen9 name={name_hash:#010x} preset={gen9_preset:#010x} bucket={render_bucket} (param infos deferred)"
    ));

    Ok(ParsedShaderFx {
        layout: ShaderLayout::Gen9,
        name_hash,
        file_name_hash: 0,
        gen9_preset,
        render_bucket,
        render_bucket_mask,
        parameter_count: 0,
        texture_parameter_count: 0,
        parameters: Vec::new(),
    })
}

/// ShaderParametersBlock: `count` × 16-byte records, then inline vector payloads,
/// then `count` × u32 name hashes (CodeWalker / public layout).
fn parse_shader_parameters(
    reader: &mut ResourceReader,
    va: u64,
    count: u8,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<ShaderParameter>> {
    let count = count as usize;
    if va == 0 || count == 0 {
        return Ok(Vec::new());
    }
    let header = reader.read_bytes_at(VirtualPtr(va), count * 16)?;
    let mut params = Vec::with_capacity(count);
    let mut value_bytes_len = 0usize;

    for index in 0..count {
        let offset = index * 16;
        let data_type = header[offset];
        let data_pointer = u64::from_le_bytes(header[offset + 8..offset + 16].try_into().unwrap());
        value_bytes_len = value_bytes_len.saturating_add(data_type as usize * 16);
        let value = parse_parameter_value(reader, data_type, data_pointer, diagnostics)?;
        params.push(ShaderParameter {
            name_hash: 0,
            data_type,
            data_pointer,
            value,
        });
    }

    let hashes_ptr = VirtualPtr(va + (count * 16 + value_bytes_len) as u64);
    match reader.read_u32_list(hashes_ptr, count) {
        Ok(hashes) => {
            for (param, hash) in params.iter_mut().zip(hashes) {
                param.name_hash = hash;
            }
        }
        Err(e) => diagnostics.push(format!("shader param hashes: {e}")),
    }
    Ok(params)
}

fn parse_parameter_value(
    reader: &mut ResourceReader,
    data_type: u8,
    data_pointer: u64,
    diagnostics: &mut Vec<String>,
) -> Result<ShaderParameterValue> {
    if data_pointer == 0 {
        return Ok(ShaderParameterValue::Pointer);
    }
    if data_type == 0 {
        match reader.read_u64_at(VirtualPtr(data_pointer + 0x28)) {
            Ok(name_ptr) if name_ptr != 0 => {
                let name = reader.string_at(VirtualPtr(name_ptr), 256)?;
                let name_hash = jenkins_lowercase(&name);
                return Ok(ShaderParameterValue::Texture { name, name_hash });
            }
            Ok(_) => return Ok(ShaderParameterValue::Pointer),
            Err(e) => {
                diagnostics.push(format!("texture param name: {e}"));
                return Ok(ShaderParameterValue::Pointer);
            }
        }
    }
    let len = data_type as usize * 16;
    match reader.read_bytes_at(VirtualPtr(data_pointer), len) {
        Ok(raw) => {
            let mut vectors = Vec::with_capacity(data_type as usize);
            for chunk in raw.chunks_exact(16) {
                let mut v = [0f32; 4];
                for (i, c) in chunk.chunks_exact(4).enumerate() {
                    v[i] = f32::from_bits(u32::from_le_bytes(c.try_into().unwrap()));
                }
                vectors.push(v);
            }
            Ok(ShaderParameterValue::Vectors(vectors))
        }
        Err(e) => {
            diagnostics.push(format!("vector param: {e}"));
            Ok(ShaderParameterValue::Pointer)
        }
    }
}

/// Build one normalized material per ShaderFX (empty list → single default).
pub fn materials_from_shaders(shaders: &[ParsedShaderFx]) -> Vec<Material> {
    if shaders.is_empty() {
        return vec![Material::default()];
    }
    shaders
        .iter()
        .enumerate()
        .map(|(i, s)| s.to_material(i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_core::jenkins;

    #[test]
    fn sampler_hashes_match_public_constants() {
        assert_eq!(jenkins_lowercase("diffusesampler"), DIFFUSE_SAMPLER);
        assert_eq!(jenkins_lowercase("bumpsampler"), BUMP_SAMPLER);
        assert_eq!(jenkins_lowercase("specsampler"), SPEC_SAMPLER);
        assert_eq!(jenkins_lowercase("texturesampler"), TEXTURE_SAMPLER);
    }

    #[test]
    fn sps_vector_hashes_match_metaname_style() {
        assert_eq!(jenkins(b"HardAlphaBlend"), HARD_ALPHA_BLEND);
        assert_eq!(jenkins(b"specularIntensityMult"), SPECULAR_INTENSITY_MULT);
        assert_eq!(jenkins(b"specularFalloffMult"), SPECULAR_FALLOFF_MULT);
        assert_eq!(jenkins(b"specularFresnel"), SPECULAR_FRESNEL);
        assert_eq!(jenkins(b"bumpiness"), BUMPINESS);
        assert_eq!(jenkins(b"wetnessMultiplier"), WETNESS_MULTIPLIER);
        assert_eq!(jenkins(b"matMaterialColorScale"), MAT_MATERIAL_COLOR_SCALE);
        assert_eq!(jenkins(b"useTessellation"), USE_TESSELLATION);
        assert_eq!(jenkins(b"emissiveMultiplier"), EMISSIVE_MULTIPLIER);
        // Public MetaNames.cs literals
        assert_eq!(BUMPINESS, 4134611841);
        assert_eq!(SPECULAR_FRESNEL, 1906192426);
    }

    #[test]
    fn gen9_header_heuristic_distinguishes_va_from_hashes() {
        assert!(!super::looks_like_gen9_shader_header(SYSTEM_BASE + 0x680));
        assert!(!super::looks_like_gen9_shader_header(GRAPHICS_BASE + 0x100));
        // Two packed non-zero joaat hashes — Gen9-shaped.
        let packed = (0x6D65_7461u64) << 32 | 0x1234_5678u64;
        assert!(super::looks_like_gen9_shader_header(packed));
    }

    #[test]
    fn sps_vectors_drive_material_approx() {
        let fx = ParsedShaderFx {
            layout: ShaderLayout::Legacy,
            name_hash: jenkins_lowercase("normal"),
            file_name_hash: jenkins_lowercase("normal.sps"),
            gen9_preset: 0,
            render_bucket: 0,
            render_bucket_mask: 0xFF00,
            parameter_count: 3,
            texture_parameter_count: 1,
            parameters: vec![
                ShaderParameter {
                    name_hash: DIFFUSE_SAMPLER,
                    data_type: 0,
                    data_pointer: 0,
                    value: ShaderParameterValue::Texture {
                        name: "albedo".into(),
                        name_hash: jenkins_lowercase("albedo"),
                    },
                },
                ShaderParameter {
                    name_hash: HARD_ALPHA_BLEND,
                    data_type: 1,
                    data_pointer: 0,
                    value: ShaderParameterValue::Vectors(vec![[1.0, 0.0, 0.0, 0.0]]),
                },
                ShaderParameter {
                    name_hash: SPECULAR_INTENSITY_MULT,
                    data_type: 1,
                    data_pointer: 0,
                    value: ShaderParameterValue::Vectors(vec![[0.75, 0.0, 0.0, 0.0]]),
                },
                ShaderParameter {
                    name_hash: SPECULAR_FALLOFF_MULT,
                    data_type: 1,
                    data_pointer: 0,
                    value: ShaderParameterValue::Vectors(vec![[20.0, 0.0, 0.0, 0.0]]),
                },
            ],
        };
        let mat = fx.to_material(0);
        assert_eq!(mat.diffuse_texture.as_deref(), Some("albedo"));
        assert!(mat.transparent);
        assert!((mat.metallic - 0.75).abs() < 1e-5);
        assert!(mat.roughness < 0.8);
    }
}
