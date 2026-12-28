// The filing cabinet has survived more reorganizations than the city.
use crate::error::{OrkbError, Result};
use crate::model::{KnowledgeRecord, ResearchSource};
use crate::validate::{validate_store, ValidationReport};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Default)]
pub struct KnowledgeStore {
    pub root: PathBuf,
    pub records: BTreeMap<String, KnowledgeRecord>,
    pub sources: BTreeMap<String, ResearchSource>,
}

impl KnowledgeStore {
    pub fn load(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        let mut store = Self {
            root: root.clone(),
            records: BTreeMap::new(),
            sources: BTreeMap::new(),
        };

        let records_dir = root.join("records");
        if records_dir.is_dir() {
            for entry in WalkDir::new(&records_dir).into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("yaml") {
                    continue;
                }
                let text = fs::read_to_string(path)?;
                // Treat YAML as data only — never execute.
                let mut rec: KnowledgeRecord = serde_yaml::from_str(&text)?;
                rec.path = Some(path.display().to_string());
                if store.records.insert(rec.id.clone(), rec).is_some() {
                    return Err(OrkbError::Message(format!(
                        "duplicate record id in {}",
                        path.display()
                    )));
                }
            }
        }

        let sources_dir = root.join("sources");
        if sources_dir.is_dir() {
            for entry in WalkDir::new(&sources_dir).into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("yaml") {
                    continue;
                }
                let text = fs::read_to_string(path)?;
                let mut src: ResearchSource = serde_yaml::from_str(&text)?;
                src.path = Some(path.display().to_string());
                if store.sources.insert(src.id.clone(), src).is_some() {
                    return Err(OrkbError::Message(format!(
                        "duplicate source id in {}",
                        path.display()
                    )));
                }
            }
        }

        Ok(store)
    }

    pub fn validate(&self) -> ValidationReport {
        validate_store(self)
    }

    pub fn get(&self, id: &str) -> Option<&KnowledgeRecord> {
        self.records.get(id)
    }

    pub fn get_source(&self, id: &str) -> Option<&ResearchSource> {
        self.sources.get(id)
    }

    pub fn unknowns(&self) -> Vec<&KnowledgeRecord> {
        self.records
            .values()
            .filter(|r| matches!(r.kind, crate::model::RecordKind::Unknown))
            .collect()
    }

    pub fn dependencies(&self, id: &str) -> Result<Vec<&KnowledgeRecord>> {
        let rec = self
            .get(id)
            .ok_or_else(|| OrkbError::Message(format!("unknown id {id}")))?;
        Ok(rec
            .depends_on
            .iter()
            .filter_map(|d| self.records.get(d))
            .collect())
    }

    pub fn coverage(&self) -> serde_json::Value {
        let mut by_status: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_confidence: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_format: BTreeMap<String, usize> = BTreeMap::new();
        for r in self.records.values() {
            *by_status.entry(format!("{:?}", r.status)).or_default() += 1;
            *by_confidence
                .entry(format!("{:?}", r.confidence))
                .or_default() += 1;
            if let Some(f) = &r.format {
                *by_format.entry(f.clone()).or_default() += 1;
            }
        }
        serde_json::json!({
            "records": self.records.len(),
            "sources": self.sources.len(),
            "by_status": by_status,
            "by_confidence": by_confidence,
            "by_format": by_format,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_workspace_orkb() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../orkb");
        let store = KnowledgeStore::load(&root).expect("load orkb");
        assert!(store.records.contains_key("fmt.rsc7.header"));
        assert!(store.sources.contains_key("src.codewalker"));
        let report = store.validate();
        assert!(
            report.errors.is_empty(),
            "validation errors: {:?}",
            report.errors
        );
    }
}
