// Three blogs quoting one guy is still one guy.
//! Evidence enforcement — the stricter gate behind `rage-research evidence-check`.
//!
//! `validate_store` reports structural problems. This module enforces the repository
//! rules in `AGENTS.md` as **errors**:
//!
//! - implemented/tested records need existing `impl_paths`, an existing `spec_path`,
//!   and at least one stated limitation;
//! - `tested` needs at least one implementation file that contains a `#[test]`;
//! - implementation files may not contain `todo!(` or `unimplemented!(` (no placeholders);
//! - `high` and `corroborated` confidence need at least two distinct lineage roots
//!   (derivative sources do not count as independent corroboration);
//! - `unknown` records cannot be implemented or tested;
//! - summaries and titles may not make unsupported compatibility claims.
//!
//! The checks read files relative to the repository root (the parent of `orkb/`).

use crate::model::{Confidence, ImplStatus, KnowledgeRecord, RecordKind};
use crate::store::KnowledgeStore;
use crate::validate::{ValidationIssue, ValidationReport};
use std::collections::HashSet;
use std::path::Path;

/// Phrases that claim engine or retail parity. Matched case-insensitively in titles and summaries.
pub const FORBIDDEN_CLAIM_PHRASES: &[&str] = &[
    "retail-compatible",
    "fully compatible",
    "rockstar-identical",
    "matches retail output",
    "bit-identical to the retail",
    "compatibility verified",
];

/// Run the evidence gate over the whole store.
pub fn enforce(store: &KnowledgeStore) -> ValidationReport {
    let mut report = ValidationReport::default();
    let repo = store.root.parent().unwrap_or(Path::new("."));

    let mut ids: Vec<&String> = store.records.keys().collect();
    ids.sort();
    for id in ids {
        let rec = &store.records[id];
        check_record(store, repo, rec, &mut report);
    }
    for doc in STATUS_DOCS {
        if let Ok(text) = std::fs::read_to_string(repo.join(doc)) {
            check_doc_statuses(store, doc, &text, &mut report);
        }
    }
    report
}

/// Docs whose `` `record.id` (status) `` mentions must match ORKB.
pub const STATUS_DOCS: &[&str] = &["research/specifications/FORMATS.md"];

/// Every `` `id` (status) `` in `text` must name an existing record with that status.
pub fn check_doc_statuses(store: &KnowledgeStore, doc: &str, text: &str, report: &mut ValidationReport) {
    for (id, status) in doc_status_mentions(text) {
        match store.records.get(&id) {
            None => push(report, "doc_unknown_record", &id, format!("{doc} cites `{id}`, which is not an ORKB record")),
            Some(rec) => {
                let actual = status_str(&rec.status);
                if actual != status {
                    push(report, "doc_status_drift", &id, format!(
                        "{doc} says `{id}` is {status}; ORKB says {actual}"
                    ));
                }
            }
        }
    }
}

fn status_str(s: &ImplStatus) -> &'static str {
    match s {
        ImplStatus::Research => "research",
        ImplStatus::Draft => "draft",
        ImplStatus::Implemented => "implemented",
        ImplStatus::Tested => "tested",
        ImplStatus::Blocked => "blocked",
        ImplStatus::Deprecated => "deprecated",
    }
}

/// Extract `` `id` (status) `` pairs where status is an ORKB status word.
pub fn doc_status_mentions(text: &str) -> Vec<(String, String)> {
    const STATUSES: &[&str] = &["research", "draft", "implemented", "tested", "blocked", "deprecated"];
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else { break };
        let id = &after[..end];
        let tail = &after[end + 1..];
        if id.contains('.') && !id.contains(' ') {
            if let Some(inner) = tail.strip_prefix(" (") {
                if let Some(close) = inner.find(')') {
                    let word = &inner[..close];
                    if STATUSES.contains(&word) {
                        out.push((id.to_string(), word.to_string()));
                    }
                }
            }
        }
        rest = tail;
    }
    out
}

fn check_record(
    store: &KnowledgeStore,
    repo: &Path,
    rec: &KnowledgeRecord,
    report: &mut ValidationReport,
) {
    let implemented = matches!(rec.status, ImplStatus::Implemented | ImplStatus::Tested);

    // Unknowns cannot be implemented.
    if matches!(rec.kind, RecordKind::Unknown) && implemented {
        push(report, "unknown_implemented", &rec.id, format!(
            "{} is kind=unknown but status={:?}; unknowns stay research/draft until resolved",
            rec.id, rec.status
        ));
    }

    // Implementation-backed records need files, spec, and stated limitations.
    if implemented {
        if rec.impl_paths.is_empty() {
            push(report, "impl_missing", &rec.id, format!("{} is {:?} but has no impl_paths", rec.id, rec.status));
        }
        match &rec.spec_path {
            None => push(report, "spec_missing", &rec.id, format!("{} is {:?} but has no spec_path", rec.id, rec.status)),
            Some(spec) if !repo.join(spec).exists() => push(
                report,
                "spec_missing_on_disk",
                &rec.id,
                format!("{} spec_path does not exist: {spec}", rec.id),
            ),
            _ => {}
        }
        if rec.limitations.is_empty() {
            push(report, "limitations_missing", &rec.id, format!(
                "{} is {:?} but lists no limitations; record what is not covered",
                rec.id, rec.status
            ));
        }
    }

    // Every impl path must exist and must not contain placeholders.
    let mut any_test = false;
    for p in &rec.impl_paths {
        let full = repo.join(p);
        if !full.exists() {
            push(report, "impl_missing_on_disk", &rec.id, format!("{} impl_path does not exist: {p}", rec.id));
            continue;
        }
        let text = match std::fs::read_to_string(&full) {
            Ok(t) => t,
            Err(_) => continue, // directories and binary files are skipped
        };
        if text.contains("#[test]") {
            any_test = true;
        }
        if implemented {
            for needle in ["todo!(", "unimplemented!("] {
                if text.contains(needle) {
                    push(report, "placeholder_in_impl", &rec.id, format!(
                        "{} impl {p} contains placeholder `{needle}`",
                        rec.id
                    ));
                }
            }
        }
    }
    if matches!(rec.status, ImplStatus::Tested) && !any_test {
        push(report, "tested_without_tests", &rec.id, format!(
            "{} is tested but no impl file contains #[test]",
            rec.id
        ));
    }

    // Confidence must be backed by distinct lineage, not by code.
    let roots = lineage_roots(store, rec);
    match rec.confidence {
        Confidence::High | Confidence::Corroborated if roots.len() < 2 => push(
            report,
            "unsupported_confidence",
            &rec.id,
            format!(
                "{} claims {:?} with {} distinct lineage root(s) {:?}; needs 2+",
                rec.id,
                rec.confidence,
                roots.len(),
                roots
            ),
        ),
        _ => {}
    }

    // Unsupported parity claims.
    let haystack = format!("{} {}", rec.title, rec.summary).to_lowercase();
    for phrase in FORBIDDEN_CLAIM_PHRASES {
        if haystack.contains(phrase) {
            push(report, "forbidden_claim", &rec.id, format!(
                "{} title/summary contains unsupported claim `{phrase}`",
                rec.id
            ));
        }
    }

    if rec.updated.is_none() {
        report.warnings.push(issue("warning", "updated_missing", &rec.id, format!("{} has no updated date", rec.id)));
    }
}

/// Distinct lineage roots across a record's sources. A source with `derived_from` is
/// attributed to its parents, so two sources from one lineage count once.
pub fn lineage_roots(store: &KnowledgeStore, rec: &KnowledgeRecord) -> HashSet<String> {
    let mut roots = HashSet::new();
    for s in &rec.sources {
        match store.sources.get(s) {
            Some(src) if !src.derived_from.is_empty() => {
                for d in &src.derived_from {
                    roots.insert(d.clone());
                }
            }
            Some(_) => {
                roots.insert(s.clone());
            }
            None => {}
        }
    }
    roots
}

fn push(report: &mut ValidationReport, code: &str, id: &str, message: String) {
    report.errors.push(issue("error", code, id, message));
}

fn issue(severity: &'static str, code: &str, id: &str, message: String) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.to_string(),
        message,
        id: Some(id.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extracts_only_status_words_after_dotted_ids() {
        let text = "| `fmt.yft.legacy.gta5` (implemented) | `openrage-assets` (crate) | `x.y` (high) |";
        assert_eq!(
            doc_status_mentions(text),
            vec![("fmt.yft.legacy.gta5".to_string(), "implemented".to_string())]
        );
    }

    #[test]
    fn workspace_store_and_docs_pass_the_gate() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../orkb");
        let store = KnowledgeStore::load(&root).expect("load orkb");
        let report = enforce(&store);
        assert!(report.errors.is_empty(), "evidence errors: {:#?}", report.errors);
    }

    #[test]
    fn drifted_doc_status_is_an_error() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../orkb");
        let store = KnowledgeStore::load(&root).expect("load orkb");
        let mut report = ValidationReport::default();
        check_doc_statuses(&store, "test.md", "`fmt.rpf7` (draft) `fmt.nope.x` (draft)", &mut report);
        let codes: Vec<_> = report.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, vec!["doc_status_drift", "doc_unknown_record"]);
    }
}
