// A pointer is a lead, not a search warrant.
//! Virtual resource reader — ORKB `fmt.rsc7.virtual-pointers`, `beh.rsc.block-pool`.

use crate::error::{ResourceError, Result};
use crate::header::ResourceFile;
use std::collections::HashSet;

pub const SYSTEM_BASE: u64 = 0x5000_0000;
pub const GRAPHICS_BASE: u64 = 0x6000_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    System,
    Graphics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualPtr(pub u64);

impl VirtualPtr {
    pub fn is_null(self) -> bool {
        self.0 == 0
    }

    pub fn segment(self) -> Result<Segment> {
        if self.0 == 0 {
            return Err(ResourceError::InvalidPointer(0));
        }
        if self.0 & SYSTEM_BASE == SYSTEM_BASE {
            Ok(Segment::System)
        } else if self.0 & GRAPHICS_BASE == GRAPHICS_BASE {
            Ok(Segment::Graphics)
        } else {
            Err(ResourceError::InvalidPointer(self.0))
        }
    }

    pub fn offset(self) -> Result<usize> {
        match self.segment()? {
            Segment::System => Ok((self.0 & !SYSTEM_BASE) as usize),
            Segment::Graphics => Ok((self.0 & !GRAPHICS_BASE) as usize),
        }
    }

    pub fn system(offset: usize) -> Self {
        Self(SYSTEM_BASE | offset as u64)
    }

    pub fn graphics(offset: usize) -> Self {
        Self(GRAPHICS_BASE | offset as u64)
    }
}

pub struct ResourceReader {
    system: Vec<u8>,
    graphics: Vec<u8>,
    pub position: u64,
    visited: HashSet<u64>,
    pub max_alloc: usize,
    bytes_read: usize,
}

impl ResourceReader {
    pub fn from_file(file: &ResourceFile) -> Self {
        Self {
            system: file.system.clone(),
            graphics: file.graphics.clone(),
            position: SYSTEM_BASE,
            visited: HashSet::new(),
            max_alloc: 64 * 1024 * 1024,
            bytes_read: 0,
        }
    }

    pub fn from_segments(system: Vec<u8>, graphics: Vec<u8>) -> Self {
        Self {
            system,
            graphics,
            position: SYSTEM_BASE,
            visited: HashSet::new(),
            max_alloc: 64 * 1024 * 1024,
            bytes_read: 0,
        }
    }

    pub fn mark_visit(&mut self, ptr: u64) -> Result<()> {
        if !self.visited.insert(ptr) {
            return Err(ResourceError::Cycle(ptr));
        }
        if self.visited.len() > 100_000 {
            return Err(ResourceError::AllocLimit(self.visited.len()));
        }
        Ok(())
    }

    pub fn read_bytes_at(&mut self, ptr: VirtualPtr, len: usize) -> Result<Vec<u8>> {
        if ptr.is_null() || len == 0 {
            return Ok(Vec::new());
        }
        self.bytes_read = self.bytes_read.saturating_add(len);
        if self.bytes_read > self.max_alloc {
            return Err(ResourceError::AllocLimit(self.bytes_read));
        }
        let seg = ptr.segment()?;
        let off = ptr.offset()?;
        let data = match seg {
            Segment::System => &self.system,
            Segment::Graphics => &self.graphics,
        };
        let end = off.checked_add(len).ok_or(ResourceError::InvalidPointer(ptr.0))?;
        if end > data.len() {
            return Err(ResourceError::OutOfBounds {
                ptr: ptr.0,
                need: len,
                have: data.len().saturating_sub(off),
            });
        }
        Ok(data[off..end].to_vec())
    }

    pub fn read_u16_at(&mut self, ptr: VirtualPtr) -> Result<u16> {
        let b = self.read_bytes_at(ptr, 2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u32_at(&mut self, ptr: VirtualPtr) -> Result<u32> {
        let b = self.read_bytes_at(ptr, 4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u64_at(&mut self, ptr: VirtualPtr) -> Result<u64> {
        let b = self.read_bytes_at(ptr, 8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_f32_at(&mut self, ptr: VirtualPtr) -> Result<f32> {
        Ok(f32::from_bits(self.read_u32_at(ptr)?))
    }

    /// `ResourcePointerList64` header — ORKB `fmt.rsc.pointer-list64`.
    pub fn read_pointer_list_header(&mut self, ptr: VirtualPtr) -> Result<PointerListHeader> {
        self.mark_visit(ptr.0)?;
        let entries = self.read_u64_at(ptr)?;
        let count = self.read_u16_at(VirtualPtr(ptr.0 + 8))?;
        let capacity = self.read_u16_at(VirtualPtr(ptr.0 + 10))?;
        Ok(PointerListHeader {
            entries_pointer: VirtualPtr(entries),
            count,
            capacity,
        })
    }

    pub fn read_u64_list(&mut self, ptr: VirtualPtr, count: usize) -> Result<Vec<u64>> {
        if count == 0 || ptr.is_null() {
            return Ok(Vec::new());
        }
        let bytes = self.read_bytes_at(ptr, count * 8)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(8) {
            out.push(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        Ok(out)
    }

    pub fn read_u16_list(&mut self, ptr: VirtualPtr, count: usize) -> Result<Vec<u16>> {
        if count == 0 || ptr.is_null() {
            return Ok(Vec::new());
        }
        let bytes = self.read_bytes_at(ptr, count * 2)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(2) {
            out.push(u16::from_le_bytes(chunk.try_into().unwrap()));
        }
        Ok(out)
    }

    pub fn read_u32_list(&mut self, ptr: VirtualPtr, count: usize) -> Result<Vec<u32>> {
        if count == 0 || ptr.is_null() {
            return Ok(Vec::new());
        }
        let bytes = self.read_bytes_at(ptr, count * 4)?;
        let mut out = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(4) {
            out.push(u32::from_le_bytes(chunk.try_into().unwrap()));
        }
        Ok(out)
    }

    /// NUL-terminated C string at a virtual pointer (system or graphics).
    pub fn string_at(&mut self, ptr: VirtualPtr, max: usize) -> Result<String> {
        if ptr.is_null() {
            return Ok(String::new());
        }
        let max = max.min(4096);
        let bytes = self.read_bytes_at(ptr, max)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
    }

    pub fn system_len(&self) -> usize {
        self.system.len()
    }

    pub fn graphics_len(&self) -> usize {
        self.graphics.len()
    }
}

/// 16-byte `ResourcePointerList64` header (CodeWalker / public format refs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerListHeader {
    pub entries_pointer: VirtualPtr,
    pub count: u16,
    pub capacity: u16,
}

impl PointerListHeader {
    pub fn entry_count(self) -> usize {
        if self.count == 0 {
            self.capacity as usize
        } else {
            self.count as usize
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_bases() {
        let p = VirtualPtr::system(0x100);
        assert_eq!(p.offset().unwrap(), 0x100);
        assert!(matches!(p.segment().unwrap(), Segment::System));
        let g = VirtualPtr::graphics(0x20);
        assert_eq!(g.offset().unwrap(), 0x20);
    }

    #[test]
    fn bounds_and_cycle() {
        let mut r = ResourceReader::from_segments(vec![1, 2, 3, 4], vec![]);
        assert!(r
            .read_bytes_at(VirtualPtr::system(0), 4)
            .unwrap()
            .len()
            == 4);
        assert!(r.read_bytes_at(VirtualPtr::system(2), 4).is_err());
        r.mark_visit(1).unwrap();
        assert!(r.mark_visit(1).is_err());
    }
}
