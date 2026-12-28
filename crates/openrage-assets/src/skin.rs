// Bad weights put an alarming amount of elbow in the forehead.
//! Skin streams (`BlendWeights` / `BlendIndices`) — ORKB `fmt.skin-streams.gta5`.
//!
//! Evidence used for this layout (see the ORKB record for the full list):
//! - CodeWalker `VertexType.cs`: GTAV1 declaration carries `BlendWeights` and
//!   `BlendIndices` as 4-byte components (`UByte4`).
//! - CodeWalker `Drawable.cs` `DrawableGeometry`: bone palette pointer @0x68,
//!   count `Count1` @0x72.
//! - Independent readers (primase-gta skin pass, Sollumz vertex builder,
//!   blancodagoat clothing notes) agree that each vertex's four weights are
//!   unsigned bytes summing to 255 and that indices select a palette slot.
//!
//! Anything that does not match this contract is **rejected**, never silently
//! repaired.

use crate::error::{AssetError, Result};
use crate::vertex::{VertexComponentType, VertexDeclaration, VertexSemantic};

/// Required sum of the four integer influence weights of every vertex.
pub const SKIN_WEIGHT_SUM: u32 = 255;

/// Raw skin streams for one geometry: four influences per vertex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinStreams {
    /// Palette slot per influence (`BlendIndices`). Index into the geometry's bone palette.
    pub indices: Vec<[u8; 4]>,
    /// Integer weight per influence (`BlendWeights`). Each vertex sums to 255.
    pub weights: Vec<[u8; 4]>,
}

impl SkinStreams {
    pub fn vertex_count(&self) -> usize {
        self.indices.len()
    }
}

/// Decode skin streams from an interleaved vertex buffer.
///
/// Returns `Ok(None)` when the declaration has no skin semantics. Returns `Err`
/// when only one stream is present, when a component is not `UByte4`, or when any
/// vertex's weights do not sum to 255.
pub fn decode_skin_streams(
    decl: &VertexDeclaration,
    vertex_data: &[u8],
    vertex_count: u32,
) -> Result<Option<SkinStreams>> {
    let weights_c = decl
        .components
        .iter()
        .find(|c| matches!(c.semantic, VertexSemantic::BlendWeights));
    let indices_c = decl
        .components
        .iter()
        .find(|c| matches!(c.semantic, VertexSemantic::BlendIndices));

    let (weights_c, indices_c) = match (weights_c, indices_c) {
        (None, None) => return Ok(None),
        (Some(w), Some(i)) => (w, i),
        _ => {
            return Err(AssetError::Message(
                "skin declaration has only one of BlendWeights/BlendIndices".into(),
            ))
        }
    };
    for c in [weights_c, indices_c] {
        if c.component_type != VertexComponentType::UByte4 {
            return Err(AssetError::Message(format!(
                "skin stream {} uses {:?}; only UByte4 is supported",
                c.semantic.as_str(),
                c.component_type
            )));
        }
    }

    let stride = decl.stride as usize;
    let count = vertex_count as usize;
    let need = count
        .checked_mul(stride)
        .ok_or_else(|| AssetError::Message("skin buffer size overflow".into()))?;
    if vertex_data.len() < need {
        return Err(AssetError::Message(format!(
            "skin buffer short: have {} need {need}",
            vertex_data.len()
        )));
    }

    let mut indices = Vec::with_capacity(count);
    let mut weights = Vec::with_capacity(count);
    for v in 0..count {
        let base = v * stride;
        let w_off = base + usize::from(weights_c.offset);
        let i_off = base + usize::from(indices_c.offset);
        let w: [u8; 4] = vertex_data[w_off..w_off + 4].try_into().unwrap();
        let i: [u8; 4] = vertex_data[i_off..i_off + 4].try_into().unwrap();
        let sum: u32 = w.iter().map(|&b| u32::from(b)).sum();
        if sum != SKIN_WEIGHT_SUM {
            return Err(AssetError::Message(format!(
                "vertex {v} blend weights sum to {sum}, expected {SKIN_WEIGHT_SUM}"
            )));
        }
        weights.push(w);
        indices.push(i);
    }
    Ok(Some(SkinStreams { indices, weights }))
}

/// Check that every non-zero influence references a valid palette slot.
///
/// Zero-weight influences are padding and may carry any index (they cannot
/// affect the blend).
pub fn check_palette(streams: &SkinStreams, palette: &[u16]) -> Result<()> {
    for (v, (idx, w)) in streams.indices.iter().zip(&streams.weights).enumerate() {
        for k in 0..4 {
            if w[k] != 0 && usize::from(idx[k]) >= palette.len() {
                return Err(AssetError::Message(format!(
                    "vertex {v} influence {k} selects palette slot {} but palette has {} entries",
                    idx[k],
                    palette.len()
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vertex::VertexDeclaration;

    /// Position (Float3, offset 0) + BlendWeights (UByte4, offset 12) + BlendIndices (UByte4, offset 16).
    /// flags = bits 0,1,2 = 0b111; types nibbles: 6 (Float3), 8 (UByte4), 8 (UByte4). Stride 20.
    fn skin_decl() -> VertexDeclaration {
        let mut raw = [0u8; 16];
        raw[0..4].copy_from_slice(&7u32.to_le_bytes());
        raw[4..6].copy_from_slice(&20u16.to_le_bytes());
        let types: u64 = 0x6 | (0x8 << 4) | (0x8 << 8);
        raw[8..16].copy_from_slice(&types.to_le_bytes());
        VertexDeclaration::parse(&raw).expect("skin declaration")
    }

    fn vertex_bytes(pos: [f32; 3], w: [u8; 4], i: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in pos {
            out.extend_from_slice(&p.to_le_bytes());
        }
        out.extend_from_slice(&w);
        out.extend_from_slice(&i);
        out
    }

    #[test]
    fn decodes_two_influence_vertex() {
        let decl = skin_decl();
        let mut data = vertex_bytes([0.0; 3], [128, 127, 0, 0], [0, 1, 0, 0]);
        data.extend(vertex_bytes([1.0; 3], [255, 0, 0, 0], [1, 0, 0, 0]));
        let s = decode_skin_streams(&decl, &data, 2).unwrap().unwrap();
        assert_eq!(s.weights[0], [128, 127, 0, 0]);
        assert_eq!(s.indices[0], [0, 1, 0, 0]);
        assert_eq!(s.indices[1], [1, 0, 0, 0]);
    }

    #[test]
    fn rejects_weights_not_summing_to_255() {
        let decl = skin_decl();
        let data = vertex_bytes([0.0; 3], [100, 100, 0, 0], [0, 1, 0, 0]);
        let err = decode_skin_streams(&decl, &data, 1).unwrap_err();
        assert!(err.to_string().contains("sum to 200"), "{err}");
    }

    #[test]
    fn palette_check_ignores_zero_weight_padding() {
        let s = SkinStreams {
            indices: vec![[0, 9, 0, 0]],
            weights: vec![[255, 0, 0, 0]],
        };
        check_palette(&s, &[0]).expect("padding index is ignored");
        let s2 = SkinStreams {
            indices: vec![[0, 9, 0, 0]],
            weights: vec![[128, 127, 0, 0]],
        };
        assert!(check_palette(&s2, &[0]).is_err());
    }

    #[test]
    fn no_skin_semantics_returns_none() {
        let decl = VertexDeclaration::pnct();
        let data = vec![0u8; 36];
        assert!(decode_skin_streams(&decl, &data, 1).unwrap().is_none());
    }
}
