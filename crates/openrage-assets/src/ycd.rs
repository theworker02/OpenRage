// The choreography is in the dictionary. The rhythm is still missing.
//! YCD ClipDictionary — ORKB `fmt.ycd.legacy.gta5`.
//!
//! Header + animation/clip map enumeration only. Sequence compression is
//! explicitly unsupported (`unk.ycd-sequence-compression`).

use crate::error::{AssetError, Result};
use openrage_rsc::{ResourceFile, ResourceReader, VirtualPtr, SYSTEM_BASE};

#[derive(Debug, Clone)]
pub struct AnimationHeader {
    pub hash: u32,
    pub frames: u16,
    pub sequence_frame_limit: u16,
    pub duration: f32,
}

#[derive(Debug, Clone)]
pub struct ClipMapEntryInfo {
    pub hash: u32,
    pub pointer: u64,
}

#[derive(Debug, Clone)]
pub struct ClipDictionaryAsset {
    pub name: String,
    pub resource_version: u32,
    pub animations: Vec<AnimationHeader>,
    pub clip_entries: Vec<ClipMapEntryInfo>,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
    /// True until sequence decode exists.
    pub sequences_unsupported: bool,
}

impl ClipDictionaryAsset {
    pub fn from_bytes(name: &str, data: &[u8]) -> Result<Self> {
        let mut diagnostics = Vec::new();
        if !ResourceFile::is_rsc7(data) {
            return Err(AssetError::Message("YCD expected RSC7".into()));
        }
        let file = ResourceFile::parse(data)?;
        let mut reader = ResourceReader::from_file(&file);
        let mut asset = parse_clip_dictionary_at(&mut reader, VirtualPtr::system(0), &mut diagnostics)?;
        asset.name = if asset.name.is_empty() {
            name.into()
        } else {
            asset.name
        };
        asset.resource_version = file.header.version.0;
        asset.orkb_ids = vec![
            "fmt.ycd.legacy.gta5".into(),
            "unk.ycd-sequence-compression".into(),
            "fmt.rsc7.header".into(),
        ];
        asset.diagnostics = diagnostics;
        asset.sequences_unsupported = true;
        Ok(asset)
    }

    /// Synthetic ClipDictionary with one AnimationMap entry (no sequences).
    pub fn build_synthetic_fixture() -> Result<Vec<u8>> {
        let mut system = vec![0u8; 0x400];
        // ClipDictionary
        write_u64(&mut system, 0x18, SYSTEM_BASE + 0x80); // Animations → AnimationMap
        write_u32(&mut system, 0x20, 0x0000_0101);
        write_u64(&mut system, 0x28, SYSTEM_BASE + 0x200); // Clips pointer array
        write_u16(&mut system, 0x30, 1); // capacity
        write_u16(&mut system, 0x32, 1); // entries
        write_u32(&mut system, 0x34, 0x0100_0000);

        // AnimationMap @0x80
        write_u32(&mut system, 0x80 + 0x04, 1);
        write_u64(&mut system, 0x80 + 0x18, SYSTEM_BASE + 0xC0); // entry ptrs
        write_u16(&mut system, 0x80 + 0x20, 1);
        write_u16(&mut system, 0x80 + 0x22, 1);
        write_u32(&mut system, 0x80 + 0x24, 16_777_216);
        write_u32(&mut system, 0x80 + 0x28, 1);

        write_u64(&mut system, 0xC0, SYSTEM_BASE + 0x100); // AnimationMapEntry*
        // AnimationMapEntry
        write_u32(&mut system, 0x100, 0xDEAD_BEEF); // hash
        write_u64(&mut system, 0x108, SYSTEM_BASE + 0x140); // Animation*
        // Animation header (96 bytes room)
        write_u32(&mut system, 0x140 + 0x04, 1);
        write_u8(&mut system, 0x140 + 0x11, 1);
        write_u16(&mut system, 0x140 + 0x14, 30); // Frames
        write_u16(&mut system, 0x140 + 0x16, 30); // SequenceFrameLimit
        write_f32(&mut system, 0x140 + 0x18, 1.0); // Duration

        // Empty clip slot (pointer 0) — map capacity 1
        write_u64(&mut system, 0x200, 0);

        let n = system.len().div_ceil(0x2000) * 0x2000;
        system.resize(n.max(0x2000), 0);
        Ok(ResourceFile::build(46, &system, &[])?)
    }
}

fn parse_clip_dictionary_at(
    reader: &mut ResourceReader,
    root: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<ClipDictionaryAsset> {
    let animations_map_ptr = reader.read_u64_at(VirtualPtr(root.0 + 0x18))?;
    let clips_ptr = reader.read_u64_at(VirtualPtr(root.0 + 0x28))?;
    let clips_cap = reader.read_u16_at(VirtualPtr(root.0 + 0x30))? as usize;
    let clips_entries = reader.read_u16_at(VirtualPtr(root.0 + 0x32))? as usize;
    diagnostics.push(format!(
        "ycd anim_map={animations_map_ptr:#x} clips={clips_entries}/{clips_cap}"
    ));

    let animations = parse_animation_map(reader, animations_map_ptr, diagnostics)?;
    let clip_entries = parse_clip_pointers(reader, clips_ptr, clips_cap, diagnostics)?;

    Ok(ClipDictionaryAsset {
        name: String::new(),
        resource_version: 0,
        animations,
        clip_entries,
        orkb_ids: Vec::new(),
        diagnostics: Vec::new(),
        sequences_unsupported: true,
    })
}

fn parse_animation_map(
    reader: &mut ResourceReader,
    va: u64,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<AnimationHeader>> {
    if va == 0 {
        return Ok(Vec::new());
    }
    reader.mark_visit(va)?;
    let entries_ptr = reader.read_u64_at(VirtualPtr(va + 0x18))?;
    let capacity = reader.read_u16_at(VirtualPtr(va + 0x20))? as usize;
    let entries = reader.read_u16_at(VirtualPtr(va + 0x22))? as usize;
    if entries_ptr == 0 || capacity == 0 || capacity > 4096 {
        return Ok(Vec::new());
    }
    let ptrs = reader.read_u64_list(VirtualPtr(entries_ptr), capacity)?;
    let mut out = Vec::new();
    let mut seen = 0usize;
    for p in ptrs {
        if p == 0 {
            continue;
        }
        let mut cur = p;
        let mut hops = 0;
        while cur != 0 && hops < 64 {
            hops += 1;
            let hash = reader.read_u32_at(VirtualPtr(cur))?;
            let anim_ptr = reader.read_u64_at(VirtualPtr(cur + 0x08))?;
            let next = reader.read_u64_at(VirtualPtr(cur + 0x10))?;
            if anim_ptr != 0 {
                match parse_animation_header(reader, anim_ptr, hash) {
                    Ok(h) => {
                        out.push(h);
                        seen += 1;
                    }
                    Err(e) => diagnostics.push(format!("animation @{anim_ptr:#x}: {e}")),
                }
            }
            cur = next;
        }
        if seen >= entries && entries > 0 {
            break;
        }
    }
    diagnostics.push(format!("ycd animations enumerated={}", out.len()));
    Ok(out)
}

fn parse_animation_header(
    reader: &mut ResourceReader,
    va: u64,
    hash: u32,
) -> Result<AnimationHeader> {
    reader.mark_visit(va)?;
    let frames = reader.read_u16_at(VirtualPtr(va + 0x14))?;
    let sequence_frame_limit = reader.read_u16_at(VirtualPtr(va + 0x16))?;
    let duration = reader.read_f32_at(VirtualPtr(va + 0x18))?;
    Ok(AnimationHeader {
        hash,
        frames,
        sequence_frame_limit,
        duration,
    })
}

fn parse_clip_pointers(
    reader: &mut ResourceReader,
    va: u64,
    capacity: usize,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<ClipMapEntryInfo>> {
    if va == 0 || capacity == 0 || capacity > 4096 {
        return Ok(Vec::new());
    }
    let ptrs = reader.read_u64_list(VirtualPtr(va), capacity)?;
    let mut out = Vec::new();
    for p in ptrs {
        if p == 0 {
            continue;
        }
        // UNVERIFIED: the hash location at ClipBase+0x08 is a guess shared by no cited source.
        // Treat `hash` here as diagnostic only (see fmt.ycd.legacy.gta5 limitations).
        let hash = reader.read_u32_at(VirtualPtr(p + 0x08)).unwrap_or(0);
        out.push(ClipMapEntryInfo { hash, pointer: p });
    }
    diagnostics.push(format!("ycd clip slots non-null={}", out.len()));
    Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_ycd_enumerates_animation_header() {
        let bytes = ClipDictionaryAsset::build_synthetic_fixture().unwrap();
        let dict = ClipDictionaryAsset::from_bytes("test.ycd", &bytes).unwrap();
        assert!(dict.sequences_unsupported);
        assert_eq!(dict.animations.len(), 1);
        assert_eq!(dict.animations[0].hash, 0xDEAD_BEEF);
        assert_eq!(dict.animations[0].frames, 30);
        assert!((dict.animations[0].duration - 1.0).abs() < 1e-5);
        assert!(dict
            .orkb_ids
            .iter()
            .any(|id| id == "unk.ycd-sequence-compression"));
    }
}
