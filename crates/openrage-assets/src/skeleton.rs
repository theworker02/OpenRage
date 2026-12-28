// Our only department with a strict bring-your-own-spine policy.
//! Drawable Skeleton / Bone — ORKB `fmt.skeleton.gta5`.
//!
//! Offsets and load-time handling from public CodeWalker `Drawable.cs`
//! (`Skeleton.BuildBonesMap`, `Skeleton.BuildTransformations`, `Bone.Read`), corroborated
//! by rage-formats. Stored matrices are D3D row-major; `from_cols_array` on the raw memory
//! yields the equivalent column-vector matrix.
//!
//! The stored arrays are **not** clean affine matrices:
//! - `Transformations` (@0x30): local transform whose fourth column (memory 3, 7, 11, 15) is
//!   an unknown vector (CodeWalker `TransformUnk`, "still dont know what this is").
//! - `TransformationsInverted` (@0x28): inverse global bind transform written with a zero
//!   fourth column, so M44 is 0 in the file. CodeWalker sets M44 = 1 on load.
//!
//! The parser keeps the unknown column in [`ParsedSkeleton::transform_unk`] and returns
//! affine matrices (fourth column 0,0,0,1) in `local_transforms` and `inverse_binds`.

use crate::error::Result;
use openrage_rsc::{ResourceReader, VirtualPtr};

#[derive(Debug, Clone)]
pub struct ParsedBone {
    pub name: String,
    pub rotation: [f32; 4],
    pub translation: [f32; 3],
    pub scale: [f32; 3],
    pub parent_index: i16,
    pub next_sibling: i16,
    pub flags: u16,
    pub index: i16,
    pub tag: u16,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedSkeleton {
    pub bones: Vec<ParsedBone>,
    pub parent_indices: Vec<i16>,
    /// Local bind transforms, made affine (column-major 4×4). Empty when the file has none.
    pub local_transforms: Vec<[f32; 16]>,
    /// Inverse global bind transforms, made affine (column-major 4×4). Empty when absent.
    pub inverse_binds: Vec<[f32; 16]>,
    /// Raw fourth column of each stored local transform (CodeWalker `TransformUnk`). Unknown meaning.
    pub transform_unk: Vec<[f32; 4]>,
    pub diagnostics: Vec<String>,
}

/// Memory indices of the D3D fourth column (M14, M24, M34, M44).
const COLUMN4: [usize; 4] = [3, 7, 11, 15];

/// Parse a Skeleton block at `va` (DrawableBase.SkeletonPointer).
pub fn parse_skeleton_at(
    reader: &mut ResourceReader,
    va: u64,
    diagnostics: &mut Vec<String>,
) -> Result<Option<ParsedSkeleton>> {
    if va == 0 {
        return Ok(None);
    }
    reader.mark_visit(va)?;
    let bones_ptr = reader.read_u64_at(VirtualPtr(va + 0x20))?;
    let inv_ptr = reader.read_u64_at(VirtualPtr(va + 0x28))?;
    let local_ptr = reader.read_u64_at(VirtualPtr(va + 0x30))?;
    let parents_ptr = reader.read_u64_at(VirtualPtr(va + 0x38))?;
    let bones_count = reader.read_u16_at(VirtualPtr(va + 0x5E))? as usize;
    if bones_count == 0 || bones_count > 512 {
        diagnostics.push(format!("skeleton bones_count={bones_count} skipped"));
        return Ok(None);
    }
    if bones_ptr == 0 {
        diagnostics.push("skeleton BonesPointer null".into());
        return Ok(None);
    }

    let mut skel_diag = Vec::new();

    // BonesPointer addresses a 16-byte header then contiguous Bone[80].
    let bones_base = bones_ptr + 0x10;
    let mut bones = Vec::with_capacity(bones_count);
    for i in 0..bones_count {
        let bva = bones_base + (i as u64) * 80;
        bones.push(parse_bone(reader, bva, &mut skel_diag)?);
    }

    let parent_indices = if parents_ptr != 0 {
        let raw = reader.read_bytes_at(VirtualPtr(parents_ptr), bones_count * 2)?;
        raw.chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect()
    } else {
        bones.iter().map(|b| b.parent_index).collect()
    };

    let mut local_transforms = read_mat4_array(reader, local_ptr, bones_count);
    let mut transform_unk = Vec::with_capacity(local_transforms.len());
    for m in &mut local_transforms {
        transform_unk.push(COLUMN4.map(|i| m[i]));
        make_affine(m);
    }

    let mut inverse_binds = read_mat4_array(reader, inv_ptr, bones_count);
    let mut nonzero_inv_column = 0usize;
    for m in &mut inverse_binds {
        // CodeWalker's writer stores Column4 = 0; it only restores M44 on load.
        if m[3] != 0.0 || m[7] != 0.0 || m[11] != 0.0 {
            nonzero_inv_column += 1;
        }
        make_affine(m);
    }
    if nonzero_inv_column > 0 {
        skel_diag.push(format!(
            "{nonzero_inv_column} inverse bind(s) had non-zero M14/M24/M34; cleared to keep matrices affine"
        ));
    }

    diagnostics.push(format!("skeleton bones={bones_count}"));
    diagnostics.extend(skel_diag.iter().cloned());
    Ok(Some(ParsedSkeleton {
        bones,
        parent_indices,
        local_transforms,
        inverse_binds,
        transform_unk,
        diagnostics: skel_diag,
    }))
}

fn make_affine(m: &mut [f32; 16]) {
    m[3] = 0.0;
    m[7] = 0.0;
    m[11] = 0.0;
    m[15] = 1.0;
}

fn parse_bone(
    reader: &mut ResourceReader,
    va: u64,
    diagnostics: &mut Vec<String>,
) -> Result<ParsedBone> {
    let raw = reader.read_bytes_at(VirtualPtr(va), 80)?;
    let f = |o: usize| f32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
    let rotation = [f(0), f(4), f(8), f(12)];
    let translation = [f(16), f(20), f(24)];
    let scale = [f(32), f(36), f(40)];
    let next_sibling = i16::from_le_bytes([raw[48], raw[49]]);
    let parent_index = i16::from_le_bytes([raw[50], raw[51]]);
    let name_ptr = u64::from_le_bytes(raw[56..64].try_into().unwrap());
    let flags = u16::from_le_bytes([raw[64], raw[65]]);
    let index = i16::from_le_bytes([raw[66], raw[67]]);
    let tag = u16::from_le_bytes([raw[68], raw[69]]);
    let index2 = i16::from_le_bytes([raw[70], raw[71]]);
    if index2 != index {
        diagnostics.push(format!(
            "bone @{va:#x}: Index2={index2} differs from Index={index} (CodeWalker reports always equal)"
        ));
    }
    let name = if name_ptr != 0 {
        match reader.string_at(VirtualPtr(name_ptr), 128) {
            Ok(s) => s,
            Err(e) => {
                diagnostics.push(format!("bone name @{name_ptr:#x}: {e}"));
                String::new()
            }
        }
    } else {
        String::new()
    };
    Ok(ParsedBone {
        name,
        rotation,
        translation,
        scale,
        parent_index,
        next_sibling,
        flags,
        index,
        tag,
    })
}

fn read_mat4_array(reader: &mut ResourceReader, va: u64, count: usize) -> Vec<[f32; 16]> {
    if va == 0 || count == 0 {
        return Vec::new();
    }
    let Ok(raw) = reader.read_bytes_at(VirtualPtr(va), count * 64) else {
        return Vec::new();
    };
    raw.chunks_exact(64)
        .map(|chunk| {
            let mut m = [0f32; 16];
            for (i, slot) in m.iter_mut().enumerate() {
                *slot = f32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
            }
            m
        })
        .collect()
}
