// New generation, same suspicious stain on the carpet.
//! Gen9 `grcTexture` header — ORKB `fmt.texture.gen9`.
//!
//! Offsets and read order come from CodeWalker `Texture.cs` at the pinned commit `9b21a84f`,
//! the `IsGen9` branch of `Read` (lines 305–331). Format codes come from the `TextureFormatG9`
//! enum (line 1144 of the same file). CodeWalker names several bytes `Unknown_*`; they are kept
//! in [`Gen9TextureHeader::raw`] and listed in [`UNMAPPED_FIELDS`], and nothing reads them.
//!
//! Scope: the header only. Pixel data, tiling and swizzle are not handled here.

use crate::error::{AssetError, Result};
use crate::texture::{ChannelOrder, PixelFormat};

/// Size of the Gen9 `grcTexture` header in bytes (CodeWalker field order ends at `0x48 + 8`).
pub const HEADER_LEN: usize = 0x50;

/// `TextureFormatG9` codes this parser maps (CodeWalker `Texture.cs` L1144–1243, same at 9b21a84f).
pub const FORMAT_R8G8B8A8_UNORM: u8 = 0x1C;
pub const FORMAT_B8G8R8A8_UNORM: u8 = 0x57;
pub const FORMAT_BC1_UNORM: u8 = 0x47;
pub const FORMAT_BC2_UNORM: u8 = 0x4A;
pub const FORMAT_BC3_UNORM: u8 = 0x4D;
pub const FORMAT_BC3_UNORM_SRGB: u8 = 0x4E;
pub const FORMAT_BC4_UNORM: u8 = 0x50;
pub const FORMAT_BC5_UNORM: u8 = 0x53;
pub const FORMAT_BC7_UNORM: u8 = 0x62;
pub const FORMAT_BC7_UNORM_SRGB: u8 = 0x63;

/// `TextureDimensionG9::Texture2D` (CodeWalker `Texture.cs` L1310).
pub const DIMENSION_TEXTURE_2D: u8 = 1;

/// Byte ranges whose meaning is not established. Names are CodeWalker's (`Texture.cs` L308–331),
/// which are placeholders, not semantics. Preserved in `raw` and reported when non-zero; never
/// interpreted. `VFT` is excluded because it is a vtable pointer, not a texture field.
/// `G9_AntiAliasType` (0x21) is named by CodeWalker but its meaning is not established here.
pub const UNMAPPED_FIELDS: &[(&str, usize, usize)] = &[
    ("Unknown_4h", 0x04, 4),
    ("Unknown_14h", 0x14, 4),
    ("G9_AntiAliasType", 0x21, 1),
    ("G9_Unknown_23h", 0x23, 1),
    ("Unknown_24h", 0x24, 1),
    ("G9_Unknown_25h", 0x25, 1),
    ("Unknown_44h", 0x44, 4), // CodeWalker comment: "2 (or 0 for shader param)"
    ("G9_Unknown_48h", 0x48, 8),
];

/// A parsed Gen9 texture header. `raw` is the exact input; the typed fields are decoded from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gen9TextureHeader {
    pub raw: [u8; HEADER_LEN],
    pub block_count: u32,
    pub block_stride: u32,
    pub flags: u32,
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub dimension: u8,
    pub format_code: u8,
    pub tile_mode: u8,
    pub levels: u8,
    pub usage_count: u16,
    pub name_ptr: u64,
    pub srv_ptr: u64,
    pub data_ptr: u64,
    pub usage_data: u32,
}

impl Gen9TextureHeader {
    /// Parse the header from the first [`HEADER_LEN`] bytes of `bytes`.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < HEADER_LEN {
            return Err(AssetError::InvalidTexture(format!(
                "gen9 header needs {HEADER_LEN} bytes, have {}",
                bytes.len()
            )));
        }
        let mut raw = [0u8; HEADER_LEN];
        raw.copy_from_slice(&bytes[..HEADER_LEN]);
        Ok(Self {
            block_count: u32_at(&raw, 0x08),
            block_stride: u32_at(&raw, 0x0C),
            flags: u32_at(&raw, 0x10),
            width: u16_at(&raw, 0x18),
            height: u16_at(&raw, 0x1A),
            depth: u16_at(&raw, 0x1C),
            dimension: raw[0x1E],
            format_code: raw[0x1F],
            tile_mode: raw[0x20],
            levels: raw[0x22],
            usage_count: u16_at(&raw, 0x26),
            name_ptr: u64_at(&raw, 0x28),
            srv_ptr: u64_at(&raw, 0x30),
            data_ptr: u64_at(&raw, 0x38),
            usage_data: u32_at(&raw, 0x40),
            raw,
        })
    }

    pub fn is_2d(&self) -> bool {
        self.dimension == DIMENSION_TEXTURE_2D
    }

    /// Pixel format and the byte order it is stored in. Errors are explicit; nothing falls back
    /// silently to a guessed format.
    pub fn pixel_format(&self) -> Result<(PixelFormat, ChannelOrder)> {
        format_code_to_pixel(self.format_code)
    }

    /// Preserved bytes of unmapped fields that are not all zero, for diagnostics.
    pub fn nonzero_unmapped(&self) -> Vec<(&'static str, Vec<u8>)> {
        UNMAPPED_FIELDS
            .iter()
            .filter_map(|&(name, off, len)| {
                let bytes = self.raw[off..off + len].to_vec();
                bytes.iter().any(|&b| b != 0).then_some((name, bytes))
            })
            .collect()
    }
}

/// Map a `TextureFormatG9` code to a pixel format and channel order.
pub fn format_code_to_pixel(code: u8) -> Result<(PixelFormat, ChannelOrder)> {
    match code {
        FORMAT_R8G8B8A8_UNORM => Ok((PixelFormat::Rgba8, ChannelOrder::Rgba)),
        FORMAT_B8G8R8A8_UNORM => Ok((PixelFormat::Rgba8, ChannelOrder::Bgra)),
        FORMAT_BC1_UNORM => Ok((PixelFormat::Bc1, ChannelOrder::Rgba)),
        FORMAT_BC2_UNORM => Ok((PixelFormat::Bc2, ChannelOrder::Rgba)),
        FORMAT_BC3_UNORM => Ok((PixelFormat::Bc3, ChannelOrder::Rgba)),
        FORMAT_BC4_UNORM => Ok((PixelFormat::Bc4, ChannelOrder::Rgba)),
        FORMAT_BC5_UNORM => Ok((PixelFormat::Bc5, ChannelOrder::Rgba)),
        FORMAT_BC7_UNORM => Ok((PixelFormat::Bc7, ChannelOrder::Rgba)),
        FORMAT_BC3_UNORM_SRGB | FORMAT_BC7_UNORM_SRGB => Err(AssetError::UnsupportedTexture(
            format!("gen9 sRGB BufferFormat {code:#04x} not mapped (sRGB not modelled)"),
        )),
        other => Err(AssetError::UnsupportedTexture(format!(
            "gen9 BufferFormat {other:#04x} not mapped"
        ))),
    }
}

fn u16_at(raw: &[u8; HEADER_LEN], off: usize) -> u16 {
    u16::from_le_bytes([raw[off], raw[off + 1]])
}

fn u32_at(raw: &[u8; HEADER_LEN], off: usize) -> u32 {
    let mut b = [0u8; 4];
    b.copy_from_slice(&raw[off..off + 4]);
    u32::from_le_bytes(b)
}

fn u64_at(raw: &[u8; HEADER_LEN], off: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&raw[off..off + 8]);
    u64::from_le_bytes(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a header buffer with each documented field set to a distinct value.
    fn sample() -> Vec<u8> {
        let mut b = vec![0u8; HEADER_LEN];
        b[0x08..0x0C].copy_from_slice(&7u32.to_le_bytes());
        b[0x0C..0x10].copy_from_slice(&4u32.to_le_bytes());
        b[0x10..0x14].copy_from_slice(&0x0026_0208u32.to_le_bytes());
        b[0x18..0x1A].copy_from_slice(&64u16.to_le_bytes());
        b[0x1A..0x1C].copy_from_slice(&32u16.to_le_bytes());
        b[0x1C..0x1E].copy_from_slice(&1u16.to_le_bytes());
        b[0x1E] = DIMENSION_TEXTURE_2D;
        b[0x1F] = FORMAT_B8G8R8A8_UNORM;
        b[0x20] = 0;
        b[0x22] = 6;
        b[0x26..0x28].copy_from_slice(&1u16.to_le_bytes());
        b[0x28..0x30].copy_from_slice(&0x5000_0200u64.to_le_bytes());
        b[0x30..0x38].copy_from_slice(&0x5000_0300u64.to_le_bytes());
        b[0x38..0x40].copy_from_slice(&0x6000_0000u64.to_le_bytes());
        b[0x40..0x44].copy_from_slice(&0x0000_0002u32.to_le_bytes());
        b
    }

    #[test]
    fn rejects_short_input() {
        assert!(Gen9TextureHeader::parse(&[0u8; HEADER_LEN - 1]).is_err());
    }

    #[test]
    fn typed_fields_come_from_documented_offsets() {
        let h = Gen9TextureHeader::parse(&sample()).unwrap();
        assert_eq!(h.block_count, 7);
        assert_eq!(h.block_stride, 4);
        assert_eq!(h.flags, 0x0026_0208);
        assert_eq!((h.width, h.height, h.depth), (64, 32, 1));
        assert!(h.is_2d());
        assert_eq!(h.format_code, FORMAT_B8G8R8A8_UNORM);
        assert_eq!(h.levels, 6);
        assert_eq!(h.usage_count, 1);
        assert_eq!(h.name_ptr, 0x5000_0200);
        assert_eq!(h.srv_ptr, 0x5000_0300);
        assert_eq!(h.data_ptr, 0x6000_0000);
        assert_eq!(h.usage_data, 2);
    }

    #[test]
    fn raw_bytes_are_kept_exactly() {
        let input = sample();
        let h = Gen9TextureHeader::parse(&input).unwrap();
        assert_eq!(&h.raw[..], &input[..]);
    }

    #[test]
    fn unmapped_bytes_are_preserved_and_reported_not_interpreted() {
        let mut input = sample();
        input[0x14] = 0xAB; // Unknown_14h
        input[0x48] = 0x01; // G9_Unknown_48h
        let h = Gen9TextureHeader::parse(&input).unwrap();
        assert_eq!(h.raw[0x14], 0xAB);
        let nonzero = h.nonzero_unmapped();
        let names: Vec<&str> = nonzero.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, vec!["Unknown_14h", "G9_Unknown_48h"]);
        assert_eq!(nonzero[0].1, vec![0xAB, 0, 0, 0]);
    }

    #[test]
    fn mapped_formats_report_their_channel_order() {
        assert_eq!(
            format_code_to_pixel(0x1C).unwrap(),
            (PixelFormat::Rgba8, ChannelOrder::Rgba)
        );
        assert_eq!(
            format_code_to_pixel(0x57).unwrap(),
            (PixelFormat::Rgba8, ChannelOrder::Bgra)
        );
        assert_eq!(format_code_to_pixel(0x47).unwrap().0, PixelFormat::Bc1);
        assert_eq!(format_code_to_pixel(0x62).unwrap().0, PixelFormat::Bc7);
    }

    #[test]
    fn srgb_and_unknown_codes_are_explicit_errors() {
        for code in [FORMAT_BC7_UNORM_SRGB, FORMAT_BC3_UNORM_SRGB, 0x01, 0x00] {
            let err = format_code_to_pixel(code).unwrap_err();
            assert!(
                matches!(err, AssetError::UnsupportedTexture(_)),
                "code {code:#04x}"
            );
        }
    }
}
