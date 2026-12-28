// All roads lead to a mount point, including the ones marked private.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Virtual filesystem — mount RPF packages and loose directories under one path space.

#![forbid(unsafe_code)]

use openrage_rpf::{EntryKind, RpfArchive};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum VfsError {
    #[error(transparent)]
    Rpf(#[from] openrage_rpf::ArchiveError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("mount point already used: {0}")]
    MountExists(String),
}

pub type Result<T> = std::result::Result<T, VfsError>;

#[derive(Debug)]
enum Mount {
    Archive(RpfArchive),
    Loose(PathBuf),
}

/// Layered VFS with named mount prefixes (`dlc_name:`, `platform:`, …).
#[derive(Debug, Default)]
pub struct VirtualFs {
    mounts: BTreeMap<String, Mount>,
}

impl VirtualFs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mount_rpf(&mut self, name: impl Into<String>, path: impl AsRef<Path>) -> Result<()> {
        let name = name.into();
        if self.mounts.contains_key(&name) {
            return Err(VfsError::MountExists(name));
        }
        let archive = RpfArchive::open(path)?;
        tracing::info!(%name, entries = archive.entries().len(), "mounted RPF");
        self.mounts.insert(name, Mount::Archive(archive));
        Ok(())
    }

    pub fn mount_loose(&mut self, name: impl Into<String>, root: impl AsRef<Path>) -> Result<()> {
        let name = name.into();
        if self.mounts.contains_key(&name) {
            return Err(VfsError::MountExists(name));
        }
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(VfsError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("loose root missing: {}", root.display()),
            )));
        }
        self.mounts.insert(name, Mount::Loose(root));
        Ok(())
    }

    pub fn mount_names(&self) -> impl Iterator<Item = &str> {
        self.mounts.keys().map(|s| s.as_str())
    }

    /// Resolve `mount:path/inside` or search all mounts for `path`.
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        if let Some((mount, rest)) = path.split_once(':') {
            return self.read_from(mount, rest);
        }
        for name in self.mounts.keys() {
            if let Ok(bytes) = self.read_from(name, path) {
                return Ok(bytes);
            }
        }
        Err(VfsError::NotFound(path.to_string()))
    }

    fn read_from(&self, mount: &str, path: &str) -> Result<Vec<u8>> {
        let path = path.trim_start_matches('/');
        match self.mounts.get(mount) {
            None => Err(VfsError::NotFound(format!("{mount}:{path}"))),
            Some(Mount::Loose(root)) => {
                let full = root.join(path);
                Ok(std::fs::read(full)?)
            }
            Some(Mount::Archive(arch)) => {
                let entry = arch
                    .find(path)
                    .ok_or_else(|| VfsError::NotFound(format!("{mount}:{path}")))?;
                if matches!(entry.kind, EntryKind::Directory { .. }) {
                    return Err(VfsError::NotFound(format!("{mount}:{path} (directory)")));
                }
                Ok(arch.file_bytes(entry)?.to_vec())
            }
        }
    }

    pub fn list_archive_files(&self, mount: &str) -> Result<Vec<String>> {
        match self.mounts.get(mount) {
            Some(Mount::Archive(arch)) => Ok(arch.walk_files().into_iter().map(|(p, _)| p).collect()),
            Some(Mount::Loose(_)) => Err(VfsError::NotFound(
                "list_archive_files is for RPF mounts".into(),
            )),
            None => Err(VfsError::NotFound(mount.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_rpf::{build_flat_archive, Encryption};

    #[test]
    fn mount_open_rpf_and_read() {
        let raw = build_flat_archive(
            &[("or_prop_crate.ydr", b"crate"), ("or_ped_heads.ydd", b"heads")],
            Encryption::Open,
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack.rpf");
        std::fs::write(&path, &raw).unwrap();

        let mut vfs = VirtualFs::new();
        vfs.mount_rpf("pack", &path).unwrap();
        assert_eq!(vfs.read("or_prop_crate.ydr").unwrap(), b"crate");
        assert_eq!(vfs.read("or_ped_heads.ydd").unwrap(), b"heads");
        let listed = vfs.list_archive_files("pack").unwrap();
        assert_eq!(listed.len(), 2);
    }
}
