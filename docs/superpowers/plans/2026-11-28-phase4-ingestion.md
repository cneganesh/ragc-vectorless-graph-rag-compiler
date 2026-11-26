# Phase 4: PDF and SQL Ingestion Improvements Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement robust PDF text extraction using pdfium and SQL ingestion for schema/query extraction in ragc Zero-LLM RAG compiler

**Architecture:** Add pdfium-render for reliable PDF text extraction (handles ToUnicode CMap issues that lopdf fails on). Add SQL parsing using sqlparser-rs to extract table schemas and queries from SQL files.

**Tech Stack:** 
- pdfium-render (Rust bindings to Chrome's PDFium) for reliable PDF extraction
- sqlparser-rs for SQL dialect parsing
- Existing: lopdf (fallback), petgraph, clap, serde

**Spec:** This plan implements Phase 4 from docs/superpowers/plans/2026-11-28-phase3-features.md (Interfaces block)

## Global Constraints

- Use pure Rust where possible (pdfium-render is pure Rust with prebuilt binaries)
- Keep zero-LLM approach: no embeddings, no LLM calls at compile time
- Graceful fallback: if PDF extraction fails, continue with empty content
- SQL ingestion should extract: table names, column names, relationships (FK), and DML queries
- All functions return `Result<String, String>` for consistent error handling
- Maintain backward compatibility with existing API

## Review Focus

1. **PDFs with complex encodings (CMap, CID fonts)** - pdfium should extract text where lopdf fails; test with coldfusion_rag_paper.pdf
2. **Large PDFs (>100 pages)** - Memory usage should stay bounded; stream processing
3. **SQL with multiple dialects** - PostgreSQL, MySQL, SQLite syntax differences; sqlparser handles this
4. **SQL files with multiple statements** - Should extract all CREATE TABLE, INSERT, SELECT statements
5. **Empty/broken files** - Should return informative errors, not panic

---

### Task 1: Add pdfium-render dependency and PDF fallback extraction

**Files:**
- Modify: `Cargo.toml` - add pdfium-render dependency
- Modify: `src/ingest.rs` - add pdfium-based extraction with lopdf fallback
- Test: `tests/pdf_extraction_test.rs` - add tests for pdfium extraction

**Interfaces:**
- Consumes: `ingest_pdf(path: &Path) -> Result<String, String>` from existing code
- Produces: Same signature, but internally tries pdfium first, falls back to lopdf

- [ ] **Step 1: Write the failing test**

```rust
// In tests/pdf_extraction_test.rs
#[test]
fn test_pdf_extraction_with_pdfium() {
    let pdf_path = PathBuf::from("tests/fixtures/docs/coldfusion_rag_paper.pdf");
    let text = ragc::ingest::ingest_pdf_with_pdfium(&pdf_path);
    // Should succeed where lopdf failed
    assert!(text.is_ok(), "pdfium should extract text: {:?}", text.err());
    let extracted = text.unwrap();
    assert!(!extracted.is_empty(), "Should extract non-empty text");
    assert!(extracted.len() > 100, "Should extract substantial content");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_pdf_extraction_with_pdfium -- --nocapture`
Expected: FAIL - function `ingest_pdf_with_pdfium` not defined

- [ ] **Step 3: Implement PDF ingestion with pdfium fallback in `src/ingest.rs`**

Add pdfium-render to Cargo.toml. Implement `ingest_pdf_with_pdfium()` that:
1. First tries pdfium extraction (handles complex encodings)
2. Falls back to existing lopdf extraction on failure
3. Returns combined or best result

```toml
# In Cargo.toml
pdfium-render = "0.11"
```

```rust
// In src/ingest.rs
pub fn ingest_pdf(path: &Path) -> Result<String, String> {
    // Try pdfium first for better encoding support
    if let Ok(text) = try_pdfium_extraction(path) {
        if !text.is_empty() {
            return Ok(text);
        }
    }
    // Fall back to lopdf
    ingest_pdf_lopdf(path)
}

fn try_pdfium_extraction(path: &Path) -> Result<String, String> {
    let pdf = Pdfium::new(Pdfium::bind_to_system_library().unwrap())
        .map_err(|e| format!("Pdfium init failed: {:?}", e))?;
    let document = pdf.load_pdf_from_file(path, None)
        .map_err(|e| format!("Failed to load PDF: {:?}", e))?;
    let pages = document.pages().map_err(|e| format!("Failed to get pages: {:?}", e))?;
    
    let mut text = String::new();
    for page in pages {
        let page_text = page.text().map_err(|e| format!("Text extraction failed: {:?}", e))?;
        text.push_str(&page_text);
        text.push('\n');
    }
    Ok(text)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_pdf_extraction_with_pdfium -- --nocapture`
Expected: PASS

- [ ] **Step 5: Run all tests to ensure no regressions**

Run: `cargo test --all`
Expected: All 14+ tests pass

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml src/ingest.rs tests/pdf_extraction_test.rs
git commit -m "feat: add pdfium-based PDF extraction with lopdf fallback"
```

---

### Task 2: Implement SQL ingestion

**Files:**
- Modify: `Cargo.toml` - add sqlparser-rs dependency
- Modify: `src/ingest.rs` - add `ingest_sql()` implementation
- Test: `tests/sql_ingestion_test.rs` - new test file

**Interfaces:**
- Consumes: Path to SQL file
- Produces: `Result<String, String>` - extracted text representation of schema/queries

- [ ] **Step 1: Write the failing test**

```rust
// In tests/sql_ingestion_test.rs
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
    assert!(extracted.contains("users"), "Should mention users table");
    assert!(extracted.contains("organizations"), "Should mention organizations table");
    assert!(extracted.contains("email"), "Should mention columns");
    assert!(extracted.contains("org_id"), "Should mention foreign key column");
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_sql_ingestion -- --nocapture`
Expected: FAIL - function `ingest_sql` not implemented (currently returns Err)

- [ ] **Step 3: Implement SQL ingestion in `src/ingest.rs`**

Add sqlparser to Cargo.toml. Implement `ingest_sql()` that:
1. Reads SQL file content
2. Parses with sqlparser (dialect: PostgreSQL)
3. Extracts: CREATE TABLE statements (table names, columns, types, constraints)
4. Extracts: INSERT/SELECT/UPDATE/DELETE statements
5. Returns formatted text representation for entity extraction

```toml
# In Cargo.toml
sqlparser = { version = "0.28", features = ["bigdecimal", "chrono"] }
```

```rust
// In src/ingest.rs
pub fn ingest_sql(path: &Path) -> Result<String, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read SQL file: {}", e))?;
    
    if content.trim().is_empty() {
        return Ok(String::new());
    }
    
    parse_sql_content(&content)
}

fn parse_sql_content(sql: &str) -> Result<String, String> {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;
    
    let dialect = PostgreSqlDialect {};
    let ast = Parser::parse_sql(&dialect, sql)
        .map_err(|e| format!("SQL parse error: {}", e))?;
    
    let mut output = String::new();
    
    for statement in ast {
        match statement {
            sqlparser::ast::Statement::CreateTable(ct) => {
                output.push_str(&format!("TABLE {}\n", ct.name));
                for col in ct.columns {
                    output.push_str(&format!("  COLUMN {} {}\n", col.name, col.data_type));
                    for constraint in col.options {
                        output.push_str(&format!("    CONSTRAINT {}\n", constraint));
                    }
                }
                if let Some(constraints) = ct.constraints {
                    for constraint in constraints {
                        output.push_str(&format!("  CONSTRAINT {}\n", constraint));
                    }
                }
            }
            sqlparser::ast::Statement::Insert(insert) => {
                output.push_str(&format!("INSERT INTO {}\n", insert.table_name));
                if let Some(columns) = insert.columns {
                    for col in columns {
                        output.push_str(&format!("  COLUMN {}\n", col));
                    }
                }
            }
            sqlparser::ast::Statement::Query(query) => {
                if let sqlparser::ast::SetExpr::Select(select) = *query.body {
                    output.push_str("SELECT\n");
                    for item in select.projection {
                        output.push_str(&format!("  PROJECTION {}\n", item));
                    }
                    if let Some(from) = select.from.first() {
                        if let sqlparser::ast::TableFactor::Table { name, .. } = &from.relation {
                            output.push_str(&format!("  FROM {}\n", name));
                        }
                    }
                }
            }
            _ => {
                output.push_str(&format!("STATEMENT: {:?}\n", statement));
            }
        }
    }
    
    Ok(output)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_sql_ingestion -- --nocapture`
Expected: PASS

- [ ] **Step 5: Add fixture SQL file and integration test**

Create `tests/fixtures/docs/sample.sql` with sample schema
Add test in `tests/compiler_test.rs` to verify SQL compilation works

- [ ] **Step 6: Run all tests to ensure no regressions**

Run: `cargo test --all`
Expected: All 17+ tests pass

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml src/ingest.rs tests/sql_ingestion_test.rs tests/fixtures/docs/sample.sql tests/compiler_test.rs
git commit -m "feat: implement SQL ingestion with schema and query extraction"
```

---

### Task 3: Improve CSV ingestion (optional enhancement)

**Files:**
- Modify: `src/ingest.rs` - add basic CSV parsing
- Test: `tests/csv_ingestion_test.rs` - new test file

**Interfaces:**
- Consumes: Path to CSV file
- Produces: `Result<String, String>` - extracted headers and sample rows

- [ ] **Step 1: Write the failing test**

```rust
// In tests/csv_ingestion_test.rs
#[test]
fn test_csv_ingestion_extracts_headers() {
    let csv_content = "id,name,email,org_id\n1,Alice,alice@acme.com,1\n2,Bob,bob@megacorp.com,2\n";
    let temp_dir = tempfile::tempdir().unwrap();
    let csv_path = temp_dir.path().join("data.csv");
    std::fs::write(&csv_path, csv_content).unwrap();
    
    let result = ragc::ingest::ingest_csv(&csv_path);
    assert!(result.is_ok());
    let extracted = result.unwrap();
    assert!(extracted.contains("id"));
    assert!(extracted.contains("name"));
    assert!(extracted.contains("email"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_csv_ingestion -- --nocapture`
Expected: FAIL - function not implemented

- [ ] **Step 3: Implement CSV ingestion**

Add `csv = "1.3"` to Cargo.toml. Implement `ingest_csv()` that reads headers and first N rows.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_csv_ingestion -- --nocapture`
Expected: PASS

- [ ] **Step 5: Run all tests and commit**

Run: `cargo test --all`
```bash
git add Cargo.toml src/ingest.rs tests/csv_ingestion_test.rs
git commit -m "feat: implement CSV ingestion with header and row extraction"
```

---

## Summary

Phase 4 will add:
1. **pdfium-render** for robust PDF extraction (handles ToUnicode CMap)
2. **sqlparser-rs** for SQL schema/query extraction
3. **csv** crate for CSV header/row extraction (optional)

All maintaining zero-LLM approach with graceful error handling.