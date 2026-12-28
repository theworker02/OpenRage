// Find the needle before the haystack gets a sequel.
use crate::error::Result;
use crate::model::SearchHit;
use crate::store::KnowledgeStore;
use rusqlite::{params, Connection};
use std::path::Path;

/// Deterministic SQLite FTS5 index rebuilt from YAML records.
pub struct KnowledgeIndex {
    conn: Connection,
}

impl KnowledgeIndex {
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let idx = Self { conn };
        idx.init_schema()?;
        Ok(idx)
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        let idx = Self { conn };
        idx.init_schema()?;
        Ok(idx)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS meta (
              key TEXT PRIMARY KEY,
              value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS records (
              id TEXT PRIMARY KEY,
              kind TEXT NOT NULL,
              title TEXT NOT NULL,
              summary TEXT NOT NULL,
              status TEXT NOT NULL,
              confidence TEXT NOT NULL,
              subsystem TEXT,
              format TEXT,
              compatibility TEXT,
              sources TEXT,
              depends_on TEXT,
              body TEXT NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS records_fts USING fts5(
              id UNINDEXED,
              title,
              summary,
              body,
              tags,
              tokenize = 'unicode61'
            );
            "#,
        )?;
        Ok(())
    }

    pub fn rebuild(&mut self, store: &KnowledgeStore) -> Result<usize> {
        self.conn
            .execute_batch("DELETE FROM records_fts; DELETE FROM records; DELETE FROM meta;")?;
        let tx = self.conn.unchecked_transaction()?;
        let mut count = 0usize;
        for rec in store.records.values() {
            let body = format!(
                "{}\n{}\n{}\n{}",
                rec.summary,
                rec.notes.clone().unwrap_or_default(),
                rec.limitations.join(" "),
                rec.tags.join(" ")
            );
            tx.execute(
                "INSERT INTO records (id, kind, title, summary, status, confidence, subsystem, format, compatibility, sources, depends_on, body)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                params![
                    rec.id,
                    format!("{:?}", rec.kind),
                    rec.title,
                    rec.summary,
                    format!("{:?}", rec.status),
                    format!("{:?}", rec.confidence),
                    rec.subsystem,
                    rec.format,
                    rec.compatibility.join(","),
                    rec.sources.join(","),
                    rec.depends_on.join(","),
                    body,
                ],
            )?;
            tx.execute(
                "INSERT INTO records_fts (id, title, summary, body, tags) VALUES (?1,?2,?3,?4,?5)",
                params![
                    rec.id,
                    rec.title,
                    rec.summary,
                    body,
                    rec.tags.join(" ")
                ],
            )?;
            count += 1;
        }
        tx.execute(
            "INSERT INTO meta(key,value) VALUES ('record_count', ?1)",
            params![count.to_string()],
        )?;
        tx.commit()?;
        Ok(count)
    }

    pub fn search(
        &self,
        query: &str,
        limit: usize,
        subsystem: Option<&str>,
        format: Option<&str>,
        confidence: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<SearchHit>> {
        let limit = limit.min(200);
        let q = sanitize_fts(query);
        if q.is_empty() {
            return Ok(vec![]);
        }

        let mut sql = String::from(
            "SELECT r.id, r.title, r.kind, r.status, r.confidence,
                    snippet(records_fts, 2, '[', ']', '…', 14)
             FROM records_fts
             JOIN records r ON r.id = records_fts.id
             WHERE records_fts MATCH ?1",
        );
        let mut bind: Vec<String> = vec![q];
        let mut idx = 2;
        if let Some(s) = subsystem {
            sql.push_str(&format!(" AND r.subsystem = ?{idx}"));
            bind.push(s.to_string());
            idx += 1;
        }
        if let Some(f) = format {
            sql.push_str(&format!(" AND r.format = ?{idx}"));
            bind.push(f.to_string());
            idx += 1;
        }
        if let Some(c) = confidence {
            sql.push_str(&format!(" AND r.confidence = ?{idx}"));
            bind.push(c.to_string());
            idx += 1;
        }
        if let Some(st) = status {
            sql.push_str(&format!(" AND r.status = ?{idx}"));
            bind.push(st.to_string());
        }
        let _ = idx;
        sql.push_str(&format!(" LIMIT {limit}"));

        let mut stmt = self.conn.prepare(&sql)?;
        let param_items: Vec<&dyn rusqlite::types::ToSql> =
            bind.iter().map(|s| s as &dyn rusqlite::types::ToSql).collect();
        let hits = stmt
            .query_map(param_items.as_slice(), |row| {
                Ok(SearchHit {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    kind: row.get(2)?,
                    status: row.get(3)?,
                    confidence: row.get(4)?,
                    snippet: row.get::<_, String>(5).unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(hits)
    }
}

fn sanitize_fts(query: &str) -> String {
    query
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .filter(|t| {
            t.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
        })
        .map(|t| format!("\"{t}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::KnowledgeStore;
    use std::path::PathBuf;

    #[test]
    fn index_search_rsc() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../orkb");
        let store = KnowledgeStore::load(root).unwrap();
        let mut idx = KnowledgeIndex::open_memory().unwrap();
        idx.rebuild(&store).unwrap();
        let hits = idx.search("rsc7", 10, None, None, None, None).unwrap();
        assert!(!hits.is_empty(), "expected rsc7 hits");
        assert!(hits.iter().any(|h| h.id.contains("rsc7")));
    }
}
