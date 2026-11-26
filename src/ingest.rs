use std::fs;
use std::path::Path;

pub fn ingest_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("Failed to read text file: {}", e))
}

/// Extract text from Office documents (DOCX, XLSX, PPTX, DOC, XLS, PPT)
pub fn ingest_office(path: &Path) -> Result<String, String> {
    use office_oxide::Document;

    let doc = Document::open(path).map_err(|e| format!("Failed to open Office document: {}", e))?;

    let mut text = String::new();

    // Get plain text
    text.push_str(&doc.plain_text());
    text.push('\n');

    // Get markdown representation (includes formatting)
    let markdown = doc
        .to_markdown()
        .map_err(|e| format!("Failed to extract markdown: {}", e))?;

    if !markdown.is_empty() && markdown != text {
        text.push_str("\n--- Markdown ---\n");
        text.push_str(&markdown);
    }

    Ok(text)
}

pub fn ingest_pdf(path: &Path) -> Result<String, String> {
    // Try pdfium first for better encoding support (optional feature)
    #[cfg(feature = "pdfium")]
    {
        if let Ok(text) = try_pdfium_extraction(path) {
            if !text.is_empty() {
                return Ok(text);
            }
        }
    }

    // Fall back to lopdf
    ingest_pdf_lopdf(path)
}

#[cfg(feature = "pdfium")]
fn try_pdfium_extraction(path: &Path) -> Result<String, String> {
    // Use pdfium-render for robust PDF text extraction
    // This handles complex encodings like ToUnicode CMap that lopdf fails on
    use pdfium_render::prelude::*;

    // Initialize pdfium - try to use system library first
    let pdfium = Pdfium::new(
        Pdfium::bind_to_system_library()
            .or_else(|_| {
                Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./"))
            })
            .map_err(|e| format!("Failed to initialize pdfium: {:?}", e))?,
    )
    .map_err(|e| format!("Failed to create pdfium instance: {:?}", e))?;

    // Load the PDF document
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Failed to load PDF with pdfium: {:?}", e))?;

    // Get pages
    let pages = document
        .pages()
        .map_err(|e| format!("Failed to get pages: {:?}", e))?;

    let mut text = String::new();

    // Extract text from each page
    for page in pages.iter() {
        let page_text = page
            .text()
            .map_err(|e| format!("Failed to extract text from page: {:?}", e))?;
        text.push_str(&page_text);
        text.push('\n');
    }

    Ok(text)
}

fn ingest_pdf_lopdf(path: &Path) -> Result<String, String> {
    // Use lopdf for pure Rust PDF text extraction (fallback)
    let document = lopdf::Document::load(path)
        .map_err(|e| format!("Failed to open PDF with lopdf: {:?}", e))?;

    let mut text = String::new();

    // Get pages from the document
    let pages = document.get_pages();

    // Extract text from each page
    for (_, page_id) in pages.iter() {
        if let Some(page) = document.objects.get(page_id) {
            extract_text_from_page_object(page, &mut text);
        }
    }

    if text.is_empty() {
        Err("Could not extract any text from PDF - the PDF may use encoding not supported by lopdf or pdfium".to_string())
    } else {
        Ok(text)
    }
}

fn extract_text_from_page_object(obj: &lopdf::Object, text: &mut String) {
    match obj {
        lopdf::Object::Dictionary(dict) => {
            // Get Contents field which contains page content stream
            if let Ok(contents_result) = dict.get(b"Contents") {
                match contents_result {
                    lopdf::Object::Stream(stream) => {
                        // Extract raw stream content
                        let content = String::from_utf8_lossy(&stream.content);
                        text.push_str(&content);
                        text.push('\n');
                    }
                    lopdf::Object::Dictionary(_) | lopdf::Object::Array(_) => {
                        // Handle indirect content references
                    }
                    _ => {}
                }
            }

            // Recursively search for text in child objects
            for (_, value) in dict.iter() {
                extract_text_from_page_object(value, text);
            }
        }
        lopdf::Object::Array(arr) => {
            for item in arr {
                extract_text_from_page_object(item, text);
            }
        }
        _ => {}
    }
}

pub fn ingest_csv(path: &Path) -> Result<String, String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read CSV file: {}", e))?;

    if content.trim().is_empty() {
        return Ok(String::new());
    }

    parse_csv_content(&content)
}

fn parse_csv_content(csv: &str) -> Result<String, String> {
    use csv::ReaderBuilder;

    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(csv.as_bytes());

    let mut output = String::new();

    // Get headers
    let headers = reader
        .headers()
        .map_err(|e| format!("Failed to read CSV headers: {}", e))?;

    let header_vec: Vec<String> = headers.iter().map(|s| s.to_string()).collect();

    output.push_str("CSV HEADERS:\n");
    for header in &header_vec {
        output.push_str(&format!("  {}\n", header));
    }

    // Extract first 100 rows (or all if less)
    let mut row_count = 0;
    for result in reader.records() {
        if row_count >= 100 {
            break;
        }

        let record = result.map_err(|e| format!("Failed to read CSV record: {}", e))?;
        output.push_str(&format!("ROW {}: ", row_count + 1));
        for (i, field) in record.iter().enumerate() {
            if i < header_vec.len() {
                output.push_str(&format!("{}={} ", header_vec[i], field));
            } else {
                output.push_str(&format!("col{}={} ", i, field));
            }
        }
        output.push('\n');
        row_count += 1;
    }

    if row_count == 0 {
        output.push_str("(no data rows)\n");
    }

    Ok(output)
}

pub fn ingest_sql(path: &Path) -> Result<String, String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read SQL file: {}", e))?;

    if content.trim().is_empty() {
        return Ok(String::new());
    }

    parse_sql_content(&content)
}

fn parse_sql_content(sql: &str) -> Result<String, String> {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;

    let dialect = PostgreSqlDialect {};
    let ast = Parser::parse_sql(&dialect, sql).map_err(|e| format!("SQL parse error: {}", e))?;

    let mut output = String::new();

    for statement in ast {
        match statement {
            sqlparser::ast::Statement::CreateTable {
                name,
                columns,
                constraints,
                ..
            } => {
                output.push_str(&format!("TABLE {}\n", name));
                for col in columns {
                    output.push_str(&format!("  COLUMN {} {}\n", col.name, col.data_type));
                    for constraint in col.options {
                        output.push_str(&format!("    CONSTRAINT {:?}\n", constraint));
                    }
                }
                // constraints is Vec<TableConstraint>, not Option
                for constraint in constraints {
                    output.push_str(&format!("  CONSTRAINT {:?}\n", constraint));
                }
            }
            sqlparser::ast::Statement::Insert {
                table_name,
                columns,
                ..
            } => {
                output.push_str(&format!("INSERT INTO {}\n", table_name));
                // columns is Vec<Ident>, not Option
                for col in columns {
                    output.push_str(&format!("  COLUMN {}\n", col));
                }
            }
            sqlparser::ast::Statement::Query(query) => {
                if let sqlparser::ast::SetExpr::Select(select) = *query.body {
                    output.push_str("SELECT\n");
                    for item in select.projection {
                        output.push_str(&format!("  PROJECTION {:?}\n", item));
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
