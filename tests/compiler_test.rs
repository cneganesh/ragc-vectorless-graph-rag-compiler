use std::path::PathBuf;

use ragc::compiler::compile;

#[test]
fn test_compile_generates_workspace() {
    let input = PathBuf::from("tests/fixtures/docs");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let out = PathBuf::from("tests/fixtures/out");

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
