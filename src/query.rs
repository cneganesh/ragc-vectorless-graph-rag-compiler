use std::path::Path;

use crate::query_output::{format_nodes, format_paths, OutputFormat};
use crate::storage::GraphStore;

/// Load workspace - attempts binary format first for speed, falls back to JSONL
fn load_workspace(workspace: &Path) -> Result<GraphStore, String> {
    // Try to load compiled binary first (faster)
    let bin_path = workspace.with_extension("bin");
    if bin_path.exists() {
        use crate::CompiledWorkspace;
        let compiled = CompiledWorkspace::load(&bin_path)
            .map_err(|e| format!("Failed to load binary: {}", e))?;
        return Ok(compiled.to_graph_store());
    }

    // Fall back to JSONL format
    GraphStore::load(workspace).map_err(|e| e)
}

pub fn run(workspace: &Path, query_text: &str, format: OutputFormat) -> Result<String, String> {
    let store = load_workspace(workspace)?;

    // Parse query into simple commands
    let query = parse_query(query_text);

    match query {
        Query::Entities { label, filter } => {
            let entities: Vec<_> = store.get_entities(&label).into_iter().cloned().collect();
            let filtered: Vec<_> = if let Some((key, value)) = filter {
                entities
                    .into_iter()
                    .filter(|e| e.properties.get(&key).map(|v| v == &value).unwrap_or(false))
                    .collect()
            } else {
                entities
            };
            format_nodes(&filtered, format)
        }
        Query::Neighbors {
            id,
            relation_filter,
        } => {
            let neighbors = store.neighbors(&id);
            // Convert neighbors to nodes for formatting
            let mut nodes: Vec<_> = neighbors
                .iter()
                .map(|(nid, label)| crate::storage::Node {
                    id: nid.clone(),
                    label: label.clone(),
                    properties: std::collections::HashMap::new(),
                })
                .collect();

            // Apply relation filter if specified
            if let Some(rel) = relation_filter {
                nodes.retain(|n| n.label == rel);
            }
            format_nodes(&nodes, format)
        }
        Query::Path(from, to) => match store.find_path(&from, &to) {
            Some(path) => format_paths(&[path], format),
            None => match format {
                OutputFormat::Text => Ok(format!("No path found from '{}' to '{}'", from, to)),
                OutputFormat::Json => Ok("[]".to_string()),
                OutputFormat::Csv => Ok("".to_string()),
                OutputFormat::Markdown => Ok("No paths found".to_string()),
            },
        },
        Query::MultipleEntities(labels) => {
            let mut all_nodes: Vec<_> = Vec::new();
            for label in labels {
                let entities: Vec<_> = store.get_entities(&label).into_iter().cloned().collect();
                all_nodes.extend(entities);
            }
            format_nodes(&all_nodes, format)
        }
        Query::Unknown(q) => Err(format!("Unknown query type: {}", q)),
    }
}

/// Run a query and return the count of results
pub fn run_with_count(workspace: &Path, query_text: &str) -> Result<usize, String> {
    // Try to load compiled binary first for fast count operations
    let bin_path = workspace.with_extension("bin");
    if bin_path.exists() {
        use crate::CompiledWorkspace;
        let compiled = CompiledWorkspace::load(&bin_path)
            .map_err(|e| format!("Failed to load binary: {}", e))?;
        return run_compiled_count(&compiled, query_text);
    }

    // Fall back to JSONL format
    let store = GraphStore::load(workspace).map_err(|e| e)?;

    // Parse query into simple commands
    let query = parse_query(query_text);

    match query {
        Query::Entities { label, filter } => {
            let entities: Vec<_> = store.get_entities(&label).into_iter().cloned().collect();
            let filtered: Vec<_> = if let Some((key, value)) = filter {
                entities
                    .into_iter()
                    .filter(|e| e.properties.get(&key).map(|v| v == &value).unwrap_or(false))
                    .collect()
            } else {
                entities
            };
            Ok(filtered.len())
        }
        Query::Neighbors {
            id,
            relation_filter,
        } => {
            let neighbors = store.neighbors(&id);
            // Convert neighbors to nodes for formatting
            let mut nodes: Vec<_> = neighbors
                .iter()
                .map(|(nid, label)| crate::storage::Node {
                    id: nid.clone(),
                    label: label.clone(),
                    properties: std::collections::HashMap::new(),
                })
                .collect();

            // Apply relation filter if specified
            if let Some(rel) = relation_filter {
                nodes.retain(|n| n.label == rel);
            }
            Ok(nodes.len())
        }
        Query::Path(from, to) => {
            match store.find_path(&from, &to) {
                Some(_path) => Ok(1), // 1 path found
                None => Ok(0),        // No path found
            }
        }
        Query::MultipleEntities(labels) => {
            let mut count = 0;
            for label in labels {
                let entities: Vec<_> = store.get_entities(&label).into_iter().cloned().collect();
                count += entities.len();
            }
            Ok(count)
        }
        Query::Unknown(q) => Err(format!("Unknown query type: {}", q)),
    }
}

/// Run count query on compiled binary (O(1) with pre-computed indices)
fn run_compiled_count(
    compiled: &crate::CompiledWorkspace,
    query_text: &str,
) -> Result<usize, String> {
    let query = parse_query(query_text);

    match query {
        Query::Entities { label, filter } => {
            let count = compiled.count_by_type(&label);
            if let Some((key, value)) = filter {
                // Need to filter by property - linear scan through compiled nodes
                let nodes = compiled.get_nodes_by_type(&label);
                Ok(nodes
                    .iter()
                    .filter(|n| n.properties.get(&key).map(|v| v == &value).unwrap_or(false))
                    .count())
            } else {
                Ok(count)
            }
        }
        Query::Neighbors {
            id,
            relation_filter,
        } => {
            let neighbors: Vec<_> = compiled.get_neighbors(&id);
            if let Some(rel) = relation_filter {
                Ok(neighbors.iter().filter(|e| e.label == rel).count())
            } else {
                Ok(neighbors.len())
            }
        }
        Query::Path(from, to) => {
            // For binary format, we need GraphStore for pathfinding
            // This is a limitation - paths require the full graph
            let store = compiled.to_graph_store();
            match store.find_path(&from, &to) {
                Some(_) => Ok(1),
                None => Ok(0),
            }
        }
        Query::MultipleEntities(labels) => {
            let mut count = 0;
            for label in labels {
                count += compiled.count_by_type(&label);
            }
            Ok(count)
        }
        Query::Unknown(q) => Err(format!("Unknown query type: {}", q)),
    }
}

#[derive(Debug)]
pub enum Query {
    Entities {
        label: String,
        filter: Option<(String, String)>,
    },
    Neighbors {
        id: String,
        relation_filter: Option<String>,
    },
    Path(String, String),
    MultipleEntities(Vec<String>),
    Unknown(String),
}

pub fn parse_query(text: &str) -> Query {
    let text_trimmed = text.trim();
    let text_lower = text_trimmed.to_lowercase();

    // Check for explicit command patterns first
    if text_lower.starts_with("entities ") {
        let rest = &text_trimmed["entities ".len()..];
        // Check for filter pattern: "entities Person where name=Alice"
        if let Some(where_pos) = rest.to_lowercase().find(" where ") {
            let label = &rest[..where_pos].trim();
            let filter_part = &rest[(where_pos + 7)..]; // 7 = " where ".len()
            if let Some(eq_pos) = filter_part.find('=') {
                let key = filter_part[..eq_pos].trim().to_string();
                let value = filter_part[eq_pos + 1..].trim().to_string();
                return Query::Entities {
                    label: label.to_string(),
                    filter: Some((key, value)),
                };
            }
        }
        // Check for multiple entities: "entities Person, Organization"
        if rest.contains(',') {
            let labels: Vec<String> = rest.split(',').map(|s| s.trim().to_string()).collect();
            return Query::MultipleEntities(labels);
        }
        Query::Entities {
            label: rest.to_string(),
            filter: None,
        }
    } else if text_lower.starts_with("neighbors ") {
        let rest = &text_trimmed["neighbors ".len()..];
        // Check for filter pattern: "neighbors Person_Alice where relation=employed_by"
        if let Some(where_pos) = rest.to_lowercase().find(" where ") {
            let id = &rest[..where_pos].trim();
            let filter_part = &rest[(where_pos + 7)..]; // 7 = " where ".len()
            if let Some(eq_pos) = filter_part.find('=') {
                let key = filter_part[..eq_pos].trim().to_string();
                let value = filter_part[eq_pos + 1..].trim().to_string();
                if key == "relation" {
                    return Query::Neighbors {
                        id: id.to_string(),
                        relation_filter: Some(value),
                    };
                }
            }
        }
        Query::Neighbors {
            id: rest.to_string(),
            relation_filter: None,
        }
    } else if text_lower.starts_with("path ") {
        let parts: Vec<&str> = text_trimmed["path ".len()..].split(" -> ").collect();
        if parts.len() == 2 {
            Query::Path(parts[0].trim().to_string(), parts[1].trim().to_string())
        } else {
            Query::Unknown(text.to_string())
        }
    } else if text_lower.starts_with("find ") || text_lower.starts_with("search ") {
        // Natural language: "find Person related to Organization"
        parse_natural_language_query(text_trimmed, &text_lower)
    } else {
        parse_natural_language_query(text_trimmed, &text_lower)
    }
}

fn parse_natural_language_query(original_text: &str, text_lower: &str) -> Query {
    // Simple keyword-based NL parsing
    // Patterns:
    // - "who works at X" -> find Person->Organization
    // - "show me all Person" -> entities Person
    // - "what is X related to" -> neighbors X

    if text_lower.contains("who") && text_lower.contains("at") {
        // Extract entity name after "at" - use original case
        let parts: Vec<&str> = original_text.split(" at ").collect();
        if parts.len() == 2 {
            let org = parts[1].trim();
            return Query::Path("Person".to_string(), org.to_string());
        }
    }

    if original_text.starts_with("show me all ") {
        let rest = &original_text["show me all ".len()..];
        // Find " entities" or just use the word
        if let Some(pos) = rest.find(" entities") {
            let entity = &rest[..pos];
            return Query::Entities {
                label: entity.to_string(),
                filter: None,
            };
        }
        return Query::Entities {
            label: rest.to_string(),
            filter: None,
        };
    }

    if text_lower.contains(" all ") && text_lower.contains(" entities") {
        let parts: Vec<&str> = original_text.split(" all ").collect();
        if parts.len() == 2 {
            if let Some(entity) = parts[1].split(" entities").next() {
                return Query::Entities {
                    label: entity.to_string(),
                    filter: None,
                };
            }
        }
    }

    if text_lower.contains("related to") || text_lower.contains("relations of") {
        let entity = original_text
            .split(" related to")
            .next()
            .or_else(|| original_text.split(" relations of").next());
        if let Some(e) = entity {
            let e = e.replace("who ", "").replace("is ", "").trim().to_string();
            if !e.is_empty() {
                return Query::Neighbors {
                    id: e,
                    relation_filter: None,
                };
            }
        }
    }

    Query::Unknown(original_text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_query_entities() {
        let q = parse_query("entities Person");
        assert!(
            matches!(q, Query::Entities { label, filter } if label.to_lowercase() == "person" && filter.is_none())
        );
    }

    #[test]
    fn test_parse_query_entities_with_filter() {
        let q = parse_query("entities Person where name=Alice");
        assert!(matches!(q, Query::Entities { label, filter }
            if label == "Person" && filter == Some(("name".to_string(), "Alice".to_string()))));
    }

    #[test]
    fn test_parse_query_neighbors() {
        let q = parse_query("neighbors Person_Alice");
        assert!(matches!(q, Query::Neighbors { id, relation_filter }
            if id.to_lowercase() == "person_alice" && relation_filter.is_none()));
    }

    #[test]
    fn test_parse_query_neighbors_with_filter() {
        let q = parse_query("neighbors Person_Alice where relation=employed_by");
        assert!(matches!(q, Query::Neighbors { id, relation_filter }
            if id == "Person_Alice" && relation_filter == Some("employed_by".to_string())));
    }

    #[test]
    fn test_parse_query_path() {
        let q = parse_query("path Person_Alice -> Organization_Acme");
        assert!(
            matches!(q, Query::Path(ref a, ref b) if a.to_lowercase() == "person_alice" && b.to_lowercase() == "organization_acme")
        );
    }

    #[test]
    fn test_parse_query_multiple_entities() {
        let q = parse_query("entities Person, Organization");
        assert!(matches!(q, Query::MultipleEntities(ref labels)
            if labels == &["Person".to_string(), "Organization".to_string()]));
    }

    #[test]
    fn test_parse_natural_language_query() {
        // Test natural language patterns
        let q = parse_query("who works at Acme");
        eprintln!("Query: {:?}", q);
        assert!(
            matches!(q, Query::Path(_, _)),
            "NL query 'who works at Acme' should become a path query"
        );

        let q = parse_query("show me all Person entities");
        eprintln!("Query: {:?}", q);
        assert!(
            matches!(q, Query::Entities { label, filter } if label.to_lowercase() == "person" && filter.is_none()),
            "NL query should extract entity type"
        );
    }
}
