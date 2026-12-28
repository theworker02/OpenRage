// A dictionary of textures with seventeen ways to say damp.
//! YTD texture dictionary — ORKB `fmt.ytd.legacy.gta5`.
//!
//! Legacy `pgDictionary<grcTexture>` offsets from public blancodagoat §18 and
//! CodeWalker `Texture.cs` (NamePointer @0x28, Width/Height @0x50/0x52,
//! Format @0x58, Levels @0x5D, DataPointer @0x70).

use crate::error::{AssetError, Result};
use crate::texture::{
    level_byte_size, split_mip_chain, swap_red_blue_in_place, ChannelOrder, PixelFormat,
    TextureImage,
};
use crate::texture_gen9::{self, Gen9TextureHeader, HEADER_LEN};
use openrage_core::jenkins_lowercase;
use openrage_rsc::{ResourceFile, ResourceReader, VirtualPtr, GRAPHICS_BASE, SYSTEM_BASE};
use serde::{Deserialize, Serialize};

/// D3DFMT_A8R8G8B8 = 0xAARRGGBB as a little-endian u32, so bytes in memory are B,G,R,A.
const D3DFMT_A8R8G8B8: u32 = 21;
/// D3DFMT_A8B8G8R8 = 0xAABBGGRR as a little-endian u32, so bytes in memory are R,G,B,A.
const D3DFMT_A8B8G8R8: u32 = 32;

#[derive(Debug, Clone)]
pub struct TextureDictionaryAsset {
    pub name: String,
    pub resource_version: u32,
    pub textures: Vec<TextureImage>,
    pub name_hashes: Vec<u32>,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OrafTexturePack {
    textures: Vec<TextureImage>,
}

impl TextureDictionaryAsset {
    pub fn from_bytes(name: &str, data: &[u8]) -> Result<Self> {
        let mut diagnostics = Vec::new();
        if !ResourceFile::is_rsc7(data) {
            return Err(AssetError::Message("YTD expected RSC7".into()));
        }
        let file = ResourceFile::parse(data)?;
        diagnostics.push(format!(
            "rsc7 version={} sys={} gfx={}",
            file.header.version.0, file.header.system_size, file.header.graphics_size
        ));

        if file.system.len() >= 16 && &file.system[0..4] == b"ORAF" {
            let kind = u32::from_le_bytes(file.system[4..8].try_into().unwrap());
            let len = u32::from_le_bytes(file.system[8..12].try_into().unwrap()) as usize;
            if kind != 2 {
                return Err(AssetError::Message(format!(
                    "ORAF kind {kind} is not texture pack (2)"
                )));
            }
            if 16 + len > file.system.len() {
                return Err(AssetError::Message("ORAF truncated".into()));
            }
            let text = std::str::from_utf8(&file.system[16..16 + len])
                .map_err(|e| AssetError::Message(e.to_string()))?;
            let pack: OrafTexturePack = serde_json::from_str(text)?;
            for t in &pack.textures {
                t.validate()?;
            }
            return Ok(Self {
                name: name.into(),
                resource_version: file.header.version.0,
                textures: pack.textures,
                name_hashes: Vec::new(),
                orkb_ids: vec![
                    "fmt.ytd.legacy.gta5".into(),
                    "fmt.rsc7.header".into(),
                    "norm.texture".into(),
                ],
                diagnostics,
            });
        }

        let mut reader = ResourceReader::from_file(&file);
        let textures =
            parse_texture_dictionary_at(&mut reader, VirtualPtr::system(0), &mut diagnostics)?;
        if textures.is_empty() {
            return Err(AssetError::Message(format!(
                "legacy YTD produced no textures; {diagnostics:?}"
            )));
        }
        let name_hashes: Vec<u32> = textures
            .iter()
            .map(|t| jenkins_lowercase(&t.name))
            .collect();
        Ok(Self {
            name: name.into(),
            resource_version: file.header.version.0,
            textures,
            name_hashes,
            orkb_ids: vec![
                "fmt.ytd.legacy.gta5".into(),
                "fmt.rsc7.header".into(),
                "fmt.rsc.pointer-list64".into(),
                "norm.texture".into(),
            ],
            diagnostics,
        })
    }

    pub fn build_rsc_fixture(textures: Vec<TextureImage>) -> Result<Vec<u8>> {
        for t in &textures {
            t.validate()?;
        }
        let pack = OrafTexturePack { textures };
        let json = serde_json::to_string(&pack)?;
        let json_bytes = json.as_bytes();
        let mut system = Vec::new();
        system.extend_from_slice(b"ORAF");
        system.extend_from_slice(&2u32.to_le_bytes());
        system.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        system.extend_from_slice(&[0u8; 4]);
        system.extend_from_slice(json_bytes);
        let n = system.len().div_ceil(0x2000) * 0x2000;
        system.resize(n.max(0x2000), 0);
        let graphics = vec![0u8; 0x2000];
        Ok(ResourceFile::build(13, &system, &graphics)?)
    }

    /// Synthetic legacy `pgDictionary<grcTexture>` with a multi-mip RGBA chain.
    pub fn build_synthetic_legacy_fixture() -> Result<Vec<u8>> {
        let tex = TextureImage::checker_with_mips("prop_albedo", 32, 4);
        tex.validate()?;
        let hash = jenkins_lowercase(&tex.name);

        let mut system = vec![0u8; 0x400];
        // D3DFMT_A8R8G8B8 stores bytes as B,G,R,A, so write swapped pixels.
        let mut graphics = tex.concatenated_mips();
        swap_red_blue_in_place(&mut graphics);
        while graphics.len() % 0x200 != 0 {
            graphics.push(0);
        }

        write_u64(&mut system, 0x20, SYSTEM_BASE + 0x80);
        write_u16(&mut system, 0x28, 1);
        write_u16(&mut system, 0x2A, 1);
        write_u64(&mut system, 0x30, SYSTEM_BASE + 0x90);
        write_u16(&mut system, 0x38, 1);
        write_u16(&mut system, 0x3A, 1);

        write_u32(&mut system, 0x80, hash);
        write_u64(&mut system, 0x90, SYSTEM_BASE + 0x100);

        write_u32(&mut system, 0x100, 0);
        write_u32(&mut system, 0x104, 1);
        write_u64(&mut system, 0x100 + 0x28, SYSTEM_BASE + 0x200);
        write_u16(&mut system, 0x100 + 0x50, tex.width as u16);
        write_u16(&mut system, 0x100 + 0x52, tex.height as u16);
        write_u16(&mut system, 0x100 + 0x54, 1);
        write_u16(&mut system, 0x100 + 0x56, (tex.width * 4) as u16);
        write_u32(&mut system, 0x100 + 0x58, D3DFMT_A8R8G8B8);
        write_u8(&mut system, 0x100 + 0x5C, 0);
        write_u8(&mut system, 0x100 + 0x5D, tex.mip_count as u8);
        write_u64(&mut system, 0x100 + 0x70, GRAPHICS_BASE);

        {
            let name = b"prop_albedo\0";
            system[0x200..0x200 + name.len()].copy_from_slice(name);
        }

        Ok(ResourceFile::build(13, &system, &graphics)?)
    }

    /// Synthetic Gen9 texture dictionary (sga BufferFormat @0x1F, DataPointer @0x38).
    pub fn build_synthetic_gen9_fixture() -> Result<Vec<u8>> {
        let tex = TextureImage::checker_with_mips("gen9_albedo", 16, 3);
        tex.validate()?;
        let hash = jenkins_lowercase(&tex.name);

        let mut system = vec![0u8; 0x400];
        // The format written below is B8G8R8A8, so store bytes as B,G,R,A.
        let mut graphics = tex.concatenated_mips();
        swap_red_blue_in_place(&mut graphics);
        while graphics.len() % 0x200 != 0 {
            graphics.push(0);
        }

        write_u64(&mut system, 0x20, SYSTEM_BASE + 0x80);
        write_u16(&mut system, 0x28, 1);
        write_u16(&mut system, 0x2A, 1);
        write_u64(&mut system, 0x30, SYSTEM_BASE + 0x90);
        write_u16(&mut system, 0x38, 1);
        write_u16(&mut system, 0x3A, 1);
        write_u32(&mut system, 0x80, hash);
        write_u64(&mut system, 0x90, SYSTEM_BASE + 0x100);

        // Gen9 TextureBase layout (CodeWalker Texture.cs IsGen9 branch)
        write_u32(&mut system, 0x100, 0); // VFT
        write_u32(&mut system, 0x104, 1);
        write_u32(&mut system, 0x108, 1); // G9_BlockCount placeholder
        write_u32(&mut system, 0x10C, 4); // G9_BlockStride (RGBA)
        write_u32(&mut system, 0x110, 0x00260208); // common G9_Flags
        write_u16(&mut system, 0x118, tex.width as u16);
        write_u16(&mut system, 0x11A, tex.height as u16);
        write_u16(&mut system, 0x11C, 1); // Depth
        write_u8(&mut system, 0x11E, texture_gen9::DIMENSION_TEXTURE_2D);
        write_u8(&mut system, 0x11F, texture_gen9::FORMAT_B8G8R8A8_UNORM);
        write_u8(&mut system, 0x120, 0); // TileMode Auto
        write_u8(&mut system, 0x121, 0);
        write_u8(&mut system, 0x122, tex.mip_count as u8);
        write_u16(&mut system, 0x126, 1); // UsageCount
        write_u64(&mut system, 0x128, SYSTEM_BASE + 0x200); // NamePointer
        write_u64(&mut system, 0x138, GRAPHICS_BASE); // DataPointer
        {
            let name = b"gen9_albedo\0";
            system[0x200..0x200 + name.len()].copy_from_slice(name);
        }

        Ok(ResourceFile::build(13, &system, &graphics)?)
    }
}

/// Walk a `pgDictionary<grcTexture>` (standalone YTD root or ShaderGroup embedded TXD).
pub fn parse_texture_dictionary_at(
    reader: &mut ResourceReader,
    root: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<TextureImage>> {
    let hashes_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x20))?;
    let hash_count = reader.read_u16_at(VirtualPtr(root.0 + 0x28))? as usize;
    let textures_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x30))?;
    let texture_count = reader.read_u16_at(VirtualPtr(root.0 + 0x38))? as usize;

    diagnostics.push(format!(
        "txd hashes={hash_count}@{hashes_pointer:#x} textures={texture_count}@{textures_pointer:#x}"
    ));

    if texture_count == 0 || texture_count > 4096 || textures_pointer == 0 {
        return Ok(Vec::new());
    }

    let hashes = if hashes_pointer != 0 && hash_count > 0 {
        reader
            .read_u32_list(VirtualPtr(hashes_pointer), hash_count.min(texture_count))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let ptrs = reader.read_u64_list(VirtualPtr(textures_pointer), texture_count)?;
    let mut textures = Vec::new();
    for (i, tp) in ptrs.into_iter().enumerate() {
        if tp == 0 {
            continue;
        }
        match parse_grc_texture(reader, VirtualPtr(tp), hashes.get(i).copied(), diagnostics) {
            Ok(Some(t)) => textures.push(t),
            Ok(None) => {}
            Err(e) => diagnostics.push(format!("grcTexture[{i}] @{tp:#x}: {e}")),
        }
    }
    Ok(textures)
}

fn parse_grc_texture(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    hash_hint: Option<u32>,
    diagnostics: &mut Vec<String>,
) -> Result<Option<TextureImage>> {
    if reader.mark_visit(ptr.0).is_err() {
        diagnostics.push(format!("grcTexture @{:#x} already visited", ptr.0));
        return Ok(None);
    }

    // Prefer legacy offsets; fall back to Gen9 when format at 0x58 is unknown
    // but Gen9 width/format fields look sane (CodeWalker Texture.cs).
    let legacy = try_parse_legacy_texture(reader, ptr, hash_hint, diagnostics)?;
    if legacy.is_some() {
        return Ok(legacy);
    }
    try_parse_gen9_texture(reader, ptr, hash_hint, diagnostics)
}

fn try_parse_legacy_texture(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    hash_hint: Option<u32>,
    diagnostics: &mut Vec<String>,
) -> Result<Option<TextureImage>> {
    let name_ptr = reader.read_u64_at(VirtualPtr(ptr.0 + 0x28))?;
    let width = reader.read_u16_at(VirtualPtr(ptr.0 + 0x50))? as u32;
    let height = reader.read_u16_at(VirtualPtr(ptr.0 + 0x52))? as u32;
    let format_raw = reader.read_u32_at(VirtualPtr(ptr.0 + 0x58))?;
    let levels = reader.read_bytes_at(VirtualPtr(ptr.0 + 0x5D), 1)?[0].max(1) as u32;
    let data_ptr = reader.read_u64_at(VirtualPtr(ptr.0 + 0x70))?;

    let Some(format) = map_texture_format(format_raw) else {
        return Ok(None);
    };
    if width == 0 || height == 0 || data_ptr == 0 {
        return Ok(None);
    }

    let name = resolve_tex_name(reader, name_ptr, hash_hint, ptr.0)?;
    let order = if format_raw == D3DFMT_A8R8G8B8 {
        ChannelOrder::Bgra
    } else {
        ChannelOrder::Rgba
    };
    let mut image = finish_texture(
        reader,
        name,
        width,
        height,
        format,
        levels,
        data_ptr,
        "legacy",
        diagnostics,
    )?;
    normalise_channel_order(&mut image, order);
    Ok(Some(image))
}

/// Convert stored BGRA pixels to the RGBA layout that `TextureImage` uses. Applies to the top
/// level and every mip, because `data` and `mips[0]` are independent copies.
fn normalise_channel_order(image: &mut TextureImage, order: ChannelOrder) {
    if order == ChannelOrder::Bgra {
        swap_red_blue_in_place(&mut image.data);
        for mip in image.mips.iter_mut() {
            swap_red_blue_in_place(mip);
        }
    }
}

fn try_parse_gen9_texture(
    reader: &mut ResourceReader,
    ptr: VirtualPtr,
    hash_hint: Option<u32>,
    diagnostics: &mut Vec<String>,
) -> Result<Option<TextureImage>> {
    let raw = reader.read_bytes_at(VirtualPtr(ptr.0), HEADER_LEN)?;
    let header = Gen9TextureHeader::parse(&raw)?;
    let width = header.width as u32;
    let height = header.height as u32;

    for (field, bytes) in header.nonzero_unmapped() {
        diagnostics.push(format!(
            "grcTexture gen9 {field} = {bytes:02x?} preserved, not interpreted"
        ));
    }
    if !header.is_2d() {
        diagnostics.push(format!(
            "grcTexture gen9 dimension={} not 2D; skipped",
            header.dimension
        ));
        return Ok(None);
    }
    let (format, order) = match header.pixel_format() {
        Ok(v) => v,
        Err(e) => {
            diagnostics.push(format!("grcTexture gen9 {width}x{height}: {e}"));
            return Ok(None);
        }
    };
    if width == 0 || height == 0 || header.data_ptr == 0 {
        diagnostics.push("grcTexture gen9 missing dimensions/data".into());
        return Ok(None);
    }

    let levels = header.levels.max(1) as u32;
    let name = resolve_tex_name(reader, header.name_ptr, hash_hint, ptr.0)?;
    let mut image = finish_texture(
        reader,
        name,
        width,
        height,
        format,
        levels,
        header.data_ptr,
        "gen9",
        diagnostics,
    )?;
    normalise_channel_order(&mut image, order);
    image.orkb_ids.push("fmt.texture.gen9".into());
    Ok(Some(image))
}

fn resolve_tex_name(
    reader: &mut ResourceReader,
    name_ptr: u64,
    hash_hint: Option<u32>,
    ptr: u64,
) -> Result<String> {
    if name_ptr != 0 {
        Ok(reader.string_at(VirtualPtr(name_ptr), 256)?)
    } else if let Some(h) = hash_hint {
        Ok(format!("hash_{h:#010x}"))
    } else {
        Ok(format!("tex_{ptr:#x}"))
    }
}

fn finish_texture(
    reader: &mut ResourceReader,
    name: String,
    width: u32,
    height: u32,
    format: PixelFormat,
    levels: u32,
    data_ptr: u64,
    kind: &str,
    diagnostics: &mut Vec<String>,
) -> Result<TextureImage> {
    let mut total = 0usize;
    let mut w = width;
    let mut h = height;
    for _ in 0..levels {
        total = total.saturating_add(level_byte_size(w.max(1), h.max(1), format)?);
        if w <= 1 && h <= 1 {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    let raw = reader.read_bytes_at(VirtualPtr(data_ptr), total)?;
    let mips = split_mip_chain(width, height, format, levels, &raw)?;
    let data = mips.first().cloned().unwrap_or_default();
    let image = TextureImage {
        name,
        width,
        height,
        format,
        mip_count: mips.len() as u32,
        srgb: matches!(
            format,
            PixelFormat::Rgba8 | PixelFormat::Bc1 | PixelFormat::Bc3
        ),
        data,
        mips,
        orkb_ids: vec!["norm.texture".into(), "fmt.ytd.legacy.gta5".into()],
    };
    image.validate()?;
    diagnostics.push(format!(
        "grcTexture {kind} {} {}x{} {:?} levels={}",
        image.name, image.width, image.height, image.format, image.mip_count
    ));
    Ok(image)
}

fn map_texture_format(raw: u32) -> Option<PixelFormat> {
    // FourCC path (little-endian ASCII in u32).
    let fourcc = {
        let b = raw.to_le_bytes();
        [b[0], b[1], b[2], b[3]]
    };
    match &fourcc {
        b"DXT1" => return Some(PixelFormat::Bc1),
        b"DXT3" => return Some(PixelFormat::Bc2),
        b"DXT5" => return Some(PixelFormat::Bc3),
        b"ATI1" | b"BC4U" => return Some(PixelFormat::Bc4),
        b"ATI2" | b"BC5U" => return Some(PixelFormat::Bc5),
        b"BC7\0" | b"BC7 " => return Some(PixelFormat::Bc7),
        _ => {}
    }
    match raw {
        D3DFMT_A8R8G8B8 | D3DFMT_A8B8G8R8 => Some(PixelFormat::Rgba8),
        0x31545844 => Some(PixelFormat::Bc1), // 'DXT1' BE alternate
        _ => None,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ytd_oraf_fixture_roundtrip() {
        let tex = TextureImage::checker("t", 16);
        let bytes = TextureDictionaryAsset::build_rsc_fixture(vec![tex]).unwrap();
        let dict = TextureDictionaryAsset::from_bytes("demo.ytd", &bytes).unwrap();
        assert_eq!(dict.textures.len(), 1);
        assert_eq!(dict.textures[0].width, 16);
    }

    #[test]
    fn ytd_legacy_grc_texture_walk() {
        let bytes = TextureDictionaryAsset::build_synthetic_legacy_fixture().unwrap();
        let dict = TextureDictionaryAsset::from_bytes("legacy.ytd", &bytes).unwrap();
        assert_eq!(dict.textures.len(), 1);
        assert_eq!(dict.textures[0].name, "prop_albedo");
        assert_eq!(dict.textures[0].width, 32);
        assert_eq!(dict.textures[0].format, PixelFormat::Rgba8);
        assert_eq!(dict.textures[0].mip_count, 4);
        assert_eq!(dict.textures[0].mips.len(), 4);
        assert_eq!(dict.textures[0].mips[3].len(), 4 * 4 * 4);
        // Stored as B,G,R,A; must decode to the RGBA the fixture was built from.
        assert_eq!(&dict.textures[0].data[0..4], &[220, 60, 60, 255]);
        dict.textures[0].validate().unwrap();
        assert!(dict.orkb_ids.iter().any(|id| id == "fmt.ytd.legacy.gta5"));
    }

    #[test]
    fn ytd_gen9_texture_walk() {
        let bytes = TextureDictionaryAsset::build_synthetic_gen9_fixture().unwrap();
        let dict = TextureDictionaryAsset::from_bytes("gen9.ytd", &bytes).unwrap();
        assert_eq!(dict.textures.len(), 1);
        assert_eq!(dict.textures[0].name, "gen9_albedo");
        assert_eq!(dict.textures[0].mip_count, 3);
        // Declared B8G8R8A8; stored bytes are B,G,R,A and must decode to RGBA.
        assert_eq!(&dict.textures[0].data[0..4], &[220, 60, 60, 255]);
        assert!(dict.textures[0]
            .orkb_ids
            .iter()
            .any(|id| id == "fmt.texture.gen9"));
    }
}
