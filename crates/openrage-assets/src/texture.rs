// The wall has pores now. Rent just doubled.
//! Normalized textures — ORKB `norm.texture`.

use crate::error::{AssetError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    Rgba8,
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
}

impl PixelFormat {
    pub fn bytes_per_block(self) -> Option<usize> {
        match self {
            Self::Rgba8 => None,
            Self::Bc1 | Self::Bc4 => Some(8),
            Self::Bc2 | Self::Bc3 | Self::Bc5 | Self::Bc7 => Some(16),
        }
    }

    pub fn is_block_compressed(self) -> bool {
        !matches!(self, Self::Rgba8)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextureImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub mip_count: u32,
    pub srgb: bool,
    /// Mip 0 bytes (RGBA8 or compressed blocks). Kept for callers that only need top level.
    pub data: Vec<u8>,
    /// Full mip chain including mip 0 (contiguous levels as stored in graphics).
    #[serde(default)]
    pub mips: Vec<Vec<u8>>,
    pub orkb_ids: Vec<String>,
}

impl TextureImage {
    pub fn validate(&self) -> Result<()> {
        if self.width == 0 || self.height == 0 {
            return Err(AssetError::InvalidTexture("zero dimension".into()));
        }
        if self.width > 16384 || self.height > 16384 {
            return Err(AssetError::InvalidTexture("dimension too large".into()));
        }
        let expected = level_byte_size(self.width, self.height, self.format)?;
        if self.data.len() < expected {
            return Err(AssetError::InvalidTexture(format!(
                "truncated mip0: have {} need {expected}",
                self.data.len()
            )));
        }
        if !self.mips.is_empty() {
            if self.mips.len() as u32 != self.mip_count && self.mip_count > 0 {
                return Err(AssetError::InvalidTexture(format!(
                    "mip_count {} != mips.len {}",
                    self.mip_count,
                    self.mips.len()
                )));
            }
            let mut w = self.width;
            let mut h = self.height;
            for (i, level) in self.mips.iter().enumerate() {
                let need = level_byte_size(w.max(1), h.max(1), self.format)?;
                if level.len() < need {
                    return Err(AssetError::InvalidTexture(format!(
                        "truncated mip{i}: have {} need {need}",
                        level.len()
                    )));
                }
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
        }
        Ok(())
    }

    /// Checkerboard RGBA8 for fixtures (single mip).
    pub fn checker(name: &str, size: u32) -> Self {
        let data = checker_level(size);
        Self {
            name: name.into(),
            width: size,
            height: size,
            format: PixelFormat::Rgba8,
            mip_count: 1,
            srgb: true,
            mips: vec![data.clone()],
            data,
            orkb_ids: vec!["norm.texture".into()],
        }
    }

    /// Checkerboard with a full mip chain (size must be power-of-two).
    pub fn checker_with_mips(name: &str, size: u32, levels: u32) -> Self {
        let levels = levels.max(1).min(16);
        let mut mips = Vec::with_capacity(levels as usize);
        let mut w = size;
        for _ in 0..levels {
            mips.push(checker_level(w.max(1)));
            if w <= 1 {
                break;
            }
            w /= 2;
        }
        let data = mips[0].clone();
        Self {
            name: name.into(),
            width: size,
            height: size,
            format: PixelFormat::Rgba8,
            mip_count: mips.len() as u32,
            srgb: true,
            data,
            mips,
            orkb_ids: vec!["norm.texture".into()],
        }
    }

    /// Concatenate mip levels in Rage graphics order (mip0, mip1, …).
    pub fn concatenated_mips(&self) -> Vec<u8> {
        if self.mips.is_empty() {
            return self.data.clone();
        }
        let mut out = Vec::new();
        for m in &self.mips {
            out.extend_from_slice(m);
        }
        out
    }

    /// Decode BC1/BC3 top-level to RGBA8 when needed (CPU fallback).
    pub fn to_rgba8(&self) -> Result<Vec<u8>> {
        self.validate()?;
        match self.format {
            PixelFormat::Rgba8 => Ok(self.data[..(self.width * self.height * 4) as usize].to_vec()),
            PixelFormat::Bc1 => decode_bc1(self.width, self.height, &self.data),
            PixelFormat::Bc3 => decode_bc3(self.width, self.height, &self.data),
            other => Err(AssetError::UnsupportedTexture(format!(
                "CPU decode not implemented for {other:?}"
            ))),
        }
    }
}

/// Byte order of 8-bit-per-channel, four-component source pixels before normalisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOrder {
    Rgba,
    Bgra,
}

/// Swap the first and third byte of every four-byte pixel. The operation is its own inverse,
/// so it converts BGRA to RGBA and back. Trailing bytes that do not form a whole pixel are left
/// unchanged.
pub fn swap_red_blue_in_place(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
}

fn checker_level(size: u32) -> Vec<u8> {
    let size = size.max(1);
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let on = ((x / 8) + (y / 8)) % 2 == 0;
            if on {
                data.extend_from_slice(&[220, 60, 60, 255]);
            } else {
                data.extend_from_slice(&[40, 40, 50, 255]);
            }
        }
    }
    data
}

pub fn level_byte_size(width: u32, height: u32, format: PixelFormat) -> Result<usize> {
    match format {
        PixelFormat::Rgba8 => (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| AssetError::InvalidTexture("rgba size overflow".into())),
        fmt => {
            let bw = width.div_ceil(4).max(1) as usize;
            let bh = height.div_ceil(4).max(1) as usize;
            let bpb = fmt
                .bytes_per_block()
                .ok_or_else(|| AssetError::UnsupportedTexture(format!("{fmt:?}")))?;
            bw.checked_mul(bh)
                .and_then(|n| n.checked_mul(bpb))
                .ok_or_else(|| AssetError::InvalidTexture("bc size overflow".into()))
        }
    }
}

/// Split a contiguous mip chain (Rage graphics layout) into per-level buffers.
pub fn split_mip_chain(
    width: u32,
    height: u32,
    format: PixelFormat,
    levels: u32,
    data: &[u8],
) -> Result<Vec<Vec<u8>>> {
    let levels = levels.max(1);
    let mut mips = Vec::with_capacity(levels as usize);
    let mut off = 0usize;
    let mut w = width;
    let mut h = height;
    for _ in 0..levels {
        let need = level_byte_size(w.max(1), h.max(1), format)?;
        if off + need > data.len() {
            return Err(AssetError::InvalidTexture(format!(
                "mip chain truncated at level {}: need {need} have {}",
                mips.len(),
                data.len().saturating_sub(off)
            )));
        }
        mips.push(data[off..off + need].to_vec());
        off += need;
        if w <= 1 && h <= 1 {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    Ok(mips)
}

fn decode_bc1(width: u32, height: u32, data: &[u8]) -> Result<Vec<u8>> {
    // Minimal BC1 decoder for fixtures / fallback.
    let bw = width.div_ceil(4);
    let bh = height.div_ceil(4);
    let mut out = vec![0u8; (width * height * 4) as usize];
    let mut off = 0;
    for by in 0..bh {
        for bx in 0..bw {
            if off + 8 > data.len() {
                return Err(AssetError::InvalidTexture("bc1 truncated".into()));
            }
            let c0 = u16::from_le_bytes([data[off], data[off + 1]]);
            let c1 = u16::from_le_bytes([data[off + 2], data[off + 3]]);
            let bits = u32::from_le_bytes([
                data[off + 4],
                data[off + 5],
                data[off + 6],
                data[off + 7],
            ]);
            off += 8;
            let palette = bc1_palette(c0, c1);
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= width || y >= height {
                        continue;
                    }
                    let idx = ((bits >> (2 * (py * 4 + px))) & 3) as usize;
                    let p = palette[idx];
                    let o = ((y * width + x) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&p);
                }
            }
        }
    }
    Ok(out)
}

fn decode_bc3(width: u32, height: u32, data: &[u8]) -> Result<Vec<u8>> {
    let bw = width.div_ceil(4);
    let bh = height.div_ceil(4);
    let mut out = vec![0u8; (width * height * 4) as usize];
    let mut off = 0;
    for by in 0..bh {
        for bx in 0..bw {
            if off + 16 > data.len() {
                return Err(AssetError::InvalidTexture("bc3 truncated".into()));
            }
            // Skip alpha block (8 bytes) — fill opaque for Phase 2 smoke.
            off += 8;
            let c0 = u16::from_le_bytes([data[off], data[off + 1]]);
            let c1 = u16::from_le_bytes([data[off + 2], data[off + 3]]);
            let bits = u32::from_le_bytes([
                data[off + 4],
                data[off + 5],
                data[off + 6],
                data[off + 7],
            ]);
            off += 8;
            let palette = bc1_palette(c0, c1);
            for py in 0..4 {
                for px in 0..4 {
                    let x = bx * 4 + px;
                    let y = by * 4 + py;
                    if x >= width || y >= height {
                        continue;
                    }
                    let idx = ((bits >> (2 * (py * 4 + px))) & 3) as usize;
                    let mut p = palette[idx];
                    p[3] = 255;
                    let o = ((y * width + x) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&p);
                }
            }
        }
    }
    Ok(out)
}

fn bc1_palette(c0: u16, c1: u16) -> [[u8; 4]; 4] {
    let rgb = |c: u16| -> [u8; 3] {
        let r = ((c >> 11) & 0x1F) as u8;
        let g = ((c >> 5) & 0x3F) as u8;
        let b = (c & 0x1F) as u8;
        [(r * 255) / 31, (g * 255) / 63, (b * 255) / 31]
    };
    let a = rgb(c0);
    let b = rgb(c1);
    let lerp = |x: u8, y: u8, n: u32, d: u32| ((n * x as u32 + (d - n) * y as u32) / d) as u8;
    let mut p = [[0u8; 4]; 4];
    p[0] = [a[0], a[1], a[2], 255];
    p[1] = [b[0], b[1], b[2], 255];
    if c0 > c1 {
        p[2] = [
            lerp(a[0], b[0], 2, 3),
            lerp(a[1], b[1], 2, 3),
            lerp(a[2], b[2], 2, 3),
            255,
        ];
        p[3] = [
            lerp(a[0], b[0], 1, 3),
            lerp(a[1], b[1], 1, 3),
            lerp(a[2], b[2], 1, 3),
            255,
        ];
    } else {
        p[2] = [
            lerp(a[0], b[0], 1, 2),
            lerp(a[1], b[1], 1, 2),
            lerp(a[2], b[2], 1, 2),
            255,
        ];
        p[3] = [0, 0, 0, 0];
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checker_validates() {
        let t = TextureImage::checker("c", 32);
        t.validate().unwrap();
        assert_eq!(t.to_rgba8().unwrap().len(), 32 * 32 * 4);
    }

    #[test]
    fn mip_chain_split_roundtrip() {
        let t = TextureImage::checker_with_mips("m", 32, 4);
        t.validate().unwrap();
        assert_eq!(t.mips.len(), 4);
        assert_eq!(t.mips[0].len(), 32 * 32 * 4);
        assert_eq!(t.mips[1].len(), 16 * 16 * 4);
        assert_eq!(t.mips[3].len(), 4 * 4 * 4);
        let cat = t.concatenated_mips();
        let split = split_mip_chain(32, 32, PixelFormat::Rgba8, 4, &cat).unwrap();
        assert_eq!(split.len(), 4);
        assert_eq!(split[2], t.mips[2]);
    }
}
