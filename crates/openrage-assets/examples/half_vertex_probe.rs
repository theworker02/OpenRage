// Half precision, full autopsy.
//! Binary adapter for tests/half_vertices.py. Read a declaration followed by
//! one bounded, interleaved vertex stream. Write decoded UV and tangent lanes.
use openrage_assets::vertex::{VertexDeclaration, decode_mesh};
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = io::stdin().lock();
    let mut header = [0; 16];
    input.read_exact(&mut header)?;
    let decl = VertexDeclaration::parse(&header)?;
    let stride = usize::from(decl.stride);
    if stride != 24 {
        return Err("expected a 24-byte position, UV and tangent record".into());
    }
    let limit = 65536 * stride;
    let mut bytes = Vec::new();
    input.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > limit || bytes.len() % stride != 0 {
        return Err("expected 1..=65536 complete vertices".into());
    }
    let mesh = decode_mesh(
        "binary16",
        &decl,
        &bytes,
        (bytes.len() / stride) as u32,
        &[],
    )?;
    let mut output = io::BufWriter::new(io::stdout().lock());
    for v in mesh.vertices {
        for lane in v.uv.into_iter().chain(v.tangent) {
            output.write_all(&lane.to_le_bytes())?;
        }
    }
    output.flush()?;
    Ok(())
}
