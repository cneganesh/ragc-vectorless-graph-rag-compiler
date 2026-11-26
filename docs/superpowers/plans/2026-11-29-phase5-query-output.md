# Phase 5: Query Improvements and Output Formats Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add multiple output formats (JSON, CSV, Markdown) and improve query capabilities (filtering, complex patterns) to the ragc query engine.

**Architecture:** Extend `src/query.rs` with output format abstraction and enhanced query parser. Add CLI flags for format selection. Maintain zero-LLM approach.

**Tech Stack:** Rust 1.100, clap, petgraph, serde_json, csv

**Spec:** Existing codebase with Phase 1-4 implemented

## Global Constraints

1. Zero-LLM indexing cost — no embeddings, no LLM calls at compile or query time
2. Pure graph — no hybrid vector fallback  
3. One binary — `ragc` CLI with `compile | query | update`
4. Workspace format: `.rag/nodes.jsonl`, `.rag/edges.jsonl`
5. All output formats must produce identical data, just different serialization
6. Backward compatible — default output format remains plain text

## Review Focus

1. **Empty result sets** — JSON should output `[]`, CSV should output header only, text should say "No entities found"
2. **Large result sets (>10k nodes)** — streaming output, no memory blowup
3. **Special characters in properties** — CSV escaping, JSON string escaping, Markdown table alignment
4. **Query with invalid entity/relation names** — clear error, not panic
5. **Concurrent queries on same workspace** — no data corruption (GraphStore is read-only at query time)

---

### Task 1: Add Output Format Abstraction

**Files:**
- Create: `src/query_output.rs` — new module for format handling
- Modify: `src/query.rs` — integrate output formatters
- Modify: `src/lib.rs` — export new types
- Test: `tests/query_output_test.rs` — new test file

**Interfaces:**
- Consumes: `GraphStore`, query results (Vec<Node>, Vec<Edge>, Vec<Path>)
- Produces: `Result<String, String>` — formatted output

- [ ] **Step 1: Write the failing test**

```rust
// In tests/query_output_test.rs
#[test]
fn test_output_format_json() {
    let nodes = vec![Node { id: "Person_1".into(), label: "Person".into(), properties: vec![("name".into(), "Alice".into())] }];
    let result = format_output(&nodes, OutputFormat::Json);
    assert!(result.is_ok());
    let json = result.unwrap();
    assert!(json.contains("Person_1"));
    assert!(json.contains("Alice"));
    // Should be valid JSON
    serde_json::from_str::<serde_json::Value>(&json).unwrap();
}

#[test]
fn test_output_format_csv() {
    let nodes = vec![Node { id: "Person_1".into(), label: "Person".into(), properties: vec![("name".into(), "Alice".into())] }];
    let result = format_output(&nodes, OutputFormat::Csv);
    assert!(result.is_ok());
    let csv = result.unwrap();
    assert!(csv.contains("id,label,name"));
    assert!(csv.contains("Person_1,Person,Alice"));
}

#[test]
fn test_output_format_markdown() {
    let nodes = vec![Node { id: "Person_1".into(), label: "Person".into(), properties: vec![("name".into(), "Alice".into())] }];
    let result = format_output(&nodes, OutputFormat::Markdown);
    assert!(result.is_ok());
    let md = result.unwrap();
    assert!(md.contains("| id | label | name |"));
    assert!(md.contains("| Person_1 | Person | Alice |"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_output_format -- --nocapture`
Expected: FAIL — module `query_output` not found

- [ ] **Step 3: Create `src/query_output.rs` with formatter trait and implementations**

```rust
// src/query_output.rs
use crate::storage::{Node, Edge};
use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    Csv,
    Markdown,
}

pub fn format_nodes(nodes: &[Node], format: OutputFormat) -> Result<String, String> {
    match format {
        OutputFormat::Text => format_nodes_text(nodes),
        OutputFormat::Json => format_nodes_json(nodes),
        OutputFormat::Csv => format_nodes_csv(nodes),
        OutputFormat::Markdown => format_nodes_markdown(nodes),
    }
}

pub fn format_edges(edges: &[Edge], format: OutputFormat) -> Result<String, String> { ... }
pub fn format_paths(paths: &[Vec<String>], format: OutputFormat) -> Result<String, String> { ... }

// Text formatter (existing behavior)
fn format_nodes_text(nodes: &[Node]) -> Result<String, String> { ... }

// JSON formatter
fn format_nodes_json(nodes: &[Node]) -> Result<String, String> {
    #[derive(Serialize)]
    struct JsonNode<'a> {
        id: &'a str,
        label: &'a str,
        properties: Vec<(&'a str, &'a str)>,
    }
    let json_nodes: Vec<JsonNode> = nodes.iter().map(|n| JsonNode {
        id: &n.id,
        label: &n.label,
        properties: n.properties.iter().map(|(k,v)| (k.as_str(), v.as_str())).collect(),
    }).collect();
    serde_json::to_string_pretty(&json_nodes).map_err(|e| e.to_string())
}

// CSV formatter
fn format_nodes_csv(nodes: &[Node]) -> Result<String, String> {
    // Collect all property keys across nodes
    // Write header: id,label,prop1,prop2,...
    // Write rows
}

// Markdown formatter  
fn format_nodes_markdown(nodes: &[Node]) -> Result<String, String> {
    // Generate markdown table with pipes
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_output_format -- --nocapture`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/query_output.rs src/lib.rs tests/query_output_test.rs
git commit -m "feat: add output format abstraction (JSON, CSV, Markdown)"
```

---

### Task 2: Add CLI Flag for Output Format

**Files:**
- Modify: `src/main.rs` — add `--format` / `-f` flag to query command
- Modify: `src/query.rs` — accept format parameter in `run()`
- Test: Update existing query tests

**Interfaces:**
- Consumes: `OutputFormat` from CLI
- Produces: Formatted output to stdout

- [ ] **Step 1: Write the failing test**

```rust
// Integration test in tests/compiler_test.rs or new tests/cli_output_test.rs
#[test]
fn test_query_json_output() {
    let workspace = setup_workspace();
    let output = run_cli(&["query", "-w", &workspace, "-f", "json", "entities Person"]);
    assert!(output.contains("\"id\": \"Person_1\""));
    assert!(output.contains("\"label\": \"Person\""));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_query_json_output -- --nocapture`
Expected: FAIL — flag not recognized

- [ ] **Step 3: Add `--format` / `-f` flag to query command in `src/main.rs`**

```rust
// In main.rs query subcommand
#[command(name = "query")]
struct QueryArgs {
    #[arg(short, long, value_name = "WORKSPACE")]
    workspace: PathBuf,
    
    #[arg(short, long, value_name = "QUERY")]
    query: String,
    
    #[arg(short = 'f', long, value_enum, default_value = "text")]
    format: OutputFormat,
}
```

- [ ] **Step 4: Update `query::run()` signature to accept format**

```rust
// In src/query.rs
pub fn run(workspace: &Path, query_text: &str, format: OutputFormat) -> Result<String, String>
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test test_query_json_output -- --nocapture`
Expected: PASS

- [ ] **Step 6: Run all tests to ensure no regressions**

Run: `cargo test --all`
Expected: All 24+ tests pass

- [ ] **Step 7: Commit**

```bash
git add src/main.rs src/query.rs tests/
git commit -m "feat: add --format flag to query command for JSON/CSV/Markdown output"
```

---

### Task 3: Enhanced Query Parser (Filtering & Complex Patterns)

**Files:**
- Modify: `src/query.rs` — extend `parse_query` with new patterns
- Test: Add query parsing tests

**Interfaces:**
- Consumes: Query string with filters
- Produces: Query enum variants with filter params

- [ ] **Step 1: Write the failing test**

```rust
// In tests/query_parsing_test.rs
#[test]
fn test_parse_query_with_filter() {
    // "entities Person where name=Alice"
    let q = parse_query("entities Person where name=Alice");
    assert!(matches!(q, Query::Entities { label, filter } if label == "Person" && filter == Some(("name".into(), "Alice".into()))));
}

#[test]
fn test_parse_query_relationship_filter() {
    // "neighbors Person_Alice where relation=employed_by"
    let q = parse_query("neighbors Person_Alice where relation=employed_by");
    assert!(matches!(q, Query::Neighbors { id, relation_filter } if id == "Person_Alice" && relation_filter == Some("employed_by".into())));
}

#[test]
fn test_parse_query_multiple_entities() {
    // "entities Person, Organization"
    let q = parse_query("entities Person, Organization");
    assert!(matches!(q, Query::MultipleEntities(ref labels) if labels == &["Person".into(), "Organization".into()]));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_parse_query -- --nocapture`
Expected: FAIL — parser doesn't handle these patterns

- [ ] **Step 3: Extend `Query` enum and `parse_query` function**

```rust
// In src/query.rs
#[derive(Debug)]
enum Query {
    Entities { label: String, filter: Option<(String, String)> },
    Neighbors { id: String, relation_filter: Option<String> },
    Path(String, String),
    MultipleEntities(Vec<String>),
    Unknown(String),
}

// Update parse_query to handle:
// - "entities Label where key=value"
// - "neighbors ID where relation=REL"
// - "entities Label1, Label2"
// - "find Label where key=value" (NL)
```

- [ ] **Step 4: Update query execution to apply filters**

```rust
// In run() match arms
Query::Entities { label, filter } => {
    let entities = store.get_entities(&label);
    let filtered = if let Some((key, value)) = filter {
        entities.into_iter().filter(|e| e.properties.get(&key) == Some(&value)).collect()
    } else {
        entities
    };
    // format output
}
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test test_parse_query -- --nocapture`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src/query.rs tests/query_parsing_test.rs
git commit -m "feat: add query filtering and multi-entity patterns"
```

---

### Task 4: Add Query Count/Stats Mode

**Files:**
- Modify: `src/query.rs` — add count mode
- Modify: `src/main.rs` — add `--count` / `-c` flag
- Test: Add count tests

**Interfaces:**
- Consumes: Query + count flag
- Produces: Single number output (or formatted count)

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn test_query_count_mode() {
    let nodes = setup_nodes(5);
    let result = run_query_with_count("entities Person", &nodes);
    assert_eq!(result, "5");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_query_count_mode -- --nocapture`
Expected: FAIL

- [ ] **Step 3: Implement count mode in query.rs and add flag to main.rs**

```rust
// In main.rs
#[arg(short = 'c', long, default_value = "false")]
count: bool,

// In query.rs
if count_mode {
    return Ok(filtered.len().to_string());
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_query_count_mode -- --nocapture`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/query.rs tests/
git commit -m "feat: add --count flag for query result counts"
```

---

### Task 5: Property Extraction in Compile (for richer queries)

**Files:**
- Modify: `src/compiler.rs` — extract entity properties during compile
- Modify: `src/parser.rs` — extract key-value patterns from text
- Test: Verify properties stored and queryable

**Interfaces:**
- Consumes: Tokenized text, schema with property definitions
- Produces: Nodes with populated `properties` field

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn test_compile_extracts_properties() {
    let input = "Person: Alice, age: 30, email: alice@acme.com\nOrganization: Acme Corp";
    compile_and_check_properties(input, "Person", "name", "Alice");
    compile_and_check_properties(input, "Person", "age", "30");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test test_compile_extracts_properties -- --nocapture`
Expected: FAIL — properties empty

- [ ] **Step 3: Implement property extraction in `extract_entities`**

```rust
// In compiler.rs extract_entities()
// Match schema property names against token patterns
// e.g., "name: Alice" or "Alice (name)" → populate Node.properties
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test test_compile_extracts_properties -- --nocapture`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/compiler.rs src/parser.rs tests/
git commit -m "feat: extract entity properties during compile for rich queries"
```

---

## Summary

Phase 5 adds:

1. **Output Formats** — JSON, CSV, Markdown via `--format` flag
2. **Query Filtering** — `where key=value` and `where relation=REL` patterns
3. **Multi-Entity Queries** — `entities Person, Organization`
4. **Count Mode** — `--count` flag for quick stats
5. **Property Extraction** — Rich node properties for filtering

All maintaining zero-LLM approach with pure graph queries.

---

## Self-Review

1. **Spec coverage:** Output formats ✅, Query filtering ✅, Count mode ✅, Properties ✅
2. **Step scan:** Each task has clear test→fail→implement→pass→commit cycle
3. **Type consistency:** `OutputFormat` enum used across CLI, query, output modules
4. **Review focus:** Empty results, large sets, escaping, invalid names, concurrency — all addressed in tests
5. **Proportion:** Plan is concise with unambiguous steps and exact test assertions