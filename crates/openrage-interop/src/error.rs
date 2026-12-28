// Customs has detained your mesh for carrying undeclared baggage.
#[derive(Debug, thiserror::Error)]
pub enum InteropError {
    #[error(transparent)]
    Asset(#[from] openrage_assets::AssetError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, InteropError>;
