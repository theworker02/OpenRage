// Count the entries before opening the crypt.
//! RPF7 reader — GTA V / RDR2-era package format.

use crate::error::{ArchiveError, Result};
use openrage_core::BinaryReader;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// RPF7 magic: `RPF7` little-endian.
pub const RPF7_MAGIC: u32 = 0x5250_4637;

/// Sentinel in entry slot 1 that marks a directory node.
const DIRECTORY_IDENT: u32 = 0x7FFF_FF00;

/// File data offsets are stored as 512-byte page indices.
const PAGE_SIZE: u64 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    None,
    /// Already decrypted by a tool; table stored in the clear.
    Open,
    /// Retail NG/AES (or other) — not handled in Phase 1.
    Other(u32),
}

impl Encryption {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::None,
            // "OPEN" as LE uint — used by community tools after decryption.
            0x4E45_504F => Self::Open,
            other => Self::Other(other),
        }
    }

    pub fn to_u32(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Open => 0x4E45_504F,
            Self::Other(v) => v,
        }
    }

    pub fn is_readable(self) -> bool {
        matches!(self, Self::None | Self::Open)
    }
}

#[derive(Debug, Clone)]
pub struct RpfHeader {
    pub magic: u32,
    pub entry_count: u32,
    pub names_length: u32,
    pub encryption: Encryption,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Directory {
        child_index: u32,
        child_count: u32,
    },
    File {
        /// Byte offset of payload inside the archive file.
        offset: u64,
        /// Size on disk (may be compressed resource size).
        size: u32,
        /// Uncompressed / virtual size field from the entry.
        uncompressed_size: u32,
    },
}

#[derive(Debug, Clone)]
pub struct RpfEntry {
    pub name: String,
    pub name_offset: u32,
    pub kind: EntryKind,
}

/// Memory-backed RPF7 archive.
#[derive(Debug)]
pub struct RpfArchive {
    path: Option<PathBuf>,
    data: Vec<u8>,
    header: RpfHeader,
    entries: Vec<RpfEntry>,
}

impl RpfArchive {
    pub fn header(&self) -> &RpfHeader {
        &self.header
    }

    pub fn entries(&self) -> &[RpfEntry] {
        &self.entries
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Open an RPF from a filesystem path (reads whole file into memory for Phase 1).
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let mut file = File::open(path)?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        let mut archive = Self::parse(data)?;
        archive.path = Some(path.to_path_buf());
        Ok(archive)
    }

    /// Parse an in-memory RPF7 buffer.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < 16 {
            return Err(ArchiveError::Invalid(
                "buffer shorter than RPF7 header".into(),
            ));
        }

        let mut r = BinaryReader::new(&data);
        let magic = r.read_u32()?;
        if magic != RPF7_MAGIC {
            return Err(ArchiveError::Core(openrage_core::Error::InvalidMagic {
                expected: RPF7_MAGIC,
                found: magic,
            }));
        }
        let entry_count = r.read_u32()?;
        let names_length = r.read_u32()?;
        let encryption_raw = r.read_u32()?;
        let encryption = Encryption::from_u32(encryption_raw);

        if !encryption.is_readable() {
            return Err(ArchiveError::Encrypted { encryption });
        }

        let header = RpfHeader {
            magic,
            entry_count,
            names_length,
            encryption,
        };

        let entries_bytes = entry_count as usize * 16;
        let names_bytes = names_length as usize;
        let table_end = 16usize
            .checked_add(entries_bytes)
            .and_then(|v| v.checked_add(names_bytes))
            .ok_or_else(|| ArchiveError::Invalid("table size overflow".into()))?;

        if data.len() < table_end {
            return Err(ArchiveError::Invalid(format!(
                "archive truncated: need {table_end} header/table bytes, have {}",
                data.len()
            )));
        }

        let names_base = 16 + entries_bytes;
        let mut entries = Vec::with_capacity(entry_count as usize);

        for i in 0..entry_count as usize {
            let off = 16 + i * 16;
            let mut er = BinaryReader::new(&data[off..off + 16]);
            let name_offset = er.read_u32()?;
            let field1 = er.read_u32()?;
            let field2 = er.read_u32()?;
            let field3 = er.read_u32()?;

            let name = read_name(&data[names_base..names_base + names_bytes], name_offset)?;

            let kind = if field1 == DIRECTORY_IDENT {
                EntryKind::Directory {
                    child_index: field2,
                    child_count: field3,
                }
            } else {
                // File: size in field1 (low 28 bits used by tooling; keep full for now),
                // page index in field2, uncompressed in field3.
                let size = field1 & 0x0FFF_FFFF;
                let offset = u64::from(field2) * PAGE_SIZE;
                EntryKind::File {
                    offset,
                    size,
                    uncompressed_size: field3,
                }
            };

            entries.push(RpfEntry {
                name,
                name_offset,
                kind,
            });
        }

        tracing::debug!(
            entries = entries.len(),
            names_length,
            ?encryption,
            "parsed RPF7"
        );

        Ok(Self {
            path: None,
            data,
            header,
            entries,
        })
    }

    /// Find an entry by exact path using `/` separators (case-sensitive as stored).
    pub fn find(&self, path: &str) -> Option<&RpfEntry> {
        let path = path.trim_matches('/');
        if path.is_empty() {
            return self.entries.first();
        }
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        self.find_parts(&parts)
    }

    fn find_parts(&self, parts: &[&str]) -> Option<&RpfEntry> {
        if self.entries.is_empty() {
            return None;
        }
        // Root is entry 0 (directory).
        let mut current = 0usize;
        for (depth, part) in parts.iter().enumerate() {
            let EntryKind::Directory {
                child_index,
                child_count,
            } = self.entries.get(current)?.kind
            else {
                return None;
            };
            let start = child_index as usize;
            let end = start + child_count as usize;
            let child = self.entries[start..end.min(self.entries.len())]
                .iter()
                .enumerate()
                .find(|(_, e)| e.name.eq_ignore_ascii_case(part))
                .map(|(i, _)| start + i)?;
            if depth + 1 == parts.len() {
                return self.entries.get(child);
            }
            current = child;
        }
        self.entries.get(current)
    }

    /// List immediate children of a directory path (`""` = root).
    pub fn list(&self, dir_path: &str) -> Result<Vec<&RpfEntry>> {
        let entry = if dir_path.trim_matches('/').is_empty() {
            self.entries
                .first()
                .ok_or_else(|| ArchiveError::Invalid("empty archive".into()))?
        } else {
            self.find(dir_path)
                .ok_or_else(|| ArchiveError::NotFound(dir_path.to_string()))?
        };

        match entry.kind {
            EntryKind::Directory {
                child_index,
                child_count,
            } => {
                let start = child_index as usize;
                let end = (start + child_count as usize).min(self.entries.len());
                Ok(self.entries[start..end].iter().collect())
            }
            EntryKind::File { .. } => Err(ArchiveError::IsFile(dir_path.to_string())),
        }
    }

    /// Recursively walk all file entries, yielding full path strings.
    pub fn walk_files(&self) -> Vec<(String, &RpfEntry)> {
        let mut out = Vec::new();
        if self.entries.is_empty() {
            return out;
        }
        self.walk_dir(0, String::new(), &mut out);
        out
    }

    fn walk_dir<'a>(
        &'a self,
        index: usize,
        prefix: String,
        out: &mut Vec<(String, &'a RpfEntry)>,
    ) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        match entry.kind {
            EntryKind::Directory {
                child_index,
                child_count,
            } => {
                let start = child_index as usize;
                let end = (start + child_count as usize).min(self.entries.len());
                for i in start..end {
                    let child = &self.entries[i];
                    let path = if prefix.is_empty() {
                        child.name.clone()
                    } else {
                        format!("{prefix}/{}", child.name)
                    };
                    match child.kind {
                        EntryKind::Directory { .. } => self.walk_dir(i, path, out),
                        EntryKind::File { .. } => out.push((path, child)),
                    }
                }
            }
            EntryKind::File { .. } => {
                out.push((prefix, entry));
            }
        }
    }

    /// Return a slice of raw file bytes for a file entry.
    pub fn file_bytes(&self, entry: &RpfEntry) -> Result<&[u8]> {
        match entry.kind {
            EntryKind::Directory { .. } => Err(ArchiveError::IsDirectory(entry.name.clone())),
            EntryKind::File { offset, size, .. } => {
                let start = offset as usize;
                let end = start
                    .checked_add(size as usize)
                    .ok_or_else(|| ArchiveError::Invalid("file range overflow".into()))?;
                if end > self.data.len() {
                    return Err(ArchiveError::Invalid(format!(
                        "file {} points past end of archive ({end} > {})",
                        entry.name,
                        self.data.len()
                    )));
                }
                Ok(&self.data[start..end])
            }
        }
    }

    /// Extract a single file by path into `dest`.
    pub fn extract_file(&self, path: &str, dest: impl AsRef<Path>) -> Result<u64> {
        let entry = self
            .find(path)
            .ok_or_else(|| ArchiveError::NotFound(path.to_string()))?;
        let bytes = self.file_bytes(entry)?;
        if let Some(parent) = dest.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dest.as_ref(), bytes)?;
        Ok(bytes.len() as u64)
    }

    /// Read only the header from a path without loading the full archive.
    pub fn peek_header(path: impl AsRef<Path>) -> Result<RpfHeader> {
        let mut file = File::open(path)?;
        let mut buf = [0u8; 16];
        file.read_exact(&mut buf)?;
        let mut r = BinaryReader::new(&buf);
        let magic = r.read_u32()?;
        if magic != RPF7_MAGIC {
            return Err(ArchiveError::Core(openrage_core::Error::InvalidMagic {
                expected: RPF7_MAGIC,
                found: magic,
            }));
        }
        Ok(RpfHeader {
            magic,
            entry_count: r.read_u32()?,
            names_length: r.read_u32()?,
            encryption: Encryption::from_u32(r.read_u32()?),
        })
    }

    /// Validate that seeking to a file's payload works (sanity check for tooling).
    pub fn probe_file_readable(&self, entry: &RpfEntry) -> Result<()> {
        let _ = self.file_bytes(entry)?;
        Ok(())
    }
}

fn read_name(names: &[u8], name_offset: u32) -> Result<String> {
    let off = name_offset as usize;
    if off >= names.len() {
        return Err(ArchiveError::Invalid(format!(
            "name offset {name_offset} out of range ({})",
            names.len()
        )));
    }
    let end = names[off..]
        .iter()
        .position(|&b| b == 0)
        .map(|i| off + i)
        .unwrap_or(names.len());
    let s = std::str::from_utf8(&names[off..end])
        .map_err(|e| ArchiveError::Invalid(format!("name utf-8 error: {e}")))?;
    Ok(s.to_string())
}

/// Build a flat (root-only) NONE/OPEN RPF7 with the given files.
///
/// Used for synthetic fixtures and tests. Does **not** encrypt; `encryption`
/// must be [`Encryption::None`] or [`Encryption::Open`].
pub fn build_flat_archive(
    files: &[(&str, &[u8])],
    encryption: Encryption,
) -> Result<Vec<u8>> {
    if !encryption.is_readable() {
        return Err(ArchiveError::Invalid(
            "build_flat_archive only writes NONE/OPEN archives".into(),
        ));
    }
    for (name, _) in files {
        if name.is_empty() || name.contains('/') || name.contains('\\') {
            return Err(ArchiveError::Invalid(format!(
                "flat archive file name must be a single path segment: {name:?}"
            )));
        }
    }

    // names: empty root name at 0, then each file name NUL-terminated
    let mut names: Vec<u8> = vec![0];
    let mut name_offsets = Vec::with_capacity(files.len());
    for (name, _) in files {
        name_offsets.push(names.len() as u32);
        names.extend_from_slice(name.as_bytes());
        names.push(0);
    }

    let entry_count = 1 + files.len() as u32;
    let names_len = names.len() as u32;
    let table_end = 16 + entry_count as usize * 16 + names.len();
    let first_page = ((table_end + (PAGE_SIZE as usize) - 1) / PAGE_SIZE as usize) as u32;

    let mut page = first_page;
    let mut file_pages = Vec::with_capacity(files.len());
    for (_, payload) in files {
        file_pages.push(page);
        // Empty payloads still reserve one page for a stable offset.
        let span = payload.len().div_ceil(PAGE_SIZE as usize).max(1) as u32;
        page += span;
    }
    let mut data_len = page as usize * PAGE_SIZE as usize;
    if let Some(((_, last), &last_page)) = files.last().zip(file_pages.last()) {
        data_len = data_len.max(last_page as usize * PAGE_SIZE as usize + last.len());
    }
    let mut data = vec![0u8; data_len];

    data[0..4].copy_from_slice(&RPF7_MAGIC.to_le_bytes());
    data[4..8].copy_from_slice(&entry_count.to_le_bytes());
    data[8..12].copy_from_slice(&names_len.to_le_bytes());
    data[12..16].copy_from_slice(&encryption.to_u32().to_le_bytes());

    // entry 0: root directory
    let e0 = 16;
    data[e0..e0 + 4].copy_from_slice(&0u32.to_le_bytes());
    data[e0 + 4..e0 + 8].copy_from_slice(&DIRECTORY_IDENT.to_le_bytes());
    data[e0 + 8..e0 + 12].copy_from_slice(&1u32.to_le_bytes());
    data[e0 + 12..e0 + 16].copy_from_slice(&(files.len() as u32).to_le_bytes());

    for (i, ((_name, payload), &name_off)) in files.iter().zip(name_offsets.iter()).enumerate() {
        let e = 16 + (1 + i) * 16;
        let page_index = file_pages[i];
        data[e..e + 4].copy_from_slice(&name_off.to_le_bytes());
        data[e + 4..e + 8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        data[e + 8..e + 12].copy_from_slice(&page_index.to_le_bytes());
        data[e + 12..e + 16].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        let at = page_index as usize * PAGE_SIZE as usize;
        data[at..at + payload.len()].copy_from_slice(payload);
    }

    let names_at = 16 + entry_count as usize * 16;
    data[names_at..names_at + names.len()].copy_from_slice(&names);
    Ok(data)
}

/// Build a minimal unencrypted RPF7 for unit tests.
#[cfg(test)]
pub mod testutil {
    use super::*;

    pub fn make_simple_rpf() -> Vec<u8> {
        build_flat_archive(&[("hello.txt", b"hi\n")], Encryption::None).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testutil::make_simple_rpf;

    #[test]
    fn parses_simple_archive() {
        let arch = RpfArchive::parse(make_simple_rpf()).unwrap();
        assert_eq!(arch.header.entry_count, 2);
        assert!(arch.header.encryption.is_readable());
        let files = arch.walk_files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "hello.txt");
        let bytes = arch.file_bytes(files[0].1).unwrap();
        assert_eq!(bytes, b"hi\n");
    }

    #[test]
    fn find_is_case_insensitive() {
        let arch = RpfArchive::parse(make_simple_rpf()).unwrap();
        assert!(arch.find("HELLO.TXT").is_some());
    }

    #[test]
    fn rejects_bad_magic() {
        let err = RpfArchive::parse(vec![0; 32]).unwrap_err();
        assert!(matches!(err, ArchiveError::Core(_)));
    }

    #[test]
    fn build_open_archive_roundtrip() {
        let a = b"crate-bytes";
        let b = b"heads-bytes";
        let raw = build_flat_archive(
            &[("or_prop_crate.ydr", a), ("or_ped_heads.ydd", b)],
            Encryption::Open,
        )
        .unwrap();
        let arch = RpfArchive::parse(raw).unwrap();
        assert_eq!(arch.header.encryption, Encryption::Open);
        assert_eq!(arch.file_bytes(arch.find("or_prop_crate.ydr").unwrap()).unwrap(), a);
        assert_eq!(arch.file_bytes(arch.find("or_ped_heads.ydd").unwrap()).unwrap(), b);
    }

    #[test]
    fn rejects_encrypted_other() {
        let mut raw = build_flat_archive(&[("x.bin", b"1")], Encryption::None).unwrap();
        raw[12..16].copy_from_slice(&0x0FFFFFF9u32.to_le_bytes()); // typical NG id shape
        let err = RpfArchive::parse(raw).unwrap_err();
        assert!(matches!(
            err,
            ArchiveError::Encrypted {
                encryption: Encryption::Other(_)
            }
        ));
    }
}
