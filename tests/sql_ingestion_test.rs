use std::path::PathBuf;

#[test]
fn test_sql_ingestion_extracts_schema() {
    let sql_content = r#"
        CREATE TABLE users (
            id SERIAL PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            email VARCHAR(255) UNIQUE,
            org_id INTEGER REFERENCES organizations(id)
        );
        CREATE TABLE organizations (
            id SERIAL PRIMARY KEY,
            name VARCHAR(255) NOT NULL
        );
        INSERT INTO users (name, email, org_id) VALUES ('Alice', 'alice@acme.com', 1);
    "#;
    let temp_dir = tempfile::tempdir().unwrap();
    let sql_path = temp_dir.path().join("schema.sql");
    std::fs::write(&sql_path, sql_content).unwrap();

    let result = ragc::ingest::ingest_sql(&sql_path);
    assert!(result.is_ok(), "SQL ingestion should succeed: {:?}", result.err());

    let extracted = result.unwrap();
    assert!(extracted.contains("users"), "Should mention users table: {}", extracted);
    assert!(extracted.contains("organizations"), "Should mention organizations table: {}", extracted);
    assert!(extracted.contains("email"), "Should mention columns: {}", extracted);
    assert!(extracted.contains("org_id"), "Should mention foreign key column: {}", extracted);
}

#[test]
fn test_sql_ingestion_handles_empty_file() {
    let temp_dir = tempfile::tempdir().unwrap();
    let sql_path = temp_dir.path().join("empty.sql");
    std::fs::write(&sql_path, "").unwrap();

    let result = ragc::ingest::ingest_sql(&sql_path);
    assert!(result.is_ok());
    assert!(result.unwrap().is_empty());
}

#[test]
fn test_sql_ingestion_extracts_select_queries() {
    let sql_content = r#"
        SELECT u.name, o.name as org_name
        FROM users u
        JOIN organizations o ON u.org_id = o.id
        WHERE u.email LIKE '%@acme.com';
    "#;
    let temp_dir = tempfile::tempdir().unwrap();
    let sql_path = temp_dir.path().join("query.sql");
    std::fs::write(&sql_path, sql_content).unwrap();

    let result = ragc::ingest::ingest_sql(&sql_path);
    assert!(result.is_ok(), "SQL ingestion should succeed: {:?}", result.err());

    let extracted = result.unwrap();
    assert!(extracted.contains("SELECT"), "Should contain SELECT");
    assert!(extracted.contains("users") || extracted.contains("u"), "Should reference users table");
    assert!(extracted.contains("organizations") || extracted.contains("o"), "Should reference organizations table");
}