//! Tests for Office document ingestion (DOCX, XLSX, PPTX)

use ragc::{compile, ingest_office, run_with_count};
use std::io::Write;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn test_docx_ingestion() {
    // Create a minimal DOCX file for testing
    // A DOCX is a ZIP file with specific structure
    // For now, we'll skip this if office_oxide is not available

    #[cfg(feature = "office_oxide")]
    {
        let temp_dir = tempdir().unwrap();
        let docx_path = temp_dir.path().join("test.docx");

        // Create a minimal DOCX using office_oxide
        use office_oxide::Document;

        let mut doc = Document::create(office_oxide::DocumentFormat::Docx);
        doc.set_content("Alice is a Person who works at Acme Corp.");

        let mut file = std::fs::File::create(&docx_path).unwrap();
        doc.write_to(&mut file).unwrap();

        // Try to extract text
        let content = ingest_office(&docx_path).unwrap();
        assert!(content.contains("Person") || content.contains("Person"));
    }
}

#[test]
fn test_pptx_ingestion() {
    #[cfg(feature = "office_oxide")]
    {
        let temp_dir = tempdir().unwrap();
        let pptx_path = temp_dir.path().join("test.pptx");

        use office_oxide::Document;

        let mut doc = Document::create(office_oxide::DocumentFormat::Pptx);
        doc.set_content("Alice is a Person employed by MegaCorp.");

        let mut file = std::fs::File::create(&pptx_path).unwrap();
        doc.write_to(&mut file).unwrap();

        let content = ingest_office(&pptx_path).unwrap();
        assert!(content.contains("Person") || content.contains("Megacorp"));
    }
}

#[test]
#[cfg(feature = "office_oxide")]
fn test_office_compile() {
    // Create a test DOCX with entity mentions
    let temp_dir = tempdir().unwrap();
    let docx_path = temp_dir.path().join("entities.docx");
    let schema_path = PathBuf::from("tests/fixtures/schema.yaml");
    let output_path = temp_dir.path().join("output");

    // Create DOCX
    use office_oxide::Document;

    let mut doc = Document::create(office_oxide::DocumentFormat::Docx);
    doc.set_content("Alice is a Person who works at Acme Corp, an Organization.\nBob is a Person employed by MegaCorp.");

    let mut file = std::fs::File::create(&docx_path).unwrap();
    doc.write_to(&mut file).unwrap();

    // Compile
    let result = compile(&docx_path, &schema_path, &output_path);

    // Should succeed
    if let Err(e) = result {
        eprintln!("Compile error: {}", e);
    }
    assert!(result.is_ok(), "Compilation should succeed");

    // Query the compiled workspace
    let count = run_with_count(&output_path, "entities Person");
    assert!(count.is_ok(), "Query should succeed");

    let person_count = count.unwrap();
    assert!(person_count >= 2, "Should find at least 2 Person entities");
}
