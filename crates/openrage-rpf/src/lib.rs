// Lost and found for files last seen inside other files.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Clean-room RPF (Resource Package File) archive support.
//!
//! Layout follows publicly documented RPF7 structures used by community tools
//! such as OpenIV and CodeWalker. Encrypted retail archives are detected but
//! not decrypted here — supply a pre-decrypted/OPEN archive, or a future
//! key-provider module.
//!
//! Synthetic NONE/OPEN archives can be built with [`build_flat_archive`] for
//! fixtures and tests (no retail encryption).

#![forbid(unsafe_code)]

mod error;
mod rpf7;

pub use error::{ArchiveError, Result};
pub use rpf7::{
    build_flat_archive, Encryption, EntryKind, RpfArchive, RpfEntry, RpfHeader,
};
