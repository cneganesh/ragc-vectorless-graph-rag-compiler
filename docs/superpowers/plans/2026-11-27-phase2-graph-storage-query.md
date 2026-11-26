# Phase 2: Graph Storage, Query Engine, and Workspace Persistence

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement persistent graph storage, full query engine with natural language interfaces, and workspace format for the ragc compiler.

**Architecture:** Expand storage.rs with petgraph integration → implement query.rs with entity/relation navigation → add workspace serialization format.

**Tech Stack:** Rust 1.100, clap, petgraph, serde, blake3

**Spec:** `src/storage.rs`, `src/query.rs`, `src/main.rs` — existing stubs

## Global Constraints

1. Zero-LLM indexing cost — no embeddings, no LLM calls at compile time
2. Pure graph — no hybrid vector fallback  
3. One binary — `ragc` CLI with `compile | query | update`
4. Workspace format: `.rag` directory with `nodes.jsonl`, `edges.jsonl`, `schema.yaml`

## Review Focus

1. Query with no nodes → empty result set, not error
2. Query for non-existent entity → clear error or empty result
3. Large graph (>100k nodes) → paginated results
4. Unicode entity names → handled correctly in queries
5. Schema evolution → workspace migration strategy

## Plan

### Task 1: Enhanced GraphStore with petgraph

**Files:**
- Modify: `src/storage.rs` — integrate petgraph for graph operations
- Test: Add unit tests to `src/storage.rs`

**Interfaces:**
- Consumes: `Node`, `Edge` structs
- Produces: `petgraph::Graph` with entity/relation connectivity

- [ ] **Step 1: Write failing test for GraphStore with petgraph**
- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement GraphStore using petgraph**
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

### Task 2: Workspace Persistence (JSONL format)

**Files:**
- Modify: `src/storage.rs` — add serialization methods
- Test: Add integration tests

**Interfaces:**
- Consumes: `GraphStore`, `&Path` for output
- Produces: Files written to `.rag` directory

- [ ] **Step 1: Write failing test for persist/read workspace**
- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement `save_workspace()` and `load_workspace()`**
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

### Task 3: Query Engine Implementation

**Files:**
- Modify: `src/query.rs` — implement natural language query parsing
- Test: Add integration tests

**Interfaces:**
- Consumes: `workspace: &Path`, `query: &str`
- Produces: `Result<String, String>` — formatted answer with citations

- [ ] **Step 1: Write failing test for query parsing**
- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement `parse_query()` and `execute_query()`**
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

### Task 4: Entity/Relation Navigation

**Files:**
- Modify: `src/query.rs` — add graph traversal functions
- Test: Add tests for traversal

**Interfaces:**
- Consumes: `petgraph::Graph`, entity IDs
- Produces: Connected entities, paths, neighborhoods

- [ ] **Step 1: Write failing test for entity lookup**
- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement entity/relation navigation**
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

### Task 5: CLI Query Command

**Files:**
- Modify: `src/main.rs` — wire up query subcommand
- Test: Integration test for full CLI flow

**Interfaces:**
- Consumes: CLI arguments
- Produces: stdout output

- [ ] **Step 1: Write failing integration test for CLI query**
- [ ] **Step 2: Run test to verify it fails**
- [ ] **Step 3: Implement query CLI handler**
- [ ] **Step 4: Run test to verify it passes**
- [ ] **Step 5: Commit**

---

## Self-Review

1. Spec coverage: All three CLI commands covered with proper interfaces
2. Step scan: Each step produces one testable result
3. Type consistency: GraphStore, Node, Edge types consistent across modules
4. Review Focus: Edge cases for empty graphs, Unicode, large graphs
5. Proportion: Plan ~300 lines for expected ~400 lines implementation