// The archive refuses to open up without its attorney.
use openrage_core::Error as CoreError;

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error(transparent)]
    Core(#[from] CoreError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("archive is encrypted ({encryption:?}); OpenRage v0.1 reads unencrypted/OPEN RPFs only")]
    Encrypted { encryption: crate::Encryption },

    #[error("entry not found: {0}")]
    NotFound(String),

    #[error("entry is a directory, not a file: {0}")]
    IsDirectory(String),

    #[error("entry is a file, not a directory: {0}")]
    IsFile(String),

    #[error("invalid archive: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, ArchiveError>;
