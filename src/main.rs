use clap::{Parser, Subcommand};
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

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Compile {
            input,
            schema,
            out,
        } => {
            if let Err(e) = compile(&input, &schema, &out) {
                eprintln!("Compile error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Query { workspace, query: query_text, format, count } => {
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
