// The resource was pronounced unreadable at the scene.
use openrage_core::Error as CoreError;

#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("invalid virtual pointer {0:#018x}")]
    InvalidPointer(u64),
    #[error("out of bounds read at {ptr:#018x} need {need} have {have}")]
    OutOfBounds { ptr: u64, need: usize, have: usize },
    #[error("allocation limit exceeded ({0})")]
    AllocLimit(usize),
    #[error("block visit cycle or revisit storm at {0:#018x}")]
    Cycle(u64),
    #[error("truncated resource: {0}")]
    Truncated(String),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, ResourceError>;
