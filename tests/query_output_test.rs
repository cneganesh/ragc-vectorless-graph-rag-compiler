use std::collections::HashMap;

fn node(id: &str, label: &str, props: &[(&str, &str)]) -> ragc::storage::Node {
    let mut properties = HashMap::new();
    for (k, v) in props {
        properties.insert(k.to_string(), v.to_string());
    }
    ragc::storage::Node {
        id: id.to_string(),
        label: label.to_string(),
        properties,
    }
}

#[test]
fn test_output_format_json() {
    // Test JSON output format for nodes
    let nodes = vec![
        node("Person_1", "Person", &[("name", "Alice"), ("age", "30")]),
        node("Person_2", "Person", &[("name", "Bob")]),
    ];

    let result = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Json);
    assert!(result.is_ok(), "JSON formatting should succeed: {:?}", result.err());

    let json = result.unwrap();
    assert!(json.contains("Person_1"), "Should contain node id: {}", json);
    assert!(json.contains("Alice"), "Should contain property value: {}", json);
    assert!(json.contains("age"), "Should contain property key: {}", json);

    // Should be valid JSON
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed.is_array(), "Should be JSON array");
    assert_eq!(parsed.as_array().unwrap().len(), 2, "Should have 2 nodes");
}

#[test]
fn test_output_format_csv() {
    let nodes = vec![
        node("Person_1", "Person", &[("name", "Alice"), ("age", "30")]),
        node("Person_2", "Person", &[("name", "Bob")]),
    ];

    let result = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Csv);
    assert!(result.is_ok(), "CSV formatting should succeed: {:?}", result.err());

    let csv = result.unwrap();
    // Properties order may vary (HashMap), so check for presence
    assert!(csv.contains("id,label"), "Should have id,label in header: {}", csv);
    assert!(csv.contains("name"), "Should have name in header: {}", csv);
    assert!(csv.contains("age"), "Should have age in header: {}", csv);
    assert!(csv.contains("Person_1,Person"), "Should contain first row: {}", csv);
    assert!(csv.contains("Alice"), "Should contain Alice: {}", csv);
    assert!(csv.contains("30"), "Should contain age 30: {}", csv);
    assert!(csv.contains("Person_2,Person"), "Should contain second row: {}", csv);
    assert!(csv.contains("Bob"), "Should contain Bob: {}", csv);
}

#[test]
fn test_output_format_markdown() {
    let nodes = vec![
        node("Person_1", "Person", &[("name", "Alice"), ("age", "30")]),
    ];

    let result = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Markdown);
    assert!(result.is_ok(), "Markdown formatting should succeed: {:?}", result.err());

    let md = result.unwrap();
    // Check for basic markdown table structure (order may vary due to HashMap)
    assert!(md.contains("id") && md.contains("label"), "Should have id and label columns: {}", md);
    assert!(md.contains("name") && md.contains("age"), "Should have name and age columns: {}", md);
    assert!(md.contains("Person_1"), "Should contain node id: {}", md);
    assert!(md.contains("Person"), "Should contain label: {}", md);
    assert!(md.contains("Alice"), "Should contain name value: {}", md);
    assert!(md.contains("30"), "Should contain age value: {}", md);
}

#[test]
fn test_output_format_text() {
    let nodes = vec![
        node("Person_1", "Person", &[("name", "Alice")]),
    ];

    let result = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Text);
    assert!(result.is_ok(), "Text formatting should succeed: {:?}", result.err());

    let text = result.unwrap();
    assert!(text.contains("Person_1"), "Should contain node id: {}", text);
    assert!(text.contains("Alice"), "Should contain property: {}", text);
}

#[test]
fn test_output_format_empty_nodes() {
    let nodes = vec![];

    for format in [
        ragc::query_output::OutputFormat::Json,
        ragc::query_output::OutputFormat::Csv,
        ragc::query_output::OutputFormat::Markdown,
        ragc::query_output::OutputFormat::Text,
    ] {
        let result = ragc::query_output::format_nodes(&nodes, format);
        assert!(result.is_ok(), "Empty nodes should succeed for {:?}: {:?}", format, result.err());
    }

    // JSON should be empty array
    let json = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Json).unwrap();
    assert_eq!(json.trim(), "[]");

    // CSV should be just header
    let csv = ragc::query_output::format_nodes(&nodes, ragc::query_output::OutputFormat::Csv).unwrap();
    assert!(csv.contains("id,label"));
}