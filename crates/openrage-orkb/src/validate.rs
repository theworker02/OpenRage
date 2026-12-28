// The footnotes have been called in for questioning.
use crate::model::{Confidence, ImplStatus, KnowledgeRecord};
use crate::store::KnowledgeStore;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct ValidationIssue {
    pub severity: &'static str,
    pub code: String,
    pub message: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ValidationReport {
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn validate_store(store: &KnowledgeStore) -> ValidationReport {
    let mut report = ValidationReport::default();

    // Duplicate IDs already rejected at load; check cross-refs.
    for rec in store.records.values() {
        validate_record(store, rec, &mut report);
    }
    for src in store.sources.values() {
        for d in &src.derived_from {
            if !store.sources.contains_key(d) {
                report.errors.push(ValidationIssue {
                    severity: "error",
                    code: "missing_derived_from".into(),
                    message: format!("source {} derived_from missing {d}", src.id),
                    id: Some(src.id.clone()),
                });
            }
        }
        if src.http_status.is_some_and(|s| s != 200) {
            report.warnings.push(ValidationIssue {
                severity: "warning",
                code: "source_http".into(),
                message: format!("source {} http_status {:?}", src.id, src.http_status),
                id: Some(src.id.clone()),
            });
        }
    }

    detect_cycles(store, &mut report);
    report
}

fn validate_record(store: &KnowledgeStore, rec: &KnowledgeRecord, report: &mut ValidationReport) {
    if !rec.id.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        report.errors.push(issue(
            "error",
            "bad_id",
            format!("id must start with lowercase: {}", rec.id),
            &rec.id,
        ));
    }

    if rec.sources.is_empty() && !matches!(rec.kind, crate::model::RecordKind::Unknown) {
        report.errors.push(issue(
            "error",
            "missing_sources",
            format!("{} has no sources", rec.id),
            &rec.id,
        ));
    }
    for s in &rec.sources {
        if !store.sources.contains_key(s) {
            report.errors.push(issue(
                "error",
                "missing_source_ref",
                format!("{} references missing source {s}", rec.id),
                &rec.id,
            ));
        }
    }
    for d in &rec.depends_on {
        if !store.records.contains_key(d) {
            report.errors.push(issue(
                "error",
                "missing_dependency",
                format!("{} depends_on missing {d}", rec.id),
                &rec.id,
            ));
        }
    }
    for p in &rec.impl_paths {
        let full = store.root.parent().unwrap_or(Path::new(".")).join(p);
        // Paths are relative to repo root (parent of orkb/).
        let repo = store.root.parent().unwrap_or(&store.root);
        let candidate = repo.join(p);
        if !candidate.exists() && !Path::new(p).exists() && !full.exists() {
            report.warnings.push(issue(
                "warning",
                "broken_impl_link",
                format!("{} impl_path missing: {p}", rec.id),
                &rec.id,
            ));
        }
    }
    if let Some(spec) = &rec.spec_path {
        let repo = store.root.parent().unwrap_or(&store.root);
        if !repo.join(spec).exists() {
            report.warnings.push(issue(
                "warning",
                "broken_spec_link",
                format!("{} spec_path missing: {spec}", rec.id),
                &rec.id,
            ));
        }
    }

    // Confidence vs status: implementation must not inflate research confidence.
    if matches!(rec.status, ImplStatus::Implemented | ImplStatus::Tested)
        && matches!(rec.confidence, Confidence::Unverified)
    {
        report.warnings.push(issue(
            "warning",
            "confidence_status",
            format!(
                "{} is {:?} but confidence unverified — code ≠ verified research",
                rec.id, rec.status
            ),
            &rec.id,
        ));
    }

    if matches!(rec.confidence, Confidence::Corroborated) && rec.sources.len() < 2 {
        report.errors.push(issue(
            "error",
            "unsupported_confidence",
            format!("{} claims corroborated with <2 sources", rec.id),
            &rec.id,
        ));
    }

    // Derived-source clustering: if all sources derive from one lineage, warn.
    if rec.sources.len() >= 2 {
        let mut roots = HashSet::new();
        for s in &rec.sources {
            if let Some(src) = store.sources.get(s) {
                if src.derived_from.is_empty() {
                    roots.insert(s.clone());
                } else {
                    for d in &src.derived_from {
                        roots.insert(d.clone());
                    }
                }
            }
        }
        if roots.len() == 1 && rec.sources.len() > 1 {
            report.warnings.push(issue(
                "warning",
                "derivative_cluster",
                format!(
                    "{} sources may share lineage {:?} — not independent corroboration",
                    rec.id, roots
                ),
                &rec.id,
            ));
        }
    }
}

fn detect_cycles(store: &KnowledgeStore, report: &mut ValidationReport) {
    let mut visiting = HashSet::new();
    let mut visited = HashSet::new();
    for id in store.records.keys() {
        if !visited.contains(id) {
            dfs(store, id, &mut visiting, &mut visited, report, &mut Vec::new());
        }
    }
}

fn dfs(
    store: &KnowledgeStore,
    id: &str,
    visiting: &mut HashSet<String>,
    visited: &mut HashSet<String>,
    report: &mut ValidationReport,
    stack: &mut Vec<String>,
) {
    if visiting.contains(id) {
        report.errors.push(issue(
            "error",
            "circular_dependency",
            format!("cycle involving {id} stack={stack:?}"),
            id,
        ));
        return;
    }
    if visited.contains(id) {
        return;
    }
    visiting.insert(id.to_string());
    stack.push(id.to_string());
    if let Some(rec) = store.records.get(id) {
        for d in &rec.depends_on {
            dfs(store, d, visiting, visited, report, stack);
        }
    }
    stack.pop();
    visiting.remove(id);
    visited.insert(id.to_string());
}

fn issue(severity: &'static str, code: &str, message: String, id: &str) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        message,
        id: Some(id.into()),
    }
}

#[allow(dead_code)]
fn _unused_map() -> HashMap<String, usize> {
    HashMap::new()
}
