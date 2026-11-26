//! Tests for binary format compilation and loading

use std::path::PathBuf;
use ragc::{compile, run_with_count, CompiledWorkspace, GraphStore};
use tempfile::tempdir;

#[test]
fn test_binary_format_generated() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");

    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("test_workspace");

    // Compile
    compile(&input, &schema, &workspace).expect("compile should succeed");

    // Check .bin file exists
    let bin_path = workspace.with_extension("bin");
    assert!(bin_path.exists(), ".bin file should exist after compilation");

    // Check .rustc file exists
    let rustc_path = workspace.with_extension("rustc");
    assert!(rustc_path.exists(), ".rustc file should exist after compilation");

    // Load binary and verify
    let compiled = CompiledWorkspace::load(&bin_path).expect("load binary should succeed");

    assert_eq!(compiled.nodes.len(), 3, "Should have 3 nodes (2 Person + 1 Organization)");
    assert_eq!(compiled.count_by_type("Person"), 2, "Should have 2 Person entities");
    assert_eq!(compiled.count_by_type("Organization"), 1, "Should have 1 Organization entity");

    // Verify count matches
    let count = run_with_count(&workspace, "entities Person").expect("count should succeed");
    assert_eq!(count, 2, "Count should match");
}

#[test]
fn test_count_via_binary() {
    let input = PathBuf::from("tests/fixtures/docs/example.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");

    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("test_workspace");

    compile(&input, &schema, &workspace).expect("compile should succeed");

    // Count via binary
    let person_count = run_with_count(&workspace, "entities Person").unwrap();
    assert!(person_count >= 2, "Should find at least 2 Person entities");

    let org_count = run_with_count(&workspace, "entities Organization").unwrap();
    assert!(org_count >= 1, "Should find at least 1 Organization");

    // Count multiple types
    let multi_count = run_with_count(&workspace, "entities Person, Organization").unwrap();
    assert_eq!(multi_count, person_count + org_count, "Multi-count should sum individual counts");
}

#[test]
fn test_binary_roundtrip() {
    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("test");

    // Create a GraphStore manually
    let mut store = GraphStore::new();
    store.add_node("Person_0", "Person");
    store.add_node("Person_1", "Person");
    store.add_node("Organization_0", "Organization");
    store.add_edge("Person_0", "Organization_0", "employed_by");
    store.add_edge("Person_1", "Organization_0", "employed_by");

    // Save JSONL and binary
    store.save(&workspace).expect("save should succeed");

    // Generate binary
    use ragc::BinaryOptions;
    use ragc::compile_to_rustc;
    compile_to_rustc(&store, &workspace, &BinaryOptions::default()).expect("compile_to_rustc should succeed");

    // Load binary and verify
    let bin_path = workspace.with_extension("bin");
    let compiled = CompiledWorkspace::load(&bin_path).expect("load binary should succeed");

    assert_eq!(compiled.nodes.len(), 3);
    assert_eq!(compiled.edges.len(), 2);
    assert_eq!(compiled.count_by_type("Person"), 2);

    // Convert back to GraphStore
    let back = compiled.to_graph_store();
    assert_eq!(back.nodes.len(), 3);
    assert_eq!(back.edges.len(), 2);
}

#[test]
fn test_binary_format_structure() {
    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("test");

    let mut store = GraphStore::new();
    store.add_node("Person_0", "Person");
    store.add_edge("Person_0", "Organization_0", "employed_by");

    use ragc::BinaryOptions;
    use ragc::compile_to_rustc;
    compile_to_rustc(&store, &workspace, &BinaryOptions::default()).unwrap();

    // Read binary file and verify structure
    let bin_path = workspace.with_extension("bin");
    let data = std::fs::read(&bin_path).unwrap();

    // Magic number
    assert_eq!(&data[0..4], b"RAGC", "Magic should be RAGC");
    assert_eq!(data[4], 0x02, "Version should be 2");

    // Node count (little endian u32)
    let node_count = u32::from_le_bytes([data[5], data[6], data[7], data[8]]);
    assert_eq!(node_count, 1, "Should have 1 node");

    // Edge count
    let edge_count = u32::from_le_bytes([data[9], data[10], data[11], data[12]]);
    assert_eq!(edge_count, 1, "Should have 1 edge");
}