// Archive of things we know and things we have politely asked to stop pretending.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! OpenRAGE Knowledge Base (ORKB).
//!
//! Markdown/YAML in `orkb/` are authoritative. SQLite FTS5 indexes are derived.

#![forbid(unsafe_code)]

pub mod error;
pub mod evidence;
pub mod index;
pub mod model;
pub mod store;
pub mod validate;

pub use error::{OrkbError, Result};
pub use index::KnowledgeIndex;
pub use model::{KnowledgeRecord, ResearchSource};
pub use store::KnowledgeStore;
pub use validate::{ValidationIssue, ValidationReport};
