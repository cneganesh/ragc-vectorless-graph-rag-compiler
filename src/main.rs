use clap::{Parser, Subcommand};
use ragc::catalog::{answer_catalog, answer_catalog_at, CatalogQuestion};
use ragc::{compile, run, run_with_count, update, OutputFormat};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "ragc")]
#[command(about = "Zero-LLM knowledge-graph RAG compiler")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Answer a service catalog question from cited records
    Catalog {
        /// CSV facts or a Backstage YAML or JSON descriptor
        #[arg(
            long,
            required_unless_present = "manifest",
            conflicts_with = "manifest"
        )]
        source: Vec<PathBuf>,
        /// Trusted JSON snapshot manifest
        #[arg(long, requires = "as_of")]
        manifest: Option<PathBuf>,
        /// Evaluation timestamp in Unix seconds
        #[arg(long, requires = "manifest")]
        as_of: Option<u64>,
        /// Caller group supplied by the trusted application. Repeat for multiple groups.
        #[arg(long, requires = "manifest")]
        group: Vec<String>,
        #[command(subcommand)]
        question: CatalogCommand,
    },

    /// Compile or query a portable evidence snapshot
    Snapshot {
        #[command(subcommand)]
        command: SnapshotCommand,
    },

    /// Compile documents into a workspace.rag bundle
    Compile {
        /// Input files or directory to compile
        #[arg(short, long)]
        input: PathBuf,

        /// Path to schema YAML file
        #[arg(short, long)]
        schema: PathBuf,

        /// Output workspace path
        #[arg(short, long)]
        out: PathBuf,
    },

    /// Query a workspace.rag bundle
    Query {
        /// Path to workspace.rag directory
        #[arg(short, long)]
        workspace: PathBuf,

        /// Natural language query
        #[arg(required = true)]
        query: String,

        /// Output format
        #[arg(short = 'f', long, value_enum, default_value = "text")]
        format: OutputFormat,

        /// Output only the count of results
        #[arg(long)]
        count: bool,
    },

    /// Incrementally update an existing workspace with new documents
    Update {
        /// New input files or directory
        #[arg(short, long)]
        input: PathBuf,

        /// Existing workspace path
        #[arg(short, long)]
        workspace: PathBuf,

        /// Output workspace path (defaults to overwriting existing)
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum CatalogCommand {
    /// Find the owner of a service
    Owner { service: String },
    /// Find services that depend on the named service
    Dependents { service: String },
    /// Check whether a service depends on another
    Dependency { service: String, target: String },
}

#[derive(Subcommand)]
enum SnapshotCommand {
    /// Compile the PDF, text, and CSV sources in a trusted manifest
    Compile {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Find the owners of a service's declared dependencies
    DependencyOwners {
        #[arg(long)]
        artifact: PathBuf,
        #[arg(long)]
        as_of: u64,
        #[arg(long)]
        group: Vec<String>,
        service: String,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Catalog {
            source,
            manifest,
            as_of,
            group,
            question,
        } => {
            let question = match &question {
                CatalogCommand::Owner { service } => CatalogQuestion::Owner { service },
                CatalogCommand::Dependents { service } => CatalogQuestion::Dependents { service },
                CatalogCommand::Dependency { service, target } => {
                    CatalogQuestion::Dependency { service, target }
                }
            };
            let answer = match (manifest, as_of) {
                (Some(manifest), Some(as_of)) => {
                    answer_catalog_at(&manifest, as_of, &group, question)
                }
                _ => answer_catalog(&source, question),
            };
            match answer
                .and_then(|answer| serde_json::to_string_pretty(&answer).map_err(|e| e.to_string()))
            {
                Ok(answer) => println!("{answer}"),
                Err(error) => {
                    eprintln!("Catalog error: {error}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Snapshot { command } => {
            let result = match command {
                SnapshotCommand::Compile { manifest, out } => {
                    ragc::snapshot::compile(&manifest, &out).and_then(|report| {
                        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())
                    })
                }
                SnapshotCommand::DependencyOwners {
                    artifact,
                    as_of,
                    group,
                    service,
                } => ragc::snapshot::dependency_owners(&artifact, &service, as_of, &group)
                    .and_then(|answer| {
                        serde_json::to_string_pretty(&answer).map_err(|error| error.to_string())
                    }),
            };
            match result {
                Ok(output) => println!("{output}"),
                Err(error) => {
                    eprintln!("Snapshot error: {error}");
                    std::process::exit(1);
                }
            }
        }

        Commands::Compile { input, schema, out } => {
            if let Err(e) = compile(&input, &schema, &out) {
                eprintln!("Compile error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Query {
            workspace,
            query: query_text,
            format,
            count,
        } => {
            if count {
                match run_with_count(&workspace, &query_text) {
                    Ok(c) => println!("{}", c),
                    Err(e) => {
                        eprintln!("Query error: {}", e);
                        std::process::exit(1);
                    }
                }
            } else {
                match run(&workspace, &query_text, format) {
                    Ok(result) => println!("{}", result),
                    Err(e) => {
                        eprintln!("Query error: {}", e);
                        std::process::exit(1);
                    }
                }
            }
        }
        Commands::Update {
            input,
            workspace,
            out,
        } => {
            if let Err(e) = update(&input, &workspace, out.as_deref()) {
                eprintln!("Update error: {}", e);
                std::process::exit(1);
            }
        }
    }
}
