use std::path::PathBuf;
use ragc::{compile, run, run_with_count, parse_query, Query, GraphStore, OutputFormat};

/// Helper to create a test workspace with specific nodes
fn create_test_workspace_with_nodes(nodes: Vec<(String, String)>, edges: Vec<(String, String, String)>, temp_dir: &std::path::Path) -> std::path::PathBuf {
    let mut store = GraphStore::new();

    for (id, label) in nodes {
        store.add_node(&id, &label);
    }

    for (from, to, label) in edges {
        store.add_edge(&from, &to, &label);
    }

    store.save(temp_dir).expect("Failed to save workspace");
    temp_dir.to_path_buf()
}

/// Helper to compile and return workspace path
fn compile_test_workspace(input: &PathBuf, schema: &PathBuf, temp_dir: &tempfile::TempDir) -> std::path::PathBuf {
    let out = temp_dir.path().join("workspace");
    compile(input, schema, &out).expect("compile should succeed");
    out
}

// =============================================================================
// Test 1: Count returns correct number of entity results
// =============================================================================

#[test]
fn test_count_returns_correct_number_of_entities() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // "entities Person" should return count of all Persons
    let result = run_with_count(&workspace, "entities Person");
    assert!(result.is_ok(), "Query should succeed: {:?}", result.err());

    let count = result.unwrap();
    // The example.txt has: Alice, Bob, Charlie (3 Persons)
    assert!(count >= 3, "Should have at least 3 Person entities, got {}", count);

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

#[test]
fn test_count_returns_exact_count_from_json_output() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // Run with Text output to get actual entities
    let text_result = run(&workspace, "entities Person", OutputFormat::Text);
    assert!(text_result.is_ok());
    let text = text_result.unwrap();

    // Count actual entity lines in text output (lines starting with "  - ")
    let entity_lines: Vec<&str> = text.lines()
        .filter(|l| l.trim_start().starts_with("-") && l.contains(":"))
        .collect();
    let expected_count = entity_lines.len();

    // Now get the count via run_with_count
    let count_result = run_with_count(&workspace, "entities Person");
    assert!(count_result.is_ok());
    let count = count_result.unwrap();

    assert_eq!(count, expected_count,
        "run_with_count ({}) should match text output entity count ({})",
        count, expected_count);

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

// =============================================================================
// Test 2: Count works with filtered queries
// =============================================================================

#[test]
fn test_count_with_filter() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // "entities Person where name=Alice" should return count of 1 (or 0 if no match)
    let result = run_with_count(&workspace, "entities Person where name=Alice");
    assert!(result.is_ok(), "Filtered query should succeed: {:?}", result.err());

    let count = result.unwrap();
    assert!(count <= 1, "Should have at most 1 match, got {}", count);

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

#[test]
fn test_count_filter_no_match() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // Query for non-existent entity should return 0
    let result = run_with_count(&workspace, "entities Person where name=NonExistentName12345");
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), 0, "Non-existent filter should return 0");

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

// =============================================================================
// Test 3: Count works with multi-entity queries
// =============================================================================

#[test]
fn test_count_with_multi_entity_query() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // "entities Person, Organization" should count both entity types
    let result = run_with_count(&workspace, "entities Person, Organization");
    assert!(result.is_ok(), "Multi-entity query should succeed: {:?}", result.err());

    let count = result.unwrap();
    // Should have Persons + Organizations
    assert!(count >= 3, "Should have at least 3 total entities (3 Person + 1 Org), got {}", count);

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

#[test]
fn test_count_multi_entity_sum() {
    // Create a controlled test workspace
    let temp_dir = std::path::PathBuf::from("tests/fixtures/temp_count_test_multi");
    let _ = std::fs::remove_dir_all(&temp_dir);

    let workspace = create_test_workspace_with_nodes(
        vec![
            ("Person_1".to_string(), "Person".to_string()),
            ("Person_2".to_string(), "Person".to_string()),
            ("Organization_1".to_string(), "Organization".to_string()),
        ],
        vec![
            ("Person_1".to_string(), "Organization_1".to_string(), "employed_by".to_string()),
        ],
        &temp_dir
    );

    // Count all Person entities: should be 2
    let person_count = run_with_count(&workspace, "entities Person").unwrap();
    assert_eq!(person_count, 2, "Person count should be 2");

    // Count all Organization entities: should be 1
    let org_count = run_with_count(&workspace, "entities Organization").unwrap();
    assert_eq!(org_count, 1, "Organization count should be 1");

    // Count both: should be 3 (2 + 1)
    let multi_count = run_with_count(&workspace, "entities Person, Organization").unwrap();
    assert_eq!(multi_count, 3, "Multi-entity count should be 3 (2 + 1)");

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// =============================================================================
// Test 4: Count doesn't affect the underlying data
// =============================================================================

#[test]
fn test_count_does_not_modify_data_after_query() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // Get initial count
    let initial_count = run_with_count(&workspace, "entities Person").unwrap();

    // Run multiple count queries - should all return same result
    for i in 0..5 {
        let count = run_with_count(&workspace, "entities Person").unwrap();
        assert_eq!(count, initial_count,
            "Count should be consistent across query #{}", i + 1);
    }

    // Verify workspace data is unchanged by reading nodes file
    let nodes_content = std::fs::read_to_string(&workspace.join("nodes.jsonl")).unwrap();
    let final_count = nodes_content.lines().filter(|l| l.contains(r#""label":"Person""#)).count();
    assert_eq!(final_count, initial_count, "Node file should have same count");

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

#[test]
fn test_count_does_not_affect_neighbors_or_paths() {
    let temp_dir = std::path::PathBuf::from("tests/fixtures/temp_count_test_data_integrity");
    let _ = std::fs::remove_dir_all(&temp_dir);

    let workspace = create_test_workspace_with_nodes(
        vec![
            ("Person_Alice".to_string(), "Person".to_string()),
            ("Person_Bob".to_string(), "Person".to_string()),
            ("Organization_Acme".to_string(), "Organization".to_string()),
        ],
        vec![
            ("Person_Alice".to_string(), "Organization_Acme".to_string(), "employed_by".to_string()),
            ("Person_Bob".to_string(), "Organization_Acme".to_string(), "employed_by".to_string()),
        ],
        &temp_dir
    );

    // Get counts
    let person_count = run_with_count(&workspace, "entities Person").unwrap();
    assert_eq!(person_count, 2);

    let neighbor_count = run_with_count(&workspace, "neighbors Organization_Acme").unwrap();
    assert_eq!(neighbor_count, 2);

    // Get path count - should find at least one valid path
    let path_result = run_with_count(&workspace, "path Person_Alice Organization_Acme").unwrap();
    assert_eq!(path_result, 1, "Should find 1 path");

    // Verify counts are still correct after path query
    assert_eq!(run_with_count(&workspace, "entities Person").unwrap(), person_count);
    assert_eq!(run_with_count(&workspace, "neighbors Organization_Acme").unwrap(), neighbor_count);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// =============================================================================
// Additional edge case tests
// =============================================================================

#[test]
fn test_count_empty_result() {
    let temp_dir = std::path::PathBuf::from("tests/fixtures/temp_count_test_empty");
    let _ = std::fs::remove_dir_all(&temp_dir);

    // Create empty workspace
    let mut store = GraphStore::new();
    store.save(&temp_dir).unwrap();
    let workspace = temp_dir.clone();

    // Query non-existent entity should return 0
    let result = run_with_count(&workspace, "entities Person").unwrap();
    assert_eq!(result, 0, "Empty workspace should return 0");

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_count_json_output_consistency() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    // Get count via run_with_count
    let count = run_with_count(&workspace, "entities Person").unwrap();

    // Get count via JSON output and parse
    let json_result = run(&workspace, "entities Person", OutputFormat::Json).unwrap();
    let json_array: serde_json::Value = serde_json::from_str(&json_result).unwrap();
    assert!(json_array.is_array());

    let json_count = json_array.as_array().unwrap().len();
    assert_eq!(count, json_count, "JSON array length should match run_with_count result");

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}

#[test]
fn test_count_neighbors_with_filter() {
    let temp_dir = std::path::PathBuf::from("tests/fixtures/temp_count_test_neighbors");
    let _ = std::fs::remove_dir_all(&temp_dir);

    let workspace = create_test_workspace_with_nodes(
        vec![
            ("Person_1".to_string(), "Person".to_string()),
            ("Person_2".to_string(), "Person".to_string()),
            ("Organization_1".to_string(), "Organization".to_string()),
        ],
        vec![
            ("Person_1".to_string(), "Organization_1".to_string(), "employed_by".to_string()),
            ("Person_2".to_string(), "Organization_1".to_string(), "employed_by".to_string()),
        ],
        &temp_dir
    );

    // Count all neighbors of Organization_1 (should be 2 Persons)
    let all_neighbors = run_with_count(&workspace, "neighbors Organization_1").unwrap();
    assert_eq!(all_neighbors, 2);

    // Count neighbors with relation filter (same result since both are employed_by)
    let filtered_neighbors = run_with_count(&workspace, "neighbors Organization_1 where relation=employed_by").unwrap();
    assert_eq!(filtered_neighbors, 2);

    let store = GraphStore::load(&workspace).unwrap();
    ragc::compile_to_rustc(&store, &workspace, &ragc::BinaryOptions::default()).unwrap();
    assert_eq!(
        run_with_count(&workspace, "neighbors Organization_1 where relation=employed_by").unwrap(),
        filtered_neighbors
    );
    let _ = std::fs::remove_file(workspace.with_extension("bin"));
    let _ = std::fs::remove_file(workspace.with_extension("rustc"));

    // Count with non-existent relation filter should return 0
    let no_match = run_with_count(&workspace, "neighbors Organization_1 where relation=nonexistent_relation").unwrap();
    assert_eq!(no_match, 0);

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_count_path_fallback() {
    let temp_dir = std::path::PathBuf::from("tests/fixtures/temp_count_test_path");
    let _ = std::fs::remove_dir_all(&temp_dir);

    let workspace = create_test_workspace_with_nodes(
        vec![
            ("Person".to_string(), "Person".to_string()),
            ("Organization".to_string(), "Organization".to_string()),
        ],
        vec![
            ("Person".to_string(), "Organization".to_string(), "employed_by".to_string()),
        ],
        &temp_dir
    );

    // Path found: should return 1
    let path_result = run_with_count(&workspace, "path Person Organization").unwrap();
    assert_eq!(path_result, 1, "Found path should return count 1");

    // Path not found: should return 0
    let no_path_result = run_with_count(&workspace, "path Organization Person").unwrap();
    assert_eq!(no_path_result, 0, "Non-existent path should return count 0");

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// =============================================================================
// Integration tests for CLI --count flag behavior
// =============================================================================

#[test]
fn test_count_cli_output_format() {
    // Verify that run_with_count returns a simple integer that can be printed
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = compile_test_workspace(&input, &schema, &temp_dir);

    let count = run_with_count(&workspace, "entities Person").unwrap();

    // The count should be a simple number that can be output as: "Count: X" or just "X"
    // This is what main.rs does: println!("{}", count);
    assert!(count > 0, "Should have some count for output");

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);
}