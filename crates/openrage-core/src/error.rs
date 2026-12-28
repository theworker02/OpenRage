// Every disaster deserves a forwarding address.
use std::io;

/// Crate-wide error type for OpenRage core utilities.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("unexpected end of data (needed {needed} bytes, had {available})")]
    UnexpectedEof { needed: usize, available: usize },

    #[error("invalid magic: expected {expected:#010x}, found {found:#010x}")]
    InvalidMagic { expected: u32, found: u32 },

    #[error("unsupported version {0}")]
    UnsupportedVersion(u32),

    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, Error>;
