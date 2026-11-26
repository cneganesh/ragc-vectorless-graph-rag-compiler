use ragc::storage::Node;
use std::collections::HashMap;

fn node(id: &str, label: &str, props: &[(&str, &str)]) -> Node {
    let mut properties = HashMap::new();
    for (k, v) in props {
        properties.insert(k.to_string(), v.to_string());
    }
    Node {
        id: id.to_string(),
        label: label.to_string(),
        properties,
    }
}

#[test]
fn test_parse_query_with_filter() {
    // "entities Person where name=Alice"
    let q = ragc::query::parse_query("entities Person where name=Alice");
    assert!(matches!(q, ragc::query::Query::Entities { label, filter }
        if label == "Person" && filter == Some(("name".to_string(), "Alice".to_string()))));
}

#[test]
fn test_parse_query_relationship_filter() {
    // "neighbors Person_Alice where relation=employed_by"
    let q = ragc::query::parse_query("neighbors Person_Alice where relation=employed_by");
    assert!(matches!(q, ragc::query::Query::Neighbors { id, relation_filter }
        if id == "Person_Alice" && relation_filter == Some("employed_by".to_string())));
}

#[test]
fn test_parse_query_multiple_entities() {
    // "entities Person, Organization"
    let q = ragc::query::parse_query("entities Person, Organization");
    assert!(matches!(q, ragc::query::Query::MultipleEntities(ref labels)
        if labels == &["Person".to_string(), "Organization".to_string()]));
}

#[test]
fn test_parse_query_entities_no_filter() {
    // "entities Person" (no filter)
    let q = ragc::query::parse_query("entities Person");
    assert!(matches!(q, ragc::query::Query::Entities { label, filter }
        if label == "Person" && filter.is_none()));
}

#[test]
fn test_parse_query_neighbors_no_filter() {
    // "neighbors Person_Alice" (no filter)
    let q = ragc::query::parse_query("neighbors Person_Alice");
    assert!(matches!(q, ragc::query::Query::Neighbors { id, relation_filter }
        if id == "Person_Alice" && relation_filter.is_none()));
}