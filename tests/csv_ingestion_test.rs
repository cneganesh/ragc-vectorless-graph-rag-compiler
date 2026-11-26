use std::path::PathBuf;

#[test]
fn test_csv_ingestion_extracts_headers() {
    let csv_content = "id,name,email,org_id\n1,Alice,alice@acme.com,1\n2,Bob,bob@megacorp.com,2\n";
    let temp_dir = tempfile::tempdir().unwrap();
    let csv_path = temp_dir.path().join("data.csv");
    std::fs::write(&csv_path, csv_content).unwrap();

    let result = ragc::ingest::ingest_csv(&csv_path);
    assert!(result.is_ok(), "CSV ingestion should succeed: {:?}", result.err());

    let extracted = result.unwrap();
    assert!(extracted.contains("id"), "Should contain id header: {}", extracted);
    assert!(extracted.contains("name"), "Should contain name header: {}", extracted);
    assert!(extracted.contains("email"), "Should contain email header: {}", extracted);
    assert!(extracted.contains("org_id"), "Should contain org_id header: {}", extracted);
}

#[test]
fn test_csv_ingestion_handles_empty_file() {
    let temp_dir = tempfile::tempdir().unwrap();
    let csv_path = temp_dir.path().join("empty.csv");
    std::fs::write(&csv_path, "").unwrap();

    let result = ragc::ingest::ingest_csv(&csv_path);
    assert!(result.is_ok());
    assert!(result.unwrap().is_empty());
}

#[test]
fn test_csv_ingestion_extracts_rows() {
    let csv_content = "id,name,email\n1,Alice,alice@acme.com\n2,Bob,bob@megacorp.com\n3,Charlie,charlie@acme.com\n";
    let temp_dir = tempfile::tempdir().unwrap();
    let csv_path = temp_dir.path().join("data.csv");
    std::fs::write(&csv_path, csv_content).unwrap();

    let result = ragc::ingest::ingest_csv(&csv_path);
    assert!(result.is_ok(), "CSV ingestion should succeed: {:?}", result.err());

    let extracted = result.unwrap();
    assert!(extracted.contains("Alice"), "Should contain Alice: {}", extracted);
    assert!(extracted.contains("Bob"), "Should contain Bob: {}", extracted);
    assert!(extracted.contains("Charlie"), "Should contain Charlie: {}", extracted);
}