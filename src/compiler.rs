use std::fs;
use std::path::{Path, PathBuf};

use crate::parser::{tokenize, Token};
use crate::schema::{load_schema, SchemaEntity, SchemaRelation};
use crate::storage::{Edge, GraphStore, Node};

pub fn compile(input: &Path, schema_path: &Path, out: &Path) -> Result<(), String> {
    // Pass 0: load schema
    let schema = load_schema(schema_path).map_err(|e| format!("Schema error: {}", e))?;

    // Pass 1: token tree
    let doc_files = collect_doc_files(input)?;
    let mut all_tokens: Vec<(PathBuf, Vec<Token>)> = Vec::new();

    for file in &doc_files {
        let content = fs::read_to_string(file).map_err(|e| format!("Read error: {}", e))?;
        let tokens = tokenize(&content).map_err(|e| format!("Tokenize error: {}", e))?;
        all_tokens.push((file.clone(), tokens));
    }

    // Pass 2: pattern matcher + entity extraction
    let mut store = GraphStore::new();

    // Task 4: Entity extraction via pattern matching
    for (file, tokens) in &all_tokens {
        extract_entities(&schema, &tokens, &mut store, file)?;
    }

    // Task 5: Relation extraction and graph construction
    extract_relations(&schema, &all_tokens, &mut store)?;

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
                if matches!(ext.as_str(), "txt" | "md" | "pdf" | "csv" | "json") {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}

fn extract_entities(schema: &crate::schema::Schema, tokens: &[Token], store: &mut GraphStore, source: &Path) -> Result<(), String> {
    let text: String = tokens.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");

    for (name, _entity) in &schema.entities {
        // Simple entity detection: look for entity name in text
        if text.contains(name) {
            let node = Node {
                id: format!("{}_{}", name, source.display().to_string().replace('/', "_")),
                label: name.clone(),
                properties: std::collections::HashMap::new(),
            };
            store.nodes.insert(node.id.clone(), node);
        }
    }

    Ok(())
}

fn extract_relations(schema: &crate::schema::Schema, tokens: &[(PathBuf, Vec<Token>)], store: &mut GraphStore) -> Result<(), String> {
    let text: String = tokens.iter()
        .flat_map(|(_, t)| t.iter().map(|tok| tok.text.as_str()))
        .collect::<Vec<_>>()
        .join(" ");

    for (_name, rel) in &schema.relations {
        // Look for relation keywords
        for src in [&rel.from_entity, &rel.to_entity] {
            if text.contains(src) {
                let edge = Edge {
                    from: format!("{}_node", src),
                    to: format!("{}_node", src),
                    label: rel.name.clone(),
                    weight: 1.0,
                };
                store.edges.push(edge);
            }
        }
    }

    Ok(())
}

fn persist_workspace(out: &Path, store: &GraphStore, _schema: &crate::schema::Schema) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("Create dir error: {}", e))?;

    // Save using the GraphStore save method (JSONL format)
    store.save(out).map_err(|e| e)?;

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

    // Collect new documents
    let doc_files = collect_doc_files(input)?;
    let mut all_tokens: Vec<(PathBuf, Vec<Token>)> = Vec::new();

    for file in &doc_files {
        let content = fs::read_to_string(file).map_err(|e| format!("Read error: {}", e))?;
        let tokens = tokenize(&content).map_err(|e| format!("Tokenize error: {}", e))?;
        all_tokens.push((file.clone(), tokens));
    }

    // Extract new entities (don't overwrite existing)
    for (file, tokens) in &all_tokens {
        extract_entities(&schema, &tokens, &mut store, file)?;
    }

    // Extract new relations
    extract_relations(&schema, &all_tokens, &mut store)?;

    // Save updated workspace
    store.save(out).map_err(|e| e)?;

    Ok(())
}
