# Phase 3: Feature Completion - Update, Query Improvements, Validation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete the ragc tool by implementing the Update command, improving query parsing, adding schema validation, and cleaning up dependencies.

**Architecture:** Extend existing modules — compiler.rs for Update, query.rs for better parsing, schema.rs for validation.

**Tech Stack:** Rust 1.100, clap, petgraph, serde

**Spec:** Existing codebase with Phase 1 & 2 implemented

## Global Constraints

1. Zero-LLM indexing cost — no embeddings, no LLM calls at compile time
2. Pure graph — no hybrid vector fallback  
3. One binary — `ragc` CLI with `compile | query | update`
4. Workspace format: `.rag/nodes.jsonl`, `.rag/edges.jsonl`

## Review Focus

1. Update on non-existent workspace → clear error
2. Query with no nodes → empty result set
3. Schema with circular references → detection/avoidance
4. Empty input directory → graceful handling

## Plan

### Task 0: Review Phase 2 completeness

**Files:**
- Review: all Phase 2 files work together

**Expected:** Compile + Query working, Update stub only

---

### Task 1: Implement Update Command

**Files:**
- Modify: `src/compiler.rs` — implement `update()`
- Test: Add integration test

**Interfaces:**
- Consumes: input files, existing `.rag` workspace
- Produces: updated workspace

- [ ] **Step 1: Write failing test for update**

```rust
fn test_update_workspace() {
    let result = update(new_input, Path::new("tests/fixtures/out"), None);
    assert!(result.is_ok());
    // Verify workspace now contains new entities
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test update -- --nocapture`
Expected: FAIL — update not implemented

- [ ] **Step 3: Implement `update(input, workspace, out)` in `src/compiler.rs`**

Load existing workspace via GraphStore::load(), merge new entities/edges, save back.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test update -- --nocapture`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/compiler.rs tests/compiler_test.rs
git commit -m "feat: implement update command for incremental workspace updates"
```

---

### Task 2: Improve Query Parsing

**Files:**
- Modify: `src/query.rs` — add simple NL parsing
- Test: Add query parsing tests

**Interfaces:**
- Consumes: query string
- Produces: Query enum variants

- [ ] **Step 1: Write failing test for NL query**

```rust
fn test_parse_natural_language_query() {
    let q = parse_query("who works at Acme");
    assert!(matches!(q, Query::Entities(_)));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test parse_natural_language -- --nocapture`
Expected: FAIL

- [ ] **Step 3: Add `parse_natural_language()` helper**

Simple keyword matching for "who", "what", "where", "how" → entity/relation queries

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test parse_natural_language -- --nocapture`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/query.rs
git commit -m "feat: add natural language query parsing"
```

---

### Task 3: Add Schema Validation

**Files:**
- Modify: `src/schema.rs` — add `validate()` function
- Test: Add validation tests

**Interfaces:**
- Consumes: Schema
- Produces: `Result<(), String>` - error if invalid

- [ ] **Step 1: Write failing test for validation**

```rust
fn test_validate_schema() {
    let result = validate(&schema);
    assert!(result.is_ok());
}
```

- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement `validate()`** - check for duplicate entities, undefined relations
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

### Task 4: Clean up dependencies

**Files:**
- Modify: `Cargo.toml`


- [ ] **Step 1: Write failing test** - check build clean warning
- [ ] **Step 2: Run `cargo build` to check warnings**
- [ ] **Step 3: Remove unused blake3, env_logger or mark with `#[allow(unused)]`**
- [ ] **Step 4: Verify build clean**
- [ ] **Step 5: Commit**

---

## Self-Review

1. Spec coverage: Update command, query improvements, validation
2. Step scan: Each step produces one testable result
3. Type consistency: Maintain existing types
4. Review Focus: Edge cases for update, query, validation