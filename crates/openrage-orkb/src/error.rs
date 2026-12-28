// A missing citation is a cold case with a very short suspect list.
#[derive(Debug, thiserror::Error)]
pub enum OrkbError {
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("validation failed with {0} issue(s)")]
    Validation(usize),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, OrkbError>;
