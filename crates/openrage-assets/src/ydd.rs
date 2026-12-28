// A lineup of drawables. The witness picked the lamppost.
//! YDD drawable dictionary — ORKB `fmt.ydd.legacy.gta5`.
//!
//! `pgDictionary<Drawable>` uses the same list shape as YTD (pointer list @0x30,
//! count @0x38) per public blancodagoat §18 / CodeWalker.

use crate::drawable::{build_synthetic_legacy_ydr, parse_drawable_at, ParsedDrawable};
use crate::error::{AssetError, Result};
use crate::material::Material;
use crate::mesh::Mesh;
use crate::texture::TextureImage;
use openrage_core::jenkins_lowercase;
use openrage_rsc::{ResourceFile, ResourceReader, VirtualPtr, SYSTEM_BASE};

#[derive(Debug, Clone)]
pub struct DrawableDictionaryAsset {
    pub name: String,
    pub resource_version: u32,
    pub entries: Vec<DrawableDictionaryEntry>,
    pub name_hashes: Vec<u32>,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DrawableDictionaryEntry {
    pub name: String,
    pub name_hash: u32,
    pub drawable: ParsedDrawable,
}

impl DrawableDictionaryAsset {
    pub fn from_bytes(name: &str, data: &[u8]) -> Result<Self> {
        let mut diagnostics = Vec::new();
        if !ResourceFile::is_rsc7(data) {
            return Err(AssetError::Message("YDD expected RSC7".into()));
        }
        let file = ResourceFile::parse(data)?;
        diagnostics.push(format!(
            "rsc7 version={} sys={} gfx={}",
            file.header.version.0, file.header.system_size, file.header.graphics_size
        ));

        let mut reader = ResourceReader::from_file(&file);
        let entries = parse_drawable_dictionary_at(&mut reader, VirtualPtr::system(0), &mut diagnostics)?;
        if entries.is_empty() {
            return Err(AssetError::Message(format!(
                "YDD dictionary empty; {diagnostics:?}"
            )));
        }
        let name_hashes: Vec<u32> = entries.iter().map(|e| e.name_hash).collect();
        Ok(Self {
            name: name.into(),
            resource_version: file.header.version.0,
            entries,
            name_hashes,
            orkb_ids: vec![
                "fmt.ydd.legacy.gta5".into(),
                "fmt.drawable.gta5".into(),
                "fmt.rsc7.header".into(),
                "fmt.rsc.pointer-list64".into(),
            ],
            diagnostics,
        })
    }

    /// Flatten High-LOD meshes from every dictionary entry (complex geometry only).
    pub fn primary_meshes(&self) -> Vec<(String, Mesh)> {
        let mut out = Vec::new();
        for e in &self.entries {
            if let Some(m) = e.drawable.merged_mesh() {
                out.push((e.name.clone(), m));
            }
        }
        out
    }

    pub fn all_materials(&self) -> Vec<Material> {
        let mut mats = Vec::new();
        for e in &self.entries {
            mats.extend(e.drawable.materials());
        }
        mats
    }

    pub fn all_textures(&self) -> Vec<TextureImage> {
        let mut tex = Vec::new();
        for e in &self.entries {
            tex.extend(e.drawable.embedded_textures());
        }
        tex
    }

    /// Two-entry synthetic dictionary; each drawable reuses the complex-prop mesh layout.
    pub fn build_synthetic_fixture() -> Result<Vec<u8>> {
        Self::build_synthetic_fixture_with_names(&["dict_prop_a", "dict_prop_b"])
    }

    /// Synthetic YDD whose entry name hashes match `names` (shared drawable payload).
    ///
    /// Used for world-block fixtures (e.g. `or_head_001` inside `or_ped_heads.ydd`).
    pub fn build_synthetic_fixture_with_names(names: &[&str]) -> Result<Vec<u8>> {
        if names.is_empty() || names.len() > 64 {
            return Err(AssetError::Message(
                "YDD fixture needs 1..=64 entry names".into(),
            ));
        }
        let single = build_synthetic_legacy_ydr()?;
        let file = ResourceFile::parse(&single)?;
        let drawable_sys = file.system.clone();
        let graphics = file.graphics.clone();

        // Dictionary header in [0, 0x100); one relocated drawable shared by all slots.
        let drawable_off = 0x100usize;
        let mut system = vec![0u8; drawable_off];
        system.extend_from_slice(&drawable_sys);
        relocate_system_pointers(&mut system, drawable_off, drawable_sys.len());

        let mut name_offsets = Vec::with_capacity(names.len());
        for name in names {
            name_offsets.push(system.len());
            system.extend_from_slice(name.as_bytes());
            system.push(0);
        }
        while system.len() % 0x10 != 0 {
            system.push(0);
        }
        // Point the drawable's name at the first entry string (others keyed by hash list).
        write_u64(
            &mut system,
            drawable_off + 0xA8,
            SYSTEM_BASE + name_offsets[0] as u64,
        );

        let hashes_off = system.len();
        for name in names {
            system.extend_from_slice(&jenkins_lowercase(name).to_le_bytes());
        }
        let ptrs_off = system.len();
        let d_va = SYSTEM_BASE + drawable_off as u64;
        for _ in names {
            system.extend_from_slice(&d_va.to_le_bytes());
        }

        let count = names.len() as u16;
        write_u64(&mut system, 0x20, SYSTEM_BASE + hashes_off as u64);
        write_u16(&mut system, 0x28, count);
        write_u16(&mut system, 0x2A, count);
        write_u64(&mut system, 0x30, SYSTEM_BASE + ptrs_off as u64);
        write_u16(&mut system, 0x38, count);
        write_u16(&mut system, 0x3A, count);

        let n = system.len().div_ceil(0x2000) * 0x2000;
        system.resize(n.max(0x2000), 0);
        Ok(ResourceFile::build(165, &system, &graphics)?)
    }

    /// Look up an entry by name (case-insensitive) or jenkins hash match.
    pub fn find_entry(&self, name: &str) -> Option<&DrawableDictionaryEntry> {
        let h = jenkins_lowercase(name);
        self.entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name) || e.name_hash == h)
    }
}

fn relocate_system_pointers(system: &mut [u8], delta: usize, len: usize) {
    let start = delta;
    let end = (delta + len).min(system.len());
    let mut off = start;
    while off + 8 <= end {
        let v = u64::from_le_bytes(system[off..off + 8].try_into().unwrap());
        if v >= SYSTEM_BASE && v < SYSTEM_BASE + 0x1000_0000 {
            let local = (v - SYSTEM_BASE) as usize;
            if local < len {
                write_u64(system, off, SYSTEM_BASE + (local + delta) as u64);
            }
        }
        off += 8;
    }
}

pub fn parse_drawable_dictionary_at(
    reader: &mut ResourceReader,
    root: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<DrawableDictionaryEntry>> {
    let hashes_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x20))?;
    let hash_count = reader.read_u16_at(VirtualPtr(root.0 + 0x28))? as usize;
    let drawables_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x30))?;
    let drawable_count = reader.read_u16_at(VirtualPtr(root.0 + 0x38))? as usize;

    diagnostics.push(format!(
        "ydd hashes={hash_count}@{hashes_pointer:#x} drawables={drawable_count}@{drawables_pointer:#x}"
    ));

    if drawable_count == 0 || drawable_count > 4096 || drawables_pointer == 0 {
        return Ok(Vec::new());
    }

    let hashes = if hashes_pointer != 0 && hash_count > 0 {
        reader
            .read_u32_list(VirtualPtr(hashes_pointer), hash_count.min(drawable_count))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let ptrs = reader.read_u64_list(VirtualPtr(drawables_pointer), drawable_count)?;
    let mut entries = Vec::new();
    let mut by_ptr: std::collections::HashMap<u64, ParsedDrawable> =
        std::collections::HashMap::new();
    for (i, dp) in ptrs.into_iter().enumerate() {
        if dp == 0 {
            continue;
        }
        let drawable = if let Some(existing) = by_ptr.get(&dp) {
            existing.clone()
        } else {
            match parse_drawable_at(reader, VirtualPtr(dp), crate::drawable::DRAWABLE_NAME_OFFSET) {
                Ok(d) => {
                    diagnostics.extend(d.diagnostics.iter().cloned());
                    by_ptr.insert(dp, d.clone());
                    d
                }
                Err(e) => {
                    diagnostics.push(format!("ydd drawable[{i}] @{dp:#x}: {e}"));
                    continue;
                }
            }
        };
        let name = if drawable.name.is_empty() {
            hashes
                .get(i)
                .map(|h| format!("hash_{h:#010x}"))
                .unwrap_or_else(|| format!("drawable_{i}"))
        } else if entries
            .iter()
            .any(|e: &DrawableDictionaryEntry| e.name == drawable.name)
        {
            format!("{}_{i}", drawable.name)
        } else {
            drawable.name.clone()
        };
        let name_hash = hashes
            .get(i)
            .copied()
            .unwrap_or_else(|| jenkins_lowercase(&name));
        entries.push(DrawableDictionaryEntry {
            name,
            name_hash,
            drawable,
        });
    }
    Ok(entries)
}

fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}
fn write_u64(data: &mut [u8], offset: usize, value: u64) {
    data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_ydd_iterates_entries() {
        let bytes = DrawableDictionaryAsset::build_synthetic_fixture().unwrap();
        let dict = DrawableDictionaryAsset::from_bytes("props.ydd", &bytes).unwrap();
        assert!(dict.entries.len() >= 1);
        let meshes = dict.primary_meshes();
        assert!(!meshes.is_empty());
        meshes[0].1.assert_not_simple_geometry();
        assert!(dict
            .orkb_ids
            .iter()
            .any(|id| id == "fmt.ydd.legacy.gta5"));
    }
}
