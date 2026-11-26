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
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read schema file: {}", e))?;
    let schema = parse_yaml(&content)?;
    validate_schema(&schema)?;
    Ok(schema)
}

/// Validate schema: check for duplicate entities, undefined relations
pub fn validate_schema(schema: &Schema) -> Result<(), String> {
    // Check for empty schema
    if schema.entities.is_empty() && schema.relations.is_empty() {
        // Empty schema is valid - will produce empty graph
        return Ok(());
    }

    // Check that all relations reference existing entities
    for (rel_name, rel) in &schema.relations {
        if !schema.entities.contains_key(&rel.from_entity) {
            return Err(format!(
                "Relation '{}' references undefined entity '{}'",
                rel_name, rel.from_entity
            ));
        }
        if !schema.entities.contains_key(&rel.to_entity) {
            return Err(format!(
                "Relation '{}' references undefined entity '{}'",
                rel_name, rel.to_entity
            ));
        }
    }

    Ok(())
}

/// Minimal YAML parser for the specific schema format we need
pub fn parse_yaml(content: &str) -> Result<Schema, String> {
    let mut schema = Schema {
        entities: HashMap::new(),
        relations: HashMap::new(),
    };

    let mut current_section = "";
    let mut current_entity = String::new();
    let mut current_rel_from = String::new();
    let mut current_rel_to = String::new();
    let mut current_rel_props: Vec<String> = Vec::new();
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
                schema.entities.insert(
                    current_entity.clone(),
                    SchemaEntity {
                        name: current_entity.clone(),
                        properties: std::mem::take(&mut current_props),
                    },
                );
            }
            current_entity.clear();
            continue;
        }

        // Entity definition (e.g., "Person:" or "  Person:")
        if current_section == "entities"
            && trimmed.ends_with(':')
            && !trimmed.starts_with("properties")
        {
            if !current_entity.is_empty() {
                // Save previous entity
                schema.entities.insert(
                    current_entity.clone(),
                    SchemaEntity {
                        name: current_entity.clone(),
                        properties: std::mem::take(&mut current_props),
                    },
                );
            }
            current_entity = trimmed.trim_end_matches(':').to_string();
            continue;
        }

        // Properties list (inline: properties: [name, age] or block: properties:\n  - name)
        if current_section == "entities" && trimmed.starts_with("properties:") {
            let rest = trimmed.trim_start_matches("properties:").trim();
            if rest.starts_with('[') && rest.ends_with(']') {
                let inner = &rest[1..rest.len() - 1];
                current_props = inner.split(',').map(|s| s.trim().to_string()).collect();
                continue;
            } else if rest.is_empty() {
                continue;
            }
        }

        // Property items (e.g., "  - name" or "    - name")
        if current_section == "entities" && trimmed.starts_with('-') {
            let prop = trimmed.trim_start_matches('-').trim().to_string();
            current_props.push(prop);
            continue;
        }

        // Relation definition — need following lines to parse from/to/properties
        if current_section == "relations"
            && trimmed.ends_with(':')
            && !trimmed.starts_with("properties")
        {
            // Save previous relation if any
            if !current_entity.is_empty() {
                schema.relations.insert(
                    current_entity.clone(),
                    SchemaRelation {
                        name: current_entity.clone(),
                        from_entity: current_rel_from.clone(),
                        to_entity: current_rel_to.clone(),
                        properties: current_rel_props.clone(),
                    },
                );
            }
            current_entity = trimmed.trim_end_matches(':').to_string();
            current_rel_from.clear();
            current_rel_to.clear();
            current_rel_props.clear();
            continue;
        }

        // Relation fields: from, to, properties
        if current_section == "relations" && !current_entity.is_empty() {
            if let Some(rest) = trimmed.strip_prefix("from:") {
                current_rel_from = rest.trim().to_string();
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("to:") {
                current_rel_to = rest.trim().to_string();
                continue;
            }
            if trimmed.starts_with("properties:") {
                let rest = trimmed.trim_start_matches("properties:").trim();
                if rest.starts_with('[') && rest.ends_with(']') {
                    let inner = &rest[1..rest.len() - 1];
                    current_rel_props = inner.split(',').map(|s| s.trim().to_string()).collect();
                }
                continue;
            }
        }
    }

    // Save last entity if any
    if !current_entity.is_empty() {
        if current_section == "entities" {
            schema.entities.insert(
                current_entity.clone(),
                SchemaEntity {
                    name: current_entity.clone(),
                    properties: current_props,
                },
            );
        } else if current_section == "relations" {
            schema.relations.insert(
                current_entity.clone(),
                SchemaRelation {
                    name: current_entity.clone(),
                    from_entity: current_rel_from.clone(),
                    to_entity: current_rel_to.clone(),
                    properties: current_rel_props.clone(),
                },
            );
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

    #[test]
    fn test_validate_schema_valid() {
        let yaml = r#"
entities:
  Person:
    properties: [name]
relations:
  employed_by:
    from: Person
    to: Person
"#;
        let result = parse_yaml(yaml);
        assert!(result.is_ok());
        let schema = result.unwrap();
        assert!(validate_schema(&schema).is_ok());
    }

    #[test]
    fn test_validate_schema_undefined_relation() {
        let yaml = r#"
entities:
  Person:
    properties: [name]
relations:
  employed_by:
    from: Person
    to: Organization
"#;
        let result = parse_yaml(yaml);
        assert!(result.is_ok());
        let schema = result.unwrap();
        eprintln!("Entities: {:?}", schema.entities.keys().collect::<Vec<_>>());
        eprintln!(
            "Relations: {:?}",
            schema.relations.keys().collect::<Vec<_>>()
        );
        for (name, rel) in &schema.relations {
            eprintln!(
                "Relation {}: from={}, to={}",
                name, rel.from_entity, rel.to_entity
            );
        }
        assert!(validate_schema(&schema).is_err());
        let err = validate_schema(&schema).unwrap_err();
        assert!(err.contains("undefined entity"));
    }
}
