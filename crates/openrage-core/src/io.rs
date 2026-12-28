// Read past the end and the next file becomes an unwilling organ donor.
//! Little-endian binary cursor over in-memory buffers.

use crate::error::{Error, Result};
use byteorder::{ByteOrder, LittleEndian};

/// Cursor that reads little-endian values from a borrowed byte slice.
#[derive(Debug, Clone)]
pub struct BinaryReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BinaryReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn seek(&mut self, pos: usize) -> Result<()> {
        if pos > self.data.len() {
            return Err(Error::UnexpectedEof {
                needed: pos,
                available: self.data.len(),
            });
        }
        self.pos = pos;
        Ok(())
    }

    pub fn skip(&mut self, n: usize) -> Result<()> {
        self.seek(self.pos.saturating_add(n))
    }

    fn need(&self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| Error::Message("offset overflow".into()))?;
        if end > self.data.len() {
            return Err(Error::UnexpectedEof {
                needed: n,
                available: self.remaining(),
            });
        }
        Ok(&self.data[self.pos..end])
    }

    pub fn read_exact(&mut self, n: usize) -> Result<&'a [u8]> {
        let slice = self.need(n)?;
        self.pos += n;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8> {
        Ok(self.read_exact(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16> {
        Ok(LittleEndian::read_u16(self.read_exact(2)?))
    }

    pub fn read_u32(&mut self) -> Result<u32> {
        Ok(LittleEndian::read_u32(self.read_exact(4)?))
    }

    pub fn read_i32(&mut self) -> Result<i32> {
        Ok(LittleEndian::read_i32(self.read_exact(4)?))
    }

    pub fn read_u64(&mut self) -> Result<u64> {
        Ok(LittleEndian::read_u64(self.read_exact(8)?))
    }

    pub fn read_f32(&mut self) -> Result<f32> {
        Ok(LittleEndian::read_f32(self.read_exact(4)?))
    }

    pub fn expect_magic(&mut self, expected: u32) -> Result<()> {
        let found = self.read_u32()?;
        if found != expected {
            return Err(Error::InvalidMagic { expected, found });
        }
        Ok(())
    }

    /// Read a NUL-terminated ASCII/UTF-8-ish string from the current position.
    pub fn read_cstr(&mut self) -> Result<&'a str> {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != 0 {
            self.pos += 1;
        }
        if self.pos >= self.data.len() {
            return Err(Error::Message("unterminated C string".into()));
        }
        let s = std::str::from_utf8(&self.data[start..self.pos])
            .map_err(|e| Error::Message(format!("invalid utf-8 in name: {e}")))?;
        self.pos += 1; // skip NUL
        Ok(s)
    }

    /// Read a NUL-terminated string starting at an absolute offset (does not move cursor).
    pub fn cstr_at(&self, offset: usize) -> Result<&'a str> {
        if offset >= self.data.len() {
            return Err(Error::UnexpectedEof {
                needed: offset + 1,
                available: self.data.len(),
            });
        }
        let end = self.data[offset..]
            .iter()
            .position(|&b| b == 0)
            .map(|i| offset + i)
            .ok_or_else(|| Error::Message("unterminated C string".into()))?;
        std::str::from_utf8(&self.data[offset..end])
            .map_err(|e| Error::Message(format!("invalid utf-8 in name: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_le_primitives() {
        let mut r = BinaryReader::new(&[0x78, 0x56, 0x34, 0x12, 0x02, 0x00]);
        assert_eq!(r.read_u32().unwrap(), 0x1234_5678);
        assert_eq!(r.read_u16().unwrap(), 2);
    }
}
