// If the handshake fails, check for a pulse on both ends.
//! Protocol-level checks for ORKB search used by MCP tools.

use openrage_orkb::{KnowledgeIndex, KnowledgeStore};
use std::path::PathBuf;

#[test]
fn search_returns_structured_hits() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../orkb");
    let store = KnowledgeStore::load(&root).unwrap();
    let mut idx = KnowledgeIndex::open_memory().unwrap();
    idx.rebuild(&store).unwrap();
    let hits = idx.search("pointer", 5, None, None, None, None).unwrap();
    assert!(hits.iter().any(|h| h.id.contains("virtual-pointers") || h.id.contains("rsc7")));
}
