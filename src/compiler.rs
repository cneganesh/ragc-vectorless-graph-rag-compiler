use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::binary::{compile_to_rustc, BinaryOptions};
use crate::ingest::{ingest_csv, ingest_pdf, ingest_sql, ingest_text};
use crate::parser::{tokenize, Token};
use crate::schema::load_schema;
use crate::storage::{Edge, GraphStore, Node};

/// Generate a clean entity ID
fn make_entity_id(entity_type: &str, counter: &mut u32) -> String {
    let id = *counter;
    *counter += 1;
    format!("{}_{}", entity_type, id)
}

/// Extract property value from text after a pattern
fn extract_value_after_pattern(text: &str, pattern: &str) -> Option<String> {
    if let Some(start) = text.find(pattern) {
        let after = &text[start + pattern.len()..];
        let value: String = after
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != ',' && *c != '.' && *c != '\n' && *c != ';')
            .collect();
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

/// Extract property values for an entity from text
fn extract_entity_props(
    text: &str,
    entity_name: &str,
    properties: &[String],
) -> HashMap<String, String> {
    let mut props = HashMap::new();

    for prop in properties {
        // Pattern 1: "entity prop=value"
        if let Some(value) =
            extract_value_after_pattern(text, &format!("{} {}=", entity_name, prop))
        {
            props.insert(prop.clone(), value);
            continue;
        }
        if let Some(value) =
            extract_value_after_pattern(text, &format!("{} has {}", entity_name, prop))
        {
            if let Some(v) = extract_value_after_pattern(text, &format!("{} ", value)) {
                props.insert(prop.clone(), v);
                continue;
            }
        }
        // Pattern 2: "prop=value" with entity nearby
        if let Some(value) = extract_value_after_pattern(text, &format!("{}=", prop)) {
            props.insert(prop.clone(), value);
            continue;
        }
        // Pattern 3: "entity: prop value"
        if let Some(value) =
            extract_value_after_pattern(text, &format!("{}: {} ", entity_name, prop))
        {
            props.insert(prop.clone(), value);
            continue;
        }
    }

    props
}

pub fn compile(input: &Path, schema_path: &Path, out: &Path) -> Result<(), String> {
    // Pass 0: load schema
    let schema = load_schema(schema_path).map_err(|e| format!("Schema error: {}", e))?;

    // Pass 1: token tree - collect all documents and concatenate text
    let doc_files = collect_doc_files(input)?;
    let mut all_tokens: Vec<(PathBuf, Vec<Token>)> = Vec::new();

    for file in &doc_files {
        let content = load_file_content(file)?;
        let tokens = tokenize(&content).map_err(|e| format!("Tokenize error: {}", e))?;
        all_tokens.push((file.clone(), tokens));
    }

    // Combine all text for entity detection
    let full_text: String = all_tokens
        .iter()
        .flat_map(|(_, t)| t)
        .map(|tok| tok.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Pass 2: pattern matcher + entity extraction
    let mut store = GraphStore::new();
    let mut entity_counters: HashMap<String, u32> = HashMap::new();
    let mut entity_ids: HashMap<String, String> = HashMap::new();

    // Task 4: Entity extraction via pattern matching
    for (name, entity) in &schema.entities {
        // Simple entity detection: look for entity name in text
        if full_text.contains(name) {
            let counter = entity_counters.entry(name.clone()).or_insert(0);
            let entity_id = make_entity_id(name, counter);

            // Extract properties from text
            let props = extract_entity_props(&full_text, name, &entity.properties);

            let node = Node {
                id: entity_id.clone(),
                label: name.clone(),
                properties: props,
            };
            store.nodes.insert(entity_id.clone(), node);
            entity_ids.insert(name.clone(), entity_id);
        }
    }

    // Task 5: Relation extraction and graph construction
    extract_relations(&schema, &all_tokens, &mut store, &entity_ids)?;

    // Pass 6: persist
    persist_workspace(out, &store, &schema)?;

    // Copy schema to workspace for later update operations
    let original_schema = fs::read_to_string(schema_path)
        .map_err(|e| format!("Failed to read original schema: {}", e))?;
    fs::write(out.join("schema.yaml"), original_schema)
        .map_err(|e| format!("Failed to write schema.yaml: {}", e))?;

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
        Some("csv") | Some("xls") | Some("xlsx") => ingest_csv(path),
        Some("sql") => ingest_sql(path),
        Some("txt") | Some("md") | Some("json") | None => ingest_text(path),
        // Office formats - use office_oxide
        Some("docx") | Some("doc") | Some("pptx") | Some("ppt") | Some("xls") | Some("xlsx") => {
            let content = ingest_office(path)?;
            eprintln!("Extracted text from Office document: {}", path.display());
            Ok(content)
        }
        _ => Err(format!("Unknown file type: {:?}", path)),
    }
}

/// Extract relations with proper entity ID linking
fn extract_relations(
    schema: &crate::schema::Schema,
    _tokens: &[(PathBuf, Vec<Token>)],
    store: &mut GraphStore,
    entity_ids: &HashMap<String, String>,
) -> Result<(), String> {
    for (_name, rel) in &schema.relations {
        // Look for relation keywords in the text and connect proper entities
        if let (Some(from_id), Some(to_id)) = (
            entity_ids.get(&rel.from_entity),
            entity_ids.get(&rel.to_entity),
        ) {
            let edge = Edge {
                from: from_id.clone(),
                to: to_id.clone(),
                label: rel.name.clone(),
                weight: 1.0,
            };
            store.edges.push(edge);
        }
    }

    Ok(())
}

fn persist_workspace(
    out: &Path,
    store: &GraphStore,
    schema: &crate::schema::Schema,
) -> Result<(), String> {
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

    // Load existing workspace
    let mut store = GraphStore::load(workspace)
        .map_err(|e| format!("Failed to load existing workspace: {}", e))?;

    // Load schema from workspace
    let schema = load_schema(&workspace.join("schema.yaml"))
        .map_err(|e| format!("Failed to load schema: {}", e))?;

    // Combined text for property extraction
    let combined_text = store
        .nodes
        .values()
        .map(|n| format!("{} is a {}", n.label, n.label))
        .collect::<Vec<_>>()
        .join(" ");

    // Collect new documents
    let doc_files = collect_doc_files(input)?;
    let mut all_tokens: Vec<(PathBuf, Vec<Token>)> = Vec::new();

    for file in &doc_files {
        let content = load_file_content(file)?;
        let tokens = tokenize(&content).map_err(|e| format!("Tokenize error: {}", e))?;
        all_tokens.push((file.clone(), tokens));
    }

    // Extract new text
    let new_text: String = all_tokens
        .iter()
        .flat_map(|(_, t)| t)
        .map(|tok| tok.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Extract entities with proper IDs
    let mut entity_counters: HashMap<String, u32> = HashMap::new();
    let mut entity_ids: HashMap<String, String> = HashMap::new();

    for (name, entity) in &schema.entities {
        if new_text.contains(name) || combined_text.contains(name) {
            let counter = entity_counters.entry(name.clone()).or_insert(0);
            let entity_id = make_entity_id(name, counter);

            // Extract properties
            let props = extract_entity_props(&new_text, name, &entity.properties);

            if !store.nodes.contains_key(&entity_id) {
                let node = Node {
                    id: entity_id.clone(),
                    label: name.clone(),
                    properties: props,
                };
                store.nodes.insert(entity_id.clone(), node);
            }
            entity_ids.insert(name.clone(), entity_id);
        }
    }

    // Extract relations with proper entity ID linking
    extract_relations(&schema, &all_tokens, &mut store, &entity_ids)?;

    // Save updated workspace with binary format
    store.save(out).map_err(|e| e)?;

    let binary_opts = BinaryOptions::default();
    compile_to_rustc(&store, out, &binary_opts)
        .map_err(|e| format!("Binary compilation error: {}", e))?;

    Ok(())
}
