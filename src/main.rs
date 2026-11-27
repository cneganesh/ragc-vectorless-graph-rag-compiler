use clap::{Parser, Subcommand};
use ragc::catalog::{answer_catalog, CatalogQuestion};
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
    /// Answer a service catalog question from cited CSV records
    Catalog {
        /// CSV source containing service,relation,value columns
        #[arg(long, required = true)]
        source: Vec<PathBuf>,
        #[command(subcommand)]
        question: CatalogCommand,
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

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Catalog { source, question } => {
            let question = match &question {
                CatalogCommand::Owner { service } => CatalogQuestion::Owner { service },
                CatalogCommand::Dependents { service } => CatalogQuestion::Dependents { service },
                CatalogCommand::Dependency { service, target } => {
                    CatalogQuestion::Dependency { service, target }
                }
            };
            match answer_catalog(&source, question)
                .and_then(|answer| serde_json::to_string_pretty(&answer).map_err(|e| e.to_string()))
            {
                Ok(answer) => println!("{answer}"),
                Err(error) => {
                    eprintln!("Catalog error: {error}");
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
