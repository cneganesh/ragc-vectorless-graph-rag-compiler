use std::path::Path;

use crate::storage::GraphStore;

pub fn run(workspace: &Path, query_text: &str) -> Result<String, String> {
    let store = GraphStore::load(workspace).map_err(|e| e)?;

    // Parse query into simple commands
    let query = parse_query(query_text);

    match query {
        Query::Entities(label) => {
            let entities = store.get_entities(&label);
            if entities.is_empty() {
                Ok(format!("No entities found with label '{}'", label))
            } else {
                let output: Vec<String> = entities.iter()
                    .map(|e| format!("  - {}: {:?}", e.id, e.properties))
                    .collect();
                Ok(format!("Entities '{}':\n{}", label, output.join("\n")))
            }
        }
        Query::Neighbors(id) => {
            let neighbors = store.neighbors(&id);
            if neighbors.is_empty() {
                Ok(format!("No neighbors found for '{}'", id))
            } else {
                let output: Vec<String> = neighbors.iter()
                    .map(|(nid, label)| format!("  - {} ({})", nid, label))
                    .collect();
                Ok(format!("Neighbors of '{}':\n{}", id, output.join("\n")))
            }
        }
        Query::Path(from, to) => {
            match store.find_path(&from, &to) {
                Some(path) => Ok(format!("Path from {} to {}: {}", from, to, path.join(" -> "))),
                None => Ok(format!("No path found from '{}' to '{}'", from, to)),
            }
        }
        Query::Unknown(q) => {
            Err(format!("Unknown query type: {}", q))
        }
    }
}

#[derive(Debug)]
enum Query {
    Entities(String),
    Neighbors(String),
    Path(String, String),
    Unknown(String),
}

fn parse_query(text: &str) -> Query {
    let text_lower = text.trim().to_lowercase();

    // Check for explicit command patterns first
    if text_lower.starts_with("entities ") {
        Query::Entities(text["entities ".len()..].trim().to_string())
    } else if text_lower.starts_with("neighbors ") {
        Query::Neighbors(text["neighbors ".len()..].trim().to_string())
    } else if text_lower.starts_with("path ") {
        let parts: Vec<&str> = text["path ".len()..].split(" -> ").collect();
        if parts.len() == 2 {
            Query::Path(parts[0].trim().to_string(), parts[1].trim().to_string())
        } else {
            Query::Unknown(text.to_string())
        }
    } else if text_lower.starts_with("find ") || text_lower.starts_with("search ") {
        // Natural language: "find Person related to Organization"
        parse_natural_language_query(&text_lower)
    } else {
        parse_natural_language_query(&text_lower)
    }
}

fn parse_natural_language_query(text: &str) -> Query {
    // Simple keyword-based NL parsing
    // Patterns:
    // - "who works at X" -> find Person->Organization
    // - "show me all Person" -> entities Person
    // - "what is X related to" -> neighbors X

    if text.contains("who") && text.contains("at") {
        // Extract entity name after "at"
        let parts: Vec<&str> = text.split(" at ").collect();
        if parts.len() == 2 {
            let org = parts[1].trim();
            return Query::Path("Person".to_string(), org.to_string());
        }
    }

    if text.starts_with("show me all ") {
        let rest = &text["show me all ".len()..];
        // Find " entities" or just use the word
        if let Some(pos) = rest.find(" entities") {
            let entity = &rest[..pos];
            return Query::Entities(entity.to_string());
        }
        return Query::Entities(rest.to_string());
    }

    if text.contains("all ") && text.contains(" entities") {
        let parts: Vec<&str> = text.split(" all ").collect();
        if parts.len() == 2 {
            if let Some(entity) = parts[1].split(" entities").next() {
                return Query::Entities(entity.to_string());
            }
        }
    }

    if text.contains("related to") || text.contains("relations of") {
        let entity = text.split("related to").nth(0).or_else(|| text.split("relations of").nth(0));
        if let Some(e) = entity {
            let e = e.replace("who ", "").replace("is ", "").trim().to_string();
            if !e.is_empty() {
                return Query::Neighbors(e);
            }
        }
    }

    Query::Unknown(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Edge, GraphStore, Node};
    use std::collections::HashMap;
    use tempfile::tempdir;

    #[test]
    fn test_parse_query_entities() {
        let q = parse_query("entities Person");
        assert!(matches!(q, Query::Entities(ref s) if s.to_lowercase() == "person"));
    }

    #[test]
    fn test_parse_query_neighbors() {
        let q = parse_query("neighbors Person_Alice");
        assert!(matches!(q, Query::Neighbors(ref s) if s.to_lowercase() == "person_alice"));
    }

    #[test]
    fn test_parse_query_path() {
        let q = parse_query("path Person_Alice -> Organization_Acme");
        assert!(matches!(q, Query::Path(ref a, ref b) if a.to_lowercase() == "person_alice" && b.to_lowercase() == "organization_acme"));
    }

    #[test]
    fn test_parse_natural_language_query() {
        // Test natural language patterns
        let q = parse_query("who works at Acme");
        eprintln!("Query: {:?}", q);
        assert!(matches!(q, Query::Path(_, _)), "NL query 'who works at Acme' should become a path query");

        let q = parse_query("show me all Person entities");
        eprintln!("Query: {:?}", q);
        assert!(matches!(q, Query::Entities(ref s) if s.to_lowercase() == "person"), "NL query should extract entity type");
    }
}