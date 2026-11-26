use std::path::PathBuf;
use ragc::compiler::compile;

#[test]
fn test_financial_report_extraction() {
    let input = PathBuf::from("tests/fixtures/docs/financial_report_sample.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");
    let out = PathBuf::from("tests/fixtures/out_finance_test");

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

    // Verify content
    let nodes_content = std::fs::read_to_string(&out.join("nodes.jsonl")).unwrap();
    assert!(nodes_content.contains("Person"), "Should extract Person entity");
    assert!(nodes_content.contains("Organization"), "Should extract Organization entity");
}