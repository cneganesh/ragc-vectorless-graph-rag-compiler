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
    let text = text.trim().to_lowercase();

    if text.starts_with("entities ") {
        Query::Entities(text["entities ".len()..].trim().to_string())
    } else if text.starts_with("neighbors ") {
        Query::Neighbors(text["neighbors ".len()..].trim().to_string())
    } else if text.starts_with("path ") {
        let parts: Vec<&str> = text["path ".len()..].split(" -> ").collect();
        if parts.len() == 2 {
            Query::Path(parts[0].trim().to_string(), parts[1].trim().to_string())
        } else {
            Query::Unknown(text)
        }
    } else {
        Query::Unknown(text)
    }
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
}