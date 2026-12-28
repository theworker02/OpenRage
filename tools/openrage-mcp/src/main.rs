// The machine can ask questions. The archive can plead ignorance.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Read-only OpenRAGE MCP server (stdio, JSON-RPC newline framing).
//!
//! No arbitrary filesystem, shell, or network tools — ORKB queries only.
//! Treats knowledge YAML as untrusted data (never executed).

use anyhow::{Context, Result};
use clap::Parser;
use openrage_orkb::{KnowledgeIndex, KnowledgeStore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "openrage-mcp")]
struct Args {
    #[arg(long, default_value = "orkb")]
    orkb: PathBuf,
    #[arg(long, default_value = "orkb/.index.sqlite")]
    index: PathBuf,
}

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[serde(default)]
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    params: Option<Value>,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i32,
    message: String,
}

struct Server {
    store: KnowledgeStore,
    index: KnowledgeIndex,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();
    let args = Args::parse();
    let store = KnowledgeStore::load(&args.orkb)
        .with_context(|| format!("ORKB {}", args.orkb.display()))?;
    let mut index = if args.index.exists() {
        KnowledgeIndex::open(&args.index)?
    } else {
        let mut idx = KnowledgeIndex::open_memory()?;
        idx.rebuild(&store)?;
        idx
    };
    // Ensure fresh index content in memory copy for search consistency when file missing.
    if !args.index.exists() {
        index.rebuild(&store)?;
    }
    let mut server = Server { store, index };
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut stdout = std::io::stdout().lock();
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let req: RpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                let resp = RpcResponse {
                    jsonrpc: "2.0",
                    id: None,
                    result: None,
                    error: Some(RpcError {
                        code: -32700,
                        message: format!("parse error: {e}"),
                    }),
                };
                writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
                stdout.flush()?;
                continue;
            }
        };
        let resp = server.handle(req);
        writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
        stdout.flush()?;
    }
    Ok(())
}

impl Server {
    fn handle(&mut self, req: RpcRequest) -> RpcResponse {
        let id = req.id.clone();
        match req.method.as_str() {
            "initialize" => ok(
                id,
                json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "openrage-mcp", "version": env!("CARGO_PKG_VERSION") }
                }),
            ),
            "notifications/initialized" | "initialized" => ok(id, json!({})),
            "tools/list" => ok(id, json!({ "tools": tool_defs() })),
            "tools/call" => match self.call_tool(req.params.unwrap_or(json!({}))) {
                Ok(v) => ok(id, v),
                Err(e) => err(id, -32000, e),
            },
            "ping" => ok(id, json!({})),
            other => err(id, -32601, format!("method not found: {other}")),
        }
    }

    fn call_tool(&mut self, params: Value) -> Result<Value, String> {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing tool name".to_string())?;
        let args = params.get("arguments").cloned().unwrap_or(json!({}));
        // Bound string inputs.
        let bound = |key: &str, max: usize| -> Result<String, String> {
            let s = args
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.len() > max {
                return Err(format!("{key} too long"));
            }
            Ok(s)
        };

        let content = match name {
            "search_knowledge" => {
                let q = bound("query", 200)?;
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
                let hits = self
                    .index
                    .search(&q, limit.min(50), None, None, None, None)
                    .map_err(|e| e.to_string())?;
                json!({ "hits": hits })
            }
            "get_specification" | "get_resource_layout" => {
                let id = bound("id", 128)?;
                let rec = self
                    .store
                    .get(&id)
                    .ok_or_else(|| format!("unknown id {id}"))?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_source_evidence" => {
                let id = bound("id", 128)?;
                let src = self
                    .store
                    .get_source(&id)
                    .ok_or_else(|| format!("unknown source {id}"))?;
                serde_json::to_value(src).map_err(|e| e.to_string())?
            }
            "get_dependencies" => {
                let id = bound("id", 128)?;
                let deps = self.store.dependencies(&id).map_err(|e| e.to_string())?;
                json!({ "id": id, "depends_on": deps.iter().map(|d| &d.id).collect::<Vec<_>>() })
            }
            "get_implementation_status" => {
                let id = bound("id", 128)?;
                let rec = self
                    .store
                    .get(&id)
                    .ok_or_else(|| format!("unknown id {id}"))?;
                json!({
                    "id": rec.id,
                    "status": format!("{:?}", rec.status),
                    "confidence": format!("{:?}", rec.confidence),
                    "impl_paths": rec.impl_paths,
                    "note": "confidence is evidence-based; status is implementation — not interchangeable"
                })
            }
            "get_compatibility" => {
                let id = bound("id", 128)?;
                let rec = self
                    .store
                    .get(&id)
                    .ok_or_else(|| format!("unknown id {id}"))?;
                json!({ "id": rec.id, "compatibility": rec.compatibility, "limitations": rec.limitations })
            }
            "get_unknowns" => {
                let u: Vec<_> = self.store.unknowns().iter().map(|r| &r.id).collect();
                json!({ "unknowns": u })
            }
            "get_test_results" => {
                // Placeholder until test_result records are populated by CI.
                let tests: Vec<_> = self
                    .store
                    .records
                    .values()
                    .filter(|r| matches!(r.kind, openrage_orkb::model::RecordKind::TestResult))
                    .map(|r| &r.id)
                    .collect();
                json!({ "test_results": tests })
            }
            "get_implementation_plan" => {
                json!({
                    "phase": 4,
                    "focus": "character / animation / evidence",
                    "next": [
                        "YCD sequence compression research experiments",
                        "skinning weight stream specification",
                        "character viewer skeleton overlay",
                        "native contract records for ped/anim subset",
                        "Observer experiment definitions (no install required yet)"
                    ],
                    "blocked": [
                        "unk.ycd-sequence-compression",
                        "retail Compatibility verified comparisons (pending Observer)"
                    ]
                })
            }
            "get_character_specification" => {
                let rec = self.store.get("norm.character")
                    .ok_or_else(|| "missing norm.character".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_skeleton_specification" => {
                let rec = self.store.get("fmt.skeleton.gta5")
                    .ok_or_else(|| "missing fmt.skeleton.gta5".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_animation_format" => {
                let rec = self.store.get("fmt.ycd.legacy.gta5")
                    .ok_or_else(|| "missing fmt.ycd.legacy.gta5".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_animation_semantics" => {
                let rec = self.store.get("beh.animation-sampling")
                    .ok_or_else(|| "missing beh.animation-sampling".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_native_contract" => {
                let id = bound("id", 128)?;
                let rec = self.store.get(&id).ok_or_else(|| format!("unknown id {id}"))?;
                if !matches!(rec.kind, openrage_orkb::model::RecordKind::Native) {
                    return Err(format!("{id} is not kind=native"));
                }
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_engine_relationships" => {
                let rec = self.store.get("arch.engine-relationships")
                    .ok_or_else(|| "missing arch.engine-relationships".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_reference_evidence" => {
                let id = bound("id", 128)?;
                let src = self.store.get_source(&id)
                    .ok_or_else(|| format!("unknown source {id}"))?;
                serde_json::to_value(src).map_err(|e| e.to_string())?
            }
            "get_compatibility_profile" => {
                let rec = self.store.get("compat.profiles")
                    .ok_or_else(|| "missing compat.profiles".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_unresolved_questions" => {
                let u: Vec<_> = self.store.unknowns().iter().map(|r| {
                    json!({ "id": r.id, "title": r.title, "limitations": r.limitations })
                }).collect();
                json!({ "unresolved": u })
            }
            "get_required_experiments" => {
                json!({
                    "note": "Observer experiments are definitions only until an authorized local install exists",
                    "experiments": [
                        "anim_dict_load_unload",
                        "task_play_anim_lifecycle",
                        "ped_component_variation",
                        "bone_coords_vs_skeleton_eval",
                        "ragdoll_state_transition"
                    ],
                    "related_unknowns": ["unk.ycd-sequence-compression"]
                })
            }
            "get_implementation_gaps" => {
                use openrage_orkb::model::ImplStatus;
                let gaps: Vec<_> = self.store.records.values()
                    .filter(|r| matches!(r.status, ImplStatus::Research | ImplStatus::Draft | ImplStatus::Blocked)
                        || r.id.starts_with("unk."))
                    .map(|r| json!({
                        "id": r.id,
                        "status": format!("{:?}", r.status),
                        "confidence": format!("{:?}", r.confidence),
                        "limitations": r.limitations
                    }))
                    .collect();
                json!({ "gaps": gaps })
            }
            "get_fidelity_audit" => {
                let rec = self.store.get("audit.phase4-fidelity")
                    .ok_or_else(|| "missing audit.phase4-fidelity".to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())?
            }
            "get_verification_results" => {
                let tests: Vec<_> = self.store.records.values()
                    .filter(|r| matches!(r.kind, openrage_orkb::model::RecordKind::TestResult))
                    .map(|r| &r.id)
                    .collect();
                json!({
                    "test_results": tests,
                    "note": "Retail differential results are pending; synthetic fixture tests live in crate unit tests"
                })
            }
            _ => return Err(format!("unknown tool {name}")),
        };

        Ok(json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&content).unwrap_or_default() }],
            "structuredContent": content,
            "isError": false
        }))
    }
}

fn tool_defs() -> Value {
    json!([
        {"name":"search_knowledge","description":"Full-text ORKB search","inputSchema":{"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer"}},"required":["query"]}},
        {"name":"get_specification","description":"Fetch ORKB record","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_resource_layout","description":"Fetch format/structure record","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_source_evidence","description":"Fetch research source","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_dependencies","description":"Dependency IDs","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_implementation_status","description":"Status vs confidence","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_compatibility","description":"Compatibility tags","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_unknowns","description":"Unresolved research IDs","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_test_results","description":"Test result records","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_implementation_plan","description":"Phase plan summary","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_character_specification","description":"norm.character record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_skeleton_specification","description":"fmt.skeleton.gta5 record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_animation_format","description":"fmt.ycd.legacy.gta5 record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_animation_semantics","description":"beh.animation-sampling record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_native_contract","description":"Fetch kind=native ORKB record","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_engine_relationships","description":"Architecture relationship graph record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_reference_evidence","description":"Alias of get_source_evidence","inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}},
        {"name":"get_compatibility_profile","description":"compat.profiles record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_unresolved_questions","description":"Unknown records with limitations","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_required_experiments","description":"Observer experiment definitions (pending install)","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_implementation_gaps","description":"Research/draft/blocked/unk records","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_fidelity_audit","description":"Phase 4 fidelity audit record","inputSchema":{"type":"object","properties":{}}},
        {"name":"get_verification_results","description":"Verification / test_result IDs","inputSchema":{"type":"object","properties":{}}}
    ])
}

fn ok(id: Option<Value>, result: Value) -> RpcResponse {
    RpcResponse {
        jsonrpc: "2.0",
        id,
        result: Some(result),
        error: None,
    }
}

fn err(id: Option<Value>, code: i32, message: impl Into<String>) -> RpcResponse {
    RpcResponse {
        jsonrpc: "2.0",
        id,
        result: None,
        error: Some(RpcError {
            code,
            message: message.into(),
        }),
    }
}
