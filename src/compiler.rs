use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::binary::{compile_to_rustc, BinaryOptions};
use crate::ingest::{ingest_csv, ingest_office, ingest_pdf, ingest_sql, ingest_text};
use crate::schema::{load_schema, Schema};
use crate::storage::{Edge, GraphStore, Node};

/// Reuse a named entity on repeated mentions and retain existing workspace IDs.
fn record_entity(store: &mut GraphStore, label: &str, name: &str) -> String {
    if let Some(node) = store.nodes.values().find(|node| {
        node.label == label
            && node
                .properties
                .get("name")
                .is_some_and(|value| value == name)
    }) {
        return node.id.clone();
    }

    let id = (0..)
        .map(|index| format!("{label}_{index}"))
        .find(|id| !store.nodes.contains_key(id))
        .expect("available entity ID");
    store.nodes.insert(
        id.clone(),
        Node {
            id: id.clone(),
            label: label.to_string(),
            properties: HashMap::from([("name".to_string(), name.to_string())]),
        },
    );
    id
}

fn extract_documents(input: &Path, schema: &Schema, store: &mut GraphStore) -> Result<(), String> {
    let mut files = collect_doc_files(input)?;
    files.sort();
    for file in files {
        let content = load_file_content(&file)?;
        for line in content.lines().map(str::trim) {
            let Some((subject, description)) = line.split_once(" is ") else {
                continue;
            };
            let description = description.strip_prefix("also ").unwrap_or(description);
            let Some(description) = description
                .strip_prefix("an ")
                .or_else(|| description.strip_prefix("a "))
            else {
                continue;
            };
            let description = description.trim_end_matches('.');
            let (label, rest) = description.split_once(' ').unwrap_or((description, ""));
            let Some(entity) = schema.entities.get(label) else {
                continue;
            };
            if subject.is_empty() {
                continue;
            }
            let from = record_entity(store, label, subject);
            if let Some(attributes) = rest.strip_prefix("with ") {
                let node = store.nodes.get_mut(&from).expect("recorded entity");
                for attribute in attributes.split_whitespace() {
                    if let Some((key, value)) = attribute.split_once('=') {
                        if key != "name" && entity.properties.iter().any(|prop| prop == key) {
                            node.properties
                                .insert(key.to_string(), value.trim_end_matches(',').to_string());
                        }
                    }
                }
            }
            // Recognize the affirmative employment statements used by the sample corpus.
            let Some(employer) = rest
                .strip_prefix("who works at ")
                .or_else(|| rest.strip_prefix("employed by "))
            else {
                continue;
            };
            let Some(relation) = schema.relations.get("employed_by").filter(|relation| {
                relation.from_entity == label && relation.to_entity == "Organization"
            }) else {
                continue;
            };
            let (name, _) = employer.split_once(',').unwrap_or((employer, ""));
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let to = record_entity(store, &relation.to_entity, name);
            if !store
                .edges
                .iter()
                .any(|edge| edge.from == from && edge.to == to && edge.label == relation.name)
            {
                store.edges.push(Edge {
                    from,
                    to,
                    label: relation.name.clone(),
                    weight: 1.0,
                });
            }
        }
    }
    Ok(())
}

pub fn compile(input: &Path, schema_path: &Path, out: &Path) -> Result<(), String> {
    let schema = load_schema(schema_path).map_err(|e| format!("Schema error: {}", e))?;
    let mut store = GraphStore::new();
    extract_documents(input, &schema, &mut store)?;
    persist_workspace(out, &store)?;

    fs::copy(schema_path, out.join("schema.yaml"))
        .map_err(|e| format!("Failed to copy schema.yaml: {}", e))?;
    Ok(())
}

fn collect_doc_files(input: &Path) -> Result<Vec<PathBuf>, String> {
    if input.is_file() {
        return Ok(vec![input.to_path_buf()]);
    }

    let mut files = Vec::new();
    for entry in fs::read_dir(input).map_err(|e| format!("Read dir error: {}", e))? {
        let entry = entry.map_err(|e| format!("Dir entry error: {}", e))?;
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension() {
                let ext = ext.to_string_lossy().to_lowercase();
                if matches!(
                    ext.as_str(),
                    "txt"
                        | "md"
                        | "pdf"
                        | "csv"
                        | "json"
                        | "sql"
                        | "docx"
                        | "xlsx"
                        | "pptx"
                        | "doc"
                        | "xls"
                        | "ppt"
                ) {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}

/// Load file content based on file type - uses appropriate ingest function
/// PDFs that cannot be extracted will return empty string (graceful fallback)
fn load_file_content(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    match ext.as_deref() {
        Some("pdf") => {
            // Try PDF extraction, but return empty string on failure
            // This allows compilation to proceed with other files
            match ingest_pdf(path) {
                Ok(content) => Ok(content),
                Err(e) => {
                    eprintln!(
                        "Warning: Could not extract PDF {:?}: {}. Skipping.",
                        path, e
                    );
                    Ok(String::new()) // Return empty string to continue compilation
                }
            }
        }
        Some("csv") => ingest_csv(path),
        Some("sql") => ingest_sql(path),
        Some("txt") | Some("md") | Some("json") | None => ingest_text(path),
        Some("docx") | Some("doc") | Some("pptx") | Some("ppt") | Some("xls") | Some("xlsx") => {
            let content = ingest_office(path)?;
            eprintln!("Extracted text from Office document: {}", path.display());
            Ok(content)
        }
        _ => Err(format!("Unknown file type: {:?}", path)),
    }
}

fn persist_workspace(out: &Path, store: &GraphStore) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("Create dir error: {}", e))?;

    // Save using JSONL format (human-readable + debugging)
    store.save(out).map_err(|e| e)?;

    // Also generate binary format for fast loading
    let binary_opts = BinaryOptions {
        enable_bloom: false,
        precompute_type_index: true,
        include_snippets: false,
    };
    compile_to_rustc(store, out, &binary_opts)
        .map_err(|e| format!("Binary compilation error: {}", e))?;

    Ok(())
}

pub fn update(input: &Path, workspace: &Path, out: Option<&Path>) -> Result<(), String> {
    let out = out.unwrap_or(workspace);
    let mut store = GraphStore::load(workspace)
        .map_err(|e| format!("Failed to load existing workspace: {}", e))?;
    let schema_path = workspace.join("schema.yaml");
    let schema = load_schema(&schema_path).map_err(|e| format!("Failed to load schema: {}", e))?;
    extract_documents(input, &schema, &mut store)?;
    persist_workspace(out, &store)?;

    if out != workspace {
        fs::write(
            out.join("schema.yaml"),
            fs::read(&schema_path).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("Failed to write schema.yaml: {}", e))?;
    }
    Ok(())
}
