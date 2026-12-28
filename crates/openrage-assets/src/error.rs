// The asset died of natural causes according to the exporter.
#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error(transparent)]
    Resource(#[from] openrage_rsc::ResourceError),
    #[error(transparent)]
    Core(#[from] openrage_core::Error),
    #[error("unsupported vertex encoding: {0}")]
    UnsupportedVertex(String),
    #[error("unsupported texture format: {0}")]
    UnsupportedTexture(String),
    #[error("invalid texture: {0}")]
    InvalidTexture(String),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, AssetError>;
