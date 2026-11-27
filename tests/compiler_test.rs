use std::path::PathBuf;

use ragc::compiler::{compile, update};
use ragc::storage::GraphStore;

#[test]
fn test_compile_generates_workspace() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let out = temp_dir.path().join("workspace");

    // Clean up previous test output
    let _ = std::fs::remove_dir_all(&out);

    let result = compile(&input, &schema, &out);
    assert!(result.is_ok(), "compile should succeed: {:?}", result.err());

    // New format: JSONL files in .rag directory
    assert!(
        out.join("nodes.jsonl").exists(),
        "nodes.jsonl should be created"
    );
    assert!(
        out.join("edges.jsonl").exists(),
        "edges.jsonl should be created"
    );
}

#[test]
fn test_update_workspace() {
    // First compile a workspace
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let temp_dir = tempfile::tempdir().unwrap();
    let workspace = temp_dir.path().join("workspace");

    // Clean up
    let _ = std::fs::remove_dir_all(&workspace);

    // Compile initial workspace
    compile(&input, &schema, &workspace).expect("initial compile should succeed");

    // Update with same input (idempotent) - workspace has schema.yaml from compile
    let result = update(&input, &workspace, None);
    assert!(result.is_ok(), "update should succeed: {:?}", result.err());

    // Verify workspace still exists
    assert!(workspace.join("nodes.jsonl").exists(), "nodes.jsonl should exist");
    assert!(workspace.join("edges.jsonl").exists(), "edges.jsonl should exist");

    // Load and verify
    let store = GraphStore::load(&workspace).expect("should load workspace");
    // Should have Person and Organization entities from the doc
    assert_eq!(store.nodes.len(), 5);
    assert_eq!(store.edges.len(), 3, "Replaying the import must not duplicate edges");
}
