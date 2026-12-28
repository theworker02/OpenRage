// Show your sources. A hunch in a lab coat is still a hunch.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use openrage_orkb::{KnowledgeIndex, KnowledgeStore};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "rage-research",
    about = "OpenRAGE Knowledge Base research CLI",
    version
)]
struct Cli {
    /// Path to orkb/ directory
    #[arg(long, global = true, default_value = "orkb")]
    orkb: PathBuf,
    /// Emit JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Rebuild local search index
    Index {
        #[arg(long, default_value = "orkb/.index.sqlite")]
        out: PathBuf,
    },
    /// Validate schemas / references
    Validate,
    /// Enforce evidence rules (impl/spec/tests/limitations, lineage for high confidence,
    /// placeholder code, unsupported parity claims). Exit 1 on any error.
    EvidenceCheck,
    /// Full-text search
    Search {
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        subsystem: Option<String>,
        #[arg(long)]
        format: Option<String>,
        #[arg(long)]
        confidence: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value = "orkb/.index.sqlite")]
        index: PathBuf,
    },
    /// Show a record by id
    Show { id: String },
    /// List sources
    Sources,
    /// Show depends_on chain
    Dependencies { id: String },
    /// List unknown records
    Unknowns,
    /// Coverage summary
    Coverage,
    /// Implementation / research status overview
    Status,
    /// Report validation conflicts / derivative clusters
    Conflicts,
    /// Export all records as JSON
    Export {
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Clone, ValueEnum, Debug)]
enum Output {
    Text,
    Json,
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let store = KnowledgeStore::load(&cli.orkb)
        .with_context(|| format!("loading {}", cli.orkb.display()))?;

    match cli.command {
        Commands::Index { out } => {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut index = KnowledgeIndex::open(&out)?;
            let n = index.rebuild(&store)?;
            if cli.json {
                println!("{}", serde_json::json!({ "indexed": n, "path": out }));
            } else {
                println!("indexed {n} records → {}", out.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Validate => {
            let report = store.validate();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                for e in &report.errors {
                    println!("ERROR [{}] {} ({:?})", e.code, e.message, e.id);
                }
                for w in &report.warnings {
                    println!("WARN  [{}] {} ({:?})", w.code, w.message, w.id);
                }
                println!(
                    "{} error(s), {} warning(s)",
                    report.errors.len(),
                    report.warnings.len()
                );
            }
            Ok(if report.ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::EvidenceCheck => {
            let report = openrage_orkb::evidence::enforce(&store);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                for e in &report.errors {
                    println!("ERROR [{}] {}", e.code, e.message);
                }
                println!("{} evidence error(s)", report.errors.len());
            }
            Ok(if report.errors.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Commands::Search {
            query,
            limit,
            subsystem,
            format,
            confidence,
            status,
            index,
        } => {
            if !index.exists() {
                bail!(
                    "index missing at {} — run `rage-research index` first",
                    index.display()
                );
            }
            let idx = KnowledgeIndex::open(&index)?;
            let hits = idx.search(
                &query,
                limit,
                subsystem.as_deref(),
                format.as_deref(),
                confidence.as_deref(),
                status.as_deref(),
            )?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else if hits.is_empty() {
                println!("no hits");
            } else {
                for h in hits {
                    println!(
                        "{}\t{}\t{}\t{}\t{}",
                        h.id, h.status, h.confidence, h.title, h.snippet
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Show { id } => {
            let Some(rec) = store.get(&id) else {
                bail!("unknown id {id}");
            };
            if cli.json {
                println!("{}", serde_json::to_string_pretty(rec)?);
            } else {
                println!("{} — {}", rec.id, rec.title);
                println!("kind: {:?}  status: {:?}  confidence: {:?}", rec.kind, rec.status, rec.confidence);
                println!("{}", rec.summary);
                if !rec.sources.is_empty() {
                    println!("sources: {}", rec.sources.join(", "));
                }
                if !rec.depends_on.is_empty() {
                    println!("depends_on: {}", rec.depends_on.join(", "));
                }
                if !rec.impl_paths.is_empty() {
                    println!("impl: {}", rec.impl_paths.join(", "));
                }
                if !rec.limitations.is_empty() {
                    println!("limitations:");
                    for l in &rec.limitations {
                        println!("  - {l}");
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Sources => {
            if cli.json {
                let v: Vec<_> = store.sources.values().collect();
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                for s in store.sources.values() {
                    println!(
                        "{}\tHTTP {:?}\t{}\t{}",
                        s.id, s.http_status, s.license, s.url
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Dependencies { id } => {
            let deps = store.dependencies(&id)?;
            if cli.json {
                let ids: Vec<_> = deps.iter().map(|d| &d.id).collect();
                println!("{}", serde_json::to_string_pretty(&ids)?);
            } else {
                for d in deps {
                    println!("{}\t{:?}\t{}", d.id, d.status, d.title);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Unknowns => {
            let u = store.unknowns();
            if cli.json {
                let ids: Vec<_> = u.iter().map(|r| &r.id).collect();
                println!("{}", serde_json::to_string_pretty(&ids)?);
            } else {
                for r in u {
                    println!("{}\t{}", r.id, r.title);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Coverage => {
            let c = store.coverage();
            println!("{}", serde_json::to_string_pretty(&c)?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Status => {
            let mut implemented = 0;
            let mut research = 0;
            let mut draft = 0;
            for r in store.records.values() {
                match r.status {
                    openrage_orkb::model::ImplStatus::Implemented
                    | openrage_orkb::model::ImplStatus::Tested => implemented += 1,
                    openrage_orkb::model::ImplStatus::Research => research += 1,
                    openrage_orkb::model::ImplStatus::Draft => draft += 1,
                    _ => {}
                }
            }
            let v = serde_json::json!({
                "records": store.records.len(),
                "sources": store.sources.len(),
                "implemented_or_tested": implemented,
                "research": research,
                "draft": draft,
            });
            println!("{}", serde_json::to_string_pretty(&v)?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Conflicts => {
            let report = store.validate();
            let conflicts: Vec<_> = report
                .errors
                .iter()
                .chain(report.warnings.iter())
                .filter(|i| {
                    matches!(
                        i.code.as_str(),
                        "circular_dependency"
                            | "unsupported_confidence"
                            | "derivative_cluster"
                            | "confidence_status"
                    )
                })
                .collect();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&conflicts)?);
            } else if conflicts.is_empty() {
                println!("no conflicts");
            } else {
                for c in conflicts {
                    println!("{} [{}] {}", c.severity, c.code, c.message);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Export { out } => {
            let payload = serde_json::json!({
                "records": store.records.values().collect::<Vec<_>>(),
                "sources": store.sources.values().collect::<Vec<_>>(),
            });
            let text = serde_json::to_string_pretty(&payload)?;
            if let Some(path) = out {
                std::fs::write(&path, &text)?;
                eprintln!("wrote {}", path.display());
            } else {
                println!("{text}");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
