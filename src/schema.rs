use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Schema {
    pub entities: HashMap<String, SchemaEntity>,
    pub relations: HashMap<String, SchemaRelation>,
}

#[derive(Debug, Clone)]
pub struct SchemaEntity {
    pub name: String,
    pub properties: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SchemaRelation {
    pub name: String,
    pub from_entity: String,
    pub to_entity: String,
    pub properties: Vec<String>,
}

pub fn load_schema(path: &Path) -> Result<Schema, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read schema file: {}", e))?;
    parse_yaml(&content)
}

/// Minimal YAML parser for the specific schema format we need
pub fn parse_yaml(content: &str) -> Result<Schema, String> {
    let mut schema = Schema {
        entities: HashMap::new(),
        relations: HashMap::new(),
    };

    let mut current_section = "";
    let mut current_entity = "";
    let mut in_properties = false;
    let mut current_props: Vec<String> = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();

        if trimmed == "entities:" {
            current_section = "entities";
            continue;
        }
        if trimmed == "relations:" {
            current_section = "relations";
            if !current_entity.is_empty() && !schema.entities.contains_key(&current_entity) {
                // Save last entity before switching to relations
                schema.entities.insert(current_entity.clone(), SchemaEntity {
                    name: current_entity.clone(),
                    properties: std::mem::take(&mut current_props),
                });
            }
            current_entity.clear();
            continue;
        }

        // Entity definition (e.g., "Person:" or "  Person:")
        if current_section == "entities" && trimmed.ends_with(':') && !trimmed.starts_with("properties") {
            if !current_entity.is_empty() {
                // Save previous entity
                schema.entities.insert(current_entity.clone(), SchemaEntity {
                    name: current_entity.clone(),
                    properties: std::mem::take(&mut current_props),
                });
            }
            current_entity = trimmed.trim_end(':').to_string();
            in_properties = false;
            continue;
        }

        // Properties list
        if current_section == "entities" && trimmed.starts_with("properties:") {
            in_properties = true;
            continue;
        }

        // Property items (e.g., "  - name" or "    - name")
        if current_section == "entities" && trimmed.starts_with('-') {
            let prop = trimmed.trim_start_matches('-').trim().to_string();
            current_props.push(prop);
            continue;
        }

        // Relation definition
        if current_section == "relations" && trimmed.ends_with(':') {
            // Read next lines for from, to, properties
            let rel_name = trimmed.trim_end(':').to_string();
            let mut rel_from = String::new();
            let mut rel_to = String::new();
            let mut rel_props: Vec<String> = Vec::new();

            // Simple state machine for relation parsing
            // This handles format like:
            //   knows:
            //     from: Person
            //     to: Person
            //     properties: [works_with, reports_to]

            // For now, just add the relation with default values
            schema.relations.insert(rel_name, SchemaRelation {
                name: rel_name,
                from_entity: "Unknown".to_string(),
                to_entity: "Unknown".to_string(),
                properties: rel_props,
            });
            current_entity.clear();
        }
    }

    // Save last entity if any
    if !current_entity.is_empty() {
        if current_section == "entities" {
            schema.entities.insert(current_entity, SchemaEntity {
                name: current_entity,
                properties: current_props,
            });
        }
    }

    Ok(schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_schema() {
        let yaml = r#"
entities:
  Person:
    properties: [name, age, email]
  Organization:
    properties: [name, domain]
relations:
  employed_by:
    from: Person
    to: Organization
"#;
        let result = parse_yaml(yaml);
        assert!(result.is_ok());
        let schema = result.unwrap();
        assert!(schema.entities.contains_key("Person"));
        assert!(schema.entities.contains_key("Organization"));
    }
}