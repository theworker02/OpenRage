// Every request gets a response, even if it is a beautifully formatted refusal.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Read-only HTTP facade for public OpenRage Knowledge Base queries.
//!
//! This service deliberately exposes research records only. It cannot read
//! arbitrary files, execute engine code, inspect processes, or serve game assets.

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use clap::Parser;
use openrage_orkb::{KnowledgeIndex, KnowledgeStore};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    net::IpAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Parser, Debug)]
#[command(
    name = "openrage-api",
    about = "Read-only OpenRage Knowledge Base HTTP API"
)]
struct Args {
    /// Bind address. Defaults to loopback; use 0.0.0.0 only behind an appropriate proxy.
    #[arg(long, default_value = "127.0.0.1")]
    bind: IpAddr,
    #[arg(long, default_value_t = 8080)]
    port: u16,
    #[arg(long, default_value = "orkb")]
    orkb: PathBuf,
}

struct AppState {
    store: KnowledgeStore,
    // rusqlite's connection is intentionally serialized for this small read-only API.
    index: Mutex<KnowledgeIndex>,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    10
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_request",
            message: message.into(),
        }
    }
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "not_found",
            message: message.into(),
        }
    }
    fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "index_unavailable",
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        response(
            self.status,
            json!({ "error": { "code": self.code, "message": self.message } }),
        )
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let args = Args::parse();
    let store = KnowledgeStore::load(&args.orkb)
        .with_context(|| format!("loading ORKB from {}", args.orkb.display()))?;
    let mut index = KnowledgeIndex::open_memory()?;
    index.rebuild(&store)?;
    let state = Arc::new(AppState {
        store,
        index: Mutex::new(index),
    });
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/v1/search", get(search))
        .route("/v1/records/{id}", get(record))
        .route("/v1/sources/{id}", get(source))
        .route("/openapi.json", get(openapi))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind((args.bind, args.port)).await?;
    tracing::info!(address = %listener.local_addr()?, "OpenRage API listening");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> Response {
    response(
        StatusCode::OK,
        json!({
            "service": "openrage-api",
            "version": env!("CARGO_PKG_VERSION"),
            "read_only": true
        }),
    )
}

async fn search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, ApiError> {
    let text = query.q.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("q must not be empty"));
    }
    if text.len() > 200 {
        return Err(ApiError::bad_request("q must be at most 200 characters"));
    }
    let index = state
        .index
        .lock()
        .map_err(|_| ApiError::internal("search index lock poisoned"))?;
    let hits = index
        .search(text, query.limit.clamp(1, 50), None, None, None, None)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(response(
        StatusCode::OK,
        json!({ "hits": hits, "limit": query.limit.clamp(1, 50) }),
    ))
}

async fn record(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    validate_id(&id)?;
    let record = state
        .store
        .get(&id)
        .ok_or_else(|| ApiError::not_found(format!("unknown record: {id}")))?;
    Ok(response(
        StatusCode::OK,
        serde_json::to_value(record).map_err(|error| ApiError::internal(error.to_string()))?,
    ))
}

async fn source(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    validate_id(&id)?;
    let source = state
        .store
        .get_source(&id)
        .ok_or_else(|| ApiError::not_found(format!("unknown source: {id}")))?;
    Ok(response(
        StatusCode::OK,
        serde_json::to_value(source).map_err(|error| ApiError::internal(error.to_string()))?,
    ))
}

async fn openapi() -> Response {
    response(
        StatusCode::OK,
        json!({
            "openapi": "3.1.0",
            "info": { "title": "OpenRage Knowledge API", "version": env!("CARGO_PKG_VERSION"), "description": "Read-only, evidence-aware queries over the OpenRage Knowledge Base." },
            "paths": {
                "/healthz": { "get": { "summary": "Service health" } },
                "/v1/search": { "get": { "summary": "Search ORKB records", "parameters": [{ "name": "q", "in": "query", "required": true, "schema": { "type": "string", "maxLength": 200 } }, { "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 50, "default": 10 } }] } },
                "/v1/records/{id}": { "get": { "summary": "Fetch one ORKB record" } },
                "/v1/sources/{id}": { "get": { "summary": "Fetch one ORKB source" } }
            }
        }),
    )
}

fn validate_id(id: &str) -> Result<(), ApiError> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
    {
        Err(ApiError::bad_request(
            "id must contain only ASCII letters, digits, '.', '-', or '_' and be at most 128 characters",
        ))
    } else {
        Ok(())
    }
}

fn response(status: StatusCode, body: Value) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        ],
        Json(body),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::validate_id;

    #[test]
    fn accepts_orkb_style_ids() {
        assert!(validate_id("sys.cinematic-director").is_ok());
        assert!(validate_id("src_rockstar-2026").is_ok());
    }

    #[test]
    fn rejects_path_and_control_syntax() {
        for invalid in ["", "../orkb", "sys/cinematic", "has space", "line\nbreak"] {
            assert!(
                validate_id(invalid).is_err(),
                "{invalid:?} should be rejected"
            );
        }
    }
}
