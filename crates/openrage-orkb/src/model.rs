// Even a rumor has to fill out the form.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Subsystem,
    Format,
    Structure,
    Field,
    Enum,
    Pointer,
    Behavior,
    Native,
    Compatibility,
    Evidence,
    Dependency,
    Experiment,
    Unknown,
    TestResult,
    Impl,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImplStatus {
    Research,
    Draft,
    Implemented,
    Tested,
    Blocked,
    Deprecated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Unverified,
    Low,
    Medium,
    High,
    Corroborated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeRecord {
    pub id: String,
    pub kind: RecordKind,
    pub title: String,
    pub summary: String,
    pub status: ImplStatus,
    pub confidence: Confidence,
    #[serde(default)]
    pub subsystem: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub compatibility: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub implements: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub spec_path: Option<String>,
    #[serde(default)]
    pub impl_paths: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub limitations: Vec<String>,
    #[serde(default)]
    pub updated: Option<String>,
    /// Filled when loaded from disk.
    #[serde(skip)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSource {
    pub id: String,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    pub retrieved: String,
    #[serde(default)]
    pub http_status: Option<i32>,
    pub license: String,
    #[serde(default)]
    pub redistribution: Option<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub line_ranges: Vec<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub limitations: Vec<String>,
    #[serde(default)]
    pub derived_from: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(skip)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub confidence: String,
    pub snippet: String,
}
