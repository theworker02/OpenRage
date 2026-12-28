// Check the toe tag before performing the autopsy.
use crate::error::{ResourceError, Result};
use crate::pages::page_size_from_flags;
use openrage_core::BinaryReader;

pub const RSC7_MAGIC: u32 = 0x5253_4337;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceVersion(pub u32);

#[derive(Debug, Clone)]
pub struct ResourceHeader {
    pub magic: u32,
    pub version: ResourceVersion,
    pub system_flags: u32,
    pub graphics_flags: u32,
    pub system_size: usize,
    pub graphics_size: usize,
}

#[derive(Debug, Clone)]
pub struct ResourceFile {
    pub header: ResourceHeader,
    pub system: Vec<u8>,
    pub graphics: Vec<u8>,
    /// Bytes after header before segments (usually empty) — retained for diagnostics.
    pub raw_payload_len: usize,
}

impl ResourceFile {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 16 {
            return Err(ResourceError::Truncated(format!(
                "need 16 header bytes, have {}",
                data.len()
            )));
        }
        let mut r = BinaryReader::new(data);
        let magic = r.read_u32()?;
        if magic != RSC7_MAGIC {
            return Err(ResourceError::Core(openrage_core::Error::InvalidMagic {
                expected: RSC7_MAGIC,
                found: magic,
            }));
        }
        let version = ResourceVersion(r.read_u32()?);
        let system_flags = r.read_u32()?;
        let graphics_flags = r.read_u32()?;
        let system_size = page_size_from_flags(system_flags);
        let graphics_size = page_size_from_flags(graphics_flags);

        let need = 16usize
            .saturating_add(system_size)
            .saturating_add(graphics_size);
        if data.len() < need {
            // Some on-disk resources are packed tighter than flag sizes; take remaining.
            tracing::debug!(
                declared = need,
                actual = data.len(),
                "RSC payload shorter than declared page sizes; using remaining bytes"
            );
        }
        let payload = &data[16..];
        let (system, graphics) = if payload.len() >= system_size + graphics_size {
            let sys = payload[..system_size].to_vec();
            let gfx = payload[system_size..system_size + graphics_size].to_vec();
            (sys, gfx)
        } else if payload.len() >= system_size {
            let sys = payload[..system_size].to_vec();
            let gfx = payload[system_size..].to_vec();
            (sys, gfx)
        } else {
            (payload.to_vec(), Vec::new())
        };

        Ok(Self {
            header: ResourceHeader {
                magic,
                version,
                system_flags,
                graphics_flags,
                system_size,
                graphics_size,
            },
            system,
            graphics,
            raw_payload_len: payload.len(),
        })
    }

    pub fn is_rsc7(data: &[u8]) -> bool {
        data.len() >= 4 && u32::from_le_bytes([data[0], data[1], data[2], data[3]]) == RSC7_MAGIC
    }

    /// Build a minimal RSC7 buffer for fixtures (ORKB-backed test data).
    pub fn build(version: u32, system: &[u8], graphics: &[u8]) -> Result<Vec<u8>> {
        use crate::pages::flags_for_size;
        let sys_flags = flags_for_size(system.len()).ok_or_else(|| {
            ResourceError::Message(format!("cannot encode system size {}", system.len()))
        })?;
        let gfx_flags = flags_for_size(graphics.len()).ok_or_else(|| {
            ResourceError::Message(format!("cannot encode graphics size {}", graphics.len()))
        })?;
        // Pad segments to declared sizes.
        let sys_size = page_size_from_flags(sys_flags);
        let gfx_size = page_size_from_flags(gfx_flags);
        let mut out = Vec::with_capacity(16 + sys_size + gfx_size);
        out.extend_from_slice(&RSC7_MAGIC.to_le_bytes());
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&sys_flags.to_le_bytes());
        out.extend_from_slice(&gfx_flags.to_le_bytes());
        out.extend_from_slice(system);
        out.resize(16 + sys_size, 0);
        out.extend_from_slice(graphics);
        out.resize(16 + sys_size + gfx_size, 0);
        Ok(out)
    }
}

/// Back-compat alias used by older callers.
pub use ResourceFile as ResourceFileProbe;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_and_parse() {
        let sys = vec![1u8, 2, 3, 4];
        let gfx = vec![9u8, 8];
        // Pad inputs to encodable sizes
        let mut sys = sys;
        sys.resize(0x2000, 0);
        let mut gfx = gfx;
        gfx.resize(0x2000, 0);
        let buf = ResourceFile::build(165, &sys, &gfx).unwrap();
        let parsed = ResourceFile::parse(&buf).unwrap();
        assert_eq!(parsed.header.version.0, 165);
        assert_eq!(parsed.system.len(), 0x2000);
        assert_eq!(parsed.graphics.len(), 0x2000);
        assert_eq!(&parsed.system[..4], &[1, 2, 3, 4]);
    }
}
