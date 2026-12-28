// Some objects come apart under questioning.
//! YFT fragment / fragDrawable — ORKB `fmt.yft.legacy.gta5`.
//!
//! FragType + FragPhysicsLODGroup / FragBoneTransforms from public CodeWalker
//! `Frag.cs` and corroborating rage-formats docs.

use crate::drawable::{
    parse_drawable_at, ParsedDrawable, FRAG_DRAWABLE_NAME_OFFSET,
};
use crate::error::{AssetError, Result};
use crate::mesh::Mesh;
use openrage_rsc::{ResourceFile, ResourceReader, VirtualPtr, SYSTEM_BASE};

/// 3×4 bone pose row-major → column-major 4×4 (w=1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub fn identity() -> Self {
        Self([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn translation(self) -> [f32; 3] {
        [self.0[12], self.0[13], self.0[14]]
    }

    pub fn with_translation(mut self, t: [f32; 3]) -> Self {
        self.0[12] = t[0];
        self.0[13] = t[1];
        self.0[14] = t[2];
        self
    }

    pub fn from_d3d(m: [f32; 16]) -> Self {
        // FragPhysTransforms store D3D row-major affine matrices with translation
        // in the last row. That memory layout matches our column-major Mat4 where
        // translation lives at indices 12..14 — copy, do not transpose.
        Self(m)
    }
}

#[derive(Debug, Clone)]
pub struct FragmentChild {
    pub group_index: u16,
    pub bone_tag: u16,
    pub drawable: Option<ParsedDrawable>,
    pub transform: Mat4,
}

#[derive(Debug, Clone)]
pub struct FragmentAsset {
    pub name: String,
    pub resource_version: u32,
    pub bound_center: [f32; 3],
    pub bound_radius: f32,
    pub drawable: Option<ParsedDrawable>,
    pub extra_drawables: Vec<ParsedDrawable>,
    pub bone_transforms: Vec<Mat4>,
    pub physics_children: Vec<FragmentChild>,
    pub orkb_ids: Vec<String>,
    pub diagnostics: Vec<String>,
}

impl FragmentAsset {
    pub fn from_bytes(name: &str, data: &[u8]) -> Result<Self> {
        let mut diagnostics = Vec::new();
        if !ResourceFile::is_rsc7(data) {
            return Err(AssetError::Message("YFT expected RSC7".into()));
        }
        let file = ResourceFile::parse(data)?;
        diagnostics.push(format!(
            "rsc7 version={} sys={} gfx={}",
            file.header.version.0, file.header.system_size, file.header.graphics_size
        ));
        let mut reader = ResourceReader::from_file(&file);
        let mut frag = parse_fragment_at(&mut reader, VirtualPtr::system(0), &mut diagnostics)?;
        frag.name = if frag.name.is_empty() {
            name.into()
        } else {
            frag.name
        };
        frag.resource_version = file.header.version.0;
        frag.orkb_ids = vec![
            "fmt.yft.legacy.gta5".into(),
            "fmt.drawable.gta5".into(),
            "fmt.rsc7.header".into(),
        ];
        frag.diagnostics = diagnostics;
        Ok(frag)
    }

    pub fn primary_mesh(&self) -> Option<Mesh> {
        self.drawable.as_ref().and_then(|d| d.merged_mesh())
    }

    /// FragType + fragDrawable + bone pose + one physics child (synthetic).
    pub fn build_synthetic_fixture() -> Result<Vec<u8>> {
        use crate::drawable::build_synthetic_legacy_ydr;

        let ydr = build_synthetic_legacy_ydr()?;
        let file = ResourceFile::parse(&ydr)?;
        let drawable_sys = &file.system;
        let graphics = file.graphics.clone();

        let frag_drawable_off = 0x200usize;
        let mut system = vec![0u8; frag_drawable_off];
        system.extend_from_slice(drawable_sys);
        relocate_system_pointers(&mut system, frag_drawable_off, drawable_sys.len());

        write_f32(&mut system, 0x20, 0.0);
        write_f32(&mut system, 0x24, 0.0);
        write_f32(&mut system, 0x28, 0.0);
        write_f32(&mut system, 0x2C, 5.0);
        write_u64(
            &mut system,
            0x30,
            SYSTEM_BASE + frag_drawable_off as u64,
        );
        write_u64(&mut system, 0x38, 0);
        write_u64(&mut system, 0x40, 0);
        write_u32(&mut system, 0x48, 0);
        write_u32(&mut system, 0x4C, u32::MAX);
        write_u64(&mut system, 0x58, SYSTEM_BASE + 0x180);
        {
            let name = b"openrage_frag\0";
            system[0x180..0x180 + name.len()].copy_from_slice(name);
        }

        write_u64(&mut system, frag_drawable_off + 0xA8, 0);
        let frag_name_off = system.len();
        system.extend_from_slice(b"frag_drawable\0");
        write_u64(
            &mut system,
            frag_drawable_off + 0x130,
            SYSTEM_BASE + frag_name_off as u64,
        );

        // ── BoneTransforms @ FragType+0xA8 ─────────────────────────────────
        while system.len() % 0x10 != 0 {
            system.push(0);
        }
        let bones_off = system.len();
        system.resize(bones_off + 0x20 + 48 * 2, 0);
        system[bones_off + 0x10] = 2; // count
        // Bone 0 identity 3×4
        write_f32(&mut system, bones_off + 0x20, 1.0);
        write_f32(&mut system, bones_off + 0x24, 0.0);
        write_f32(&mut system, bones_off + 0x28, 0.0);
        write_f32(&mut system, bones_off + 0x2C, 0.0);
        write_f32(&mut system, bones_off + 0x30, 0.0);
        write_f32(&mut system, bones_off + 0x34, 1.0);
        write_f32(&mut system, bones_off + 0x38, 0.0);
        write_f32(&mut system, bones_off + 0x3C, 0.0);
        write_f32(&mut system, bones_off + 0x40, 0.0);
        write_f32(&mut system, bones_off + 0x44, 0.0);
        write_f32(&mut system, bones_off + 0x48, 1.0);
        write_f32(&mut system, bones_off + 0x4C, 0.0);
        // Bone 1 translated
        let b1 = bones_off + 0x20 + 48;
        write_f32(&mut system, b1, 1.0);
        write_f32(&mut system, b1 + 0x14, 1.0);
        write_f32(&mut system, b1 + 0x28, 1.0);
        write_f32(&mut system, b1 + 0x0C, 1.0); // tx
        write_f32(&mut system, b1 + 0x1C, 2.0); // ty
        write_f32(&mut system, b1 + 0x2C, 3.0); // tz
        write_u64(&mut system, 0xA8, SYSTEM_BASE + bones_off as u64);

        // ── PhysicsLODGroup @ FragType+0xF0 ────────────────────────────────
        let group_off = system.len();
        system.resize(group_off + 0x30, 0);
        let lod_off = system.len();
        system.resize(lod_off + 0x130, 0);
        write_u64(&mut system, group_off + 0x10, SYSTEM_BASE + lod_off as u64); // PhysicsLOD1
        write_f32(&mut system, lod_off + 0x30, 0.5); // PositionOffset.x
        write_f32(&mut system, lod_off + 0x34, 0.0);
        write_f32(&mut system, lod_off + 0x38, 0.0);

        let children_list_off = system.len();
        system.extend_from_slice(&(SYSTEM_BASE + (system.len() + 16) as u64).to_le_bytes());
        // placeholder — fix after child allocated
        let child_off = system.len();
        system.resize(child_off + 0x100, 0);
        // rewrite children list pointer value
        let list_va = SYSTEM_BASE + children_list_off as u64;
        // Actually store pointer array at children_list_off
        write_u64(
            &mut system,
            children_list_off,
            SYSTEM_BASE + child_off as u64,
        );
        write_u64(&mut system, lod_off + 0xD0, list_va);
        system[lod_off + 0x11D] = 1; // ChildrenCount

        write_u16(&mut system, child_off + 0x10, 0); // GroupIndex
        write_u16(&mut system, child_off + 0x12, 27922); // BoneTag
        // Child drawable → main fragDrawable (shared)
        write_u64(
            &mut system,
            child_off + 0xA0,
            SYSTEM_BASE + frag_drawable_off as u64,
        );

        // FragPhysTransforms
        let xforms_off = system.len();
        system.resize(xforms_off + 0x20 + 64, 0);
        write_u32(&mut system, xforms_off + 0x10, 1);
        // Identity D3D matrix with translation (1,2,3) in last row
        write_f32(&mut system, xforms_off + 0x20, 1.0);
        write_f32(&mut system, xforms_off + 0x34, 1.0);
        write_f32(&mut system, xforms_off + 0x48, 1.0);
        write_f32(&mut system, xforms_off + 0x5C, 1.0);
        write_f32(&mut system, xforms_off + 0x50, 1.0); // m[12] row-major → last row x
        write_f32(&mut system, xforms_off + 0x54, 2.0);
        write_f32(&mut system, xforms_off + 0x58, 3.0);
        write_u64(
            &mut system,
            lod_off + 0x100,
            SYSTEM_BASE + xforms_off as u64,
        );

        write_u64(&mut system, 0xF0, SYSTEM_BASE + group_off as u64);

        let n = system.len().div_ceil(0x2000) * 0x2000;
        system.resize(n.max(0x2000), 0);
        Ok(ResourceFile::build(162, &system, &graphics)?)
    }
}

fn relocate_system_pointers(system: &mut [u8], delta: usize, len: usize) {
    let start = delta;
    let end = (delta + len).min(system.len());
    let mut off = start;
    while off + 8 <= end {
        let v = read_u64(system, off);
        if v >= SYSTEM_BASE && v < SYSTEM_BASE + 0x1000_0000 {
            let local = (v - SYSTEM_BASE) as usize;
            if local < len {
                write_u64(system, off, SYSTEM_BASE + (local + delta) as u64);
            }
        }
        off += 8;
    }
}

fn parse_fragment_at(
    reader: &mut ResourceReader,
    root: VirtualPtr,
    diagnostics: &mut Vec<String>,
) -> Result<FragmentAsset> {
    let bound_center = [
        reader.read_f32_at(VirtualPtr(root.0 + 0x20))?,
        reader.read_f32_at(VirtualPtr(root.0 + 0x24))?,
        reader.read_f32_at(VirtualPtr(root.0 + 0x28))?,
    ];
    let bound_radius = reader.read_f32_at(VirtualPtr(root.0 + 0x2C))?;
    let drawable_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x30))?;
    let drawable_array_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x38))?;
    let drawable_names_pointer = reader.read_u64_at(VirtualPtr(root.0 + 0x40))?;
    let drawable_array_count = reader.read_u32_at(VirtualPtr(root.0 + 0x48))? as usize;
    let name_ptr = reader.read_u64_at(VirtualPtr(root.0 + 0x58))?;
    let name = if name_ptr != 0 {
        reader.string_at(VirtualPtr(name_ptr), 256)?
    } else {
        String::new()
    };

    let bone_transforms_pointer = reader
        .read_u64_at(VirtualPtr(root.0 + 0xA8))
        .unwrap_or(0);
    let physics_group_pointer = reader
        .read_u64_at(VirtualPtr(root.0 + 0xF0))
        .unwrap_or(0);

    diagnostics.push(format!(
        "frag name={name:?} drawable={drawable_pointer:#x} extras={drawable_array_count} bones={bone_transforms_pointer:#x} phys={physics_group_pointer:#x}"
    ));

    let drawable = if drawable_pointer == 0 {
        None
    } else {
        match parse_drawable_at(
            reader,
            VirtualPtr(drawable_pointer),
            FRAG_DRAWABLE_NAME_OFFSET,
        ) {
            Ok(d) => {
                diagnostics.extend(d.diagnostics.iter().cloned());
                Some(d)
            }
            Err(e) => {
                diagnostics.push(format!("fragDrawable: {e}"));
                None
            }
        }
    };

    let mut extra_drawables = Vec::new();
    if drawable_array_pointer != 0 && drawable_array_count > 0 && drawable_array_count <= 4096 {
        let ptrs = reader.read_u64_list(VirtualPtr(drawable_array_pointer), drawable_array_count)?;
        let names = if drawable_names_pointer != 0 {
            reader
                .read_u64_list(VirtualPtr(drawable_names_pointer), drawable_array_count)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        for (i, dp) in ptrs.into_iter().enumerate() {
            if dp == 0 {
                continue;
            }
            match parse_drawable_at(reader, VirtualPtr(dp), FRAG_DRAWABLE_NAME_OFFSET) {
                Ok(mut d) => {
                    if d.name.is_empty() {
                        if let Some(&np) = names.get(i) {
                            if np != 0 {
                                d.name = reader.string_at(VirtualPtr(np), 256).unwrap_or_default();
                            }
                        }
                    }
                    diagnostics.extend(d.diagnostics.iter().cloned());
                    extra_drawables.push(d);
                }
                Err(e) => diagnostics.push(format!("frag extra[{i}]: {e}")),
            }
        }
    }

    let bone_transforms = parse_bone_transforms(reader, bone_transforms_pointer, diagnostics);
    let physics_children =
        parse_physics_children(reader, physics_group_pointer, diagnostics).unwrap_or_default();

    Ok(FragmentAsset {
        name,
        resource_version: 0,
        bound_center,
        bound_radius,
        drawable,
        extra_drawables,
        bone_transforms,
        physics_children,
        orkb_ids: Vec::new(),
        diagnostics: Vec::new(),
    })
}

fn parse_bone_transforms(
    reader: &mut ResourceReader,
    va: u64,
    diagnostics: &mut Vec<String>,
) -> Vec<Mat4> {
    if va == 0 {
        return Vec::new();
    }
    let Ok(header) = reader.read_bytes_at(VirtualPtr(va), 0x20) else {
        return Vec::new();
    };
    let count = header[0x10] as usize;
    if count == 0 || count > 512 {
        return Vec::new();
    }
    let Ok(items) = reader.read_bytes_at(VirtualPtr(va + 0x20), count * 48) else {
        return Vec::new();
    };
    diagnostics.push(format!("frag bones count={count}"));
    items
        .chunks_exact(48)
        .map(|item| {
            let r1 = read_vec4(item, 0);
            let r2 = read_vec4(item, 16);
            let r3 = read_vec4(item, 32);
            Mat4([
                r1[0], r2[0], r3[0], 0.0, r1[1], r2[1], r3[1], 0.0, r1[2], r2[2], r3[2], 0.0,
                r1[3], r2[3], r3[3], 1.0,
            ])
        })
        .collect()
}

fn parse_physics_children(
    reader: &mut ResourceReader,
    group_va: u64,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<FragmentChild>> {
    if group_va == 0 {
        return Ok(Vec::new());
    }
    let lod_pointer = reader.read_u64_at(VirtualPtr(group_va + 0x10))?;
    if lod_pointer == 0 {
        return Ok(Vec::new());
    }
    let position_offset = [
        reader.read_f32_at(VirtualPtr(lod_pointer + 0x30))?,
        reader.read_f32_at(VirtualPtr(lod_pointer + 0x34))?,
        reader.read_f32_at(VirtualPtr(lod_pointer + 0x38))?,
    ];
    let children_pointer = reader.read_u64_at(VirtualPtr(lod_pointer + 0xD0))?;
    let transforms_pointer = reader.read_u64_at(VirtualPtr(lod_pointer + 0x100))?;
    let children_count = reader.read_bytes_at(VirtualPtr(lod_pointer + 0x11D), 1)?[0] as usize;
    if children_pointer == 0 || children_count == 0 || children_count > 256 {
        return Ok(Vec::new());
    }

    let child_ptrs = reader.read_u64_list(VirtualPtr(children_pointer), children_count)?;
    let transforms = parse_physics_transforms(reader, transforms_pointer);
    diagnostics.push(format!(
        "frag physics children={children_count} offset={position_offset:?}"
    ));

    let mut children = Vec::new();
    for (index, pointer) in child_ptrs.into_iter().enumerate() {
        if pointer == 0 {
            continue;
        }
        let group_index = reader.read_u16_at(VirtualPtr(pointer + 0x10))?;
        let bone_tag = reader.read_u16_at(VirtualPtr(pointer + 0x12))?;
        let drawable_pointer = reader.read_u64_at(VirtualPtr(pointer + 0xA0))?;
        let drawable = if drawable_pointer == 0 {
            None
        } else {
            // Shared with main drawable is common — soft-fail on cycle.
            match parse_drawable_at(
                reader,
                VirtualPtr(drawable_pointer),
                FRAG_DRAWABLE_NAME_OFFSET,
            ) {
                Ok(d) => Some(d),
                Err(e) => {
                    diagnostics.push(format!("phys child[{index}] drawable: {e}"));
                    None
                }
            }
        };
        let transform = match transforms.get(index) {
            Some(m) => {
                let t = m.translation();
                m.with_translation([
                    t[0] + position_offset[0],
                    t[1] + position_offset[1],
                    t[2] + position_offset[2],
                ])
            }
            None => Mat4::identity(),
        };
        children.push(FragmentChild {
            group_index,
            bone_tag,
            drawable,
            transform,
        });
    }
    Ok(children)
}

fn parse_physics_transforms(reader: &mut ResourceReader, va: u64) -> Vec<Mat4> {
    if va == 0 {
        return Vec::new();
    }
    let Ok(count) = reader.read_u32_at(VirtualPtr(va + 0x10)) else {
        return Vec::new();
    };
    let count = count as usize;
    if count == 0 || count > 256 {
        return Vec::new();
    }
    let Ok(items) = reader.read_bytes_at(VirtualPtr(va + 0x20), count * 64) else {
        return Vec::new();
    };
    items
        .chunks_exact(64)
        .map(|item| {
            let mut floats = [0.0f32; 16];
            for (i, slot) in floats.iter_mut().enumerate() {
                *slot = f32::from_bits(u32::from_le_bytes(
                    item[i * 4..i * 4 + 4].try_into().unwrap(),
                ));
            }
            Mat4::from_d3d(floats)
        })
        .collect()
}

fn read_vec4(data: &[u8], offset: usize) -> [f32; 4] {
    let mut v = [0f32; 4];
    for i in 0..4 {
        v[i] = f32::from_bits(u32::from_le_bytes(
            data[offset + i * 4..offset + i * 4 + 4]
                .try_into()
                .unwrap(),
        ));
    }
    v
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
fn read_u64(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_yft_frag_drawable_bones_physics() {
        let bytes = FragmentAsset::build_synthetic_fixture().unwrap();
        let frag = FragmentAsset::from_bytes("prop.yft", &bytes).unwrap();
        assert_eq!(frag.name, "openrage_frag");
        let d = frag.drawable.as_ref().expect("main drawable");
        assert_eq!(d.name, "frag_drawable");
        let mesh = frag.primary_mesh().expect("mesh");
        mesh.assert_not_simple_geometry();
        assert_eq!(frag.bone_transforms.len(), 2);
        let t = frag.bone_transforms[1].translation();
        assert!((t[0] - 1.0).abs() < 1e-5);
        assert!((t[1] - 2.0).abs() < 1e-5);
        assert!((t[2] - 3.0).abs() < 1e-5);
        assert_eq!(frag.physics_children.len(), 1);
        assert_eq!(frag.physics_children[0].bone_tag, 27922);
        let pt = frag.physics_children[0].transform.translation();
        // D3D identity last-row (1,2,3) + position_offset.x 0.5
        assert!((pt[0] - 1.5).abs() < 1e-4, "got {pt:?}");
        assert!(frag
            .orkb_ids
            .iter()
            .any(|id| id == "fmt.yft.legacy.gta5"));
    }
}
