# Architecture: Vectorless RAG Compiler (`ragc`)

**Goal:** Build an embedded, zero-LLM, provenance-tracked RAG in Rust that delivers sub-500ms query responses at 10% storage of vector DBs.

---

## 1. High-Level Stack

| Layer | Technology | Reason |
|---|---|---|
| **Build System** | `cargo` + `wasm-pack` (optional WASM) | Industry standard for Rust |
| **Graph Core** | `petgraph` (Graph) + `pathfinding` | BFS/DFS/PageRank/Leiden |
| **Storage** | `sled` (append-only KV) | Embedded, ACID, merkle tree |
| **Index** | `radix_trie` crate (entity trie) | O(L) lookup where L = entity length |
| **Scorer** | `ort` (ONNX runtime) | 2 MB classifier, CPU-only |
| **Parser** | `lappe` + `chomp_at` | Efficient streaming tokenization |
| **Schema** | `serde_yaml` | Human-readable ontology |
| **CLI** | `clap` | Standard Unix-like flags |
| **Web Adapter** | `axum` (optional) | REST endpoint wrapper |
| **Tests** | `cargo test` + `proptest` | Property-driven for correctness |

---

## 2. Compiler Pipeline (`src/compiler/`)

```
input/ → Pass0 → Pass1 → Pass2 → Pass3 → Pass4 → Pass5 → Pass6 → workspace.rag
         │        │        │        │        │        │        │
         │      Schema   Token    Pattern Scorer   Leiden   Persist
         │               Tree     Matcher  Model  Cluster
```

- **Pass0:** Parse YAML schema → validate entity/relation rules
- **Pass1:** Build `petgraph::Graph<Span, Empty, Undirected>` from tokens
- **Pass2:** Regex match → create nodes/edges, attach `proof_token` = hash(Span)
- **Pass3:** ONNX binary classifier scores edges → filter noise
- **Pass4:** Leiden community detection on entity graph → assign community IDs
- **Pass5:** Extractively summarize each community → top-k PageRank sentences
- **Pass6:** Serialize to `sled` trees + trie → `workspace.rag` blob

---

## 3. Query Engine (`src/query/`)

```rust
struct ResultSet {
    nodes: Vec<(hash, type, properties)>,
    edges: Vec<(src, dst, type, confidence, proof_token)>,
    communities: Vec<CommunitySummary>,
    answer: Option<String>,
}
```

- Trie lookup entities from query
- BFS/DFS with hop limit
- Score candidates with PageRank
- Assemble subgraph → feed to optional LLM

---

## 4. Ingestion Adapters (`src/ingest/`)

| Format | Parser | Node type |
|---|---|---|
| `.txt`, `.md` | `lappe` (tokenizer) | Span |
| `.pdf` | `lappe` + `poppler::pikepdf` | Spans (text extraction) |
| `.docx` | `docx-rs` | Spans |
| `.html` | `scraper` | Visible text spans |
| `.csv/.tsv` | `csv` crate | Rows as entities |
| `.sql` | Custom parser | Tables as entities, JOINs as edges |

All outputs normalized to the same `Span` representation before entering Pass1.

---

## 5. Storage Layout (`src/storage/`)

`sled` opens one DB per `workspace.rag` directory:

| Tree name | Key | Value |
|---|---|---|
| `nodes` | `hash(node_data)` | JSON `{type, properties}` |
| `edges` | `src||dst||rel_type` | JSON `{confidence, proof_token}` |
| `trie` | `entity_name_prefix` | Hash list |
| `stats` | `pagerank`, `community_map` | JSON |
| `workspace` | `meta` | `{version, schema_hash, build_time}` |

---

## 6. External Adapters (`src/adapter/`)

| Target | Protocol |
|---|---|
| **LangChain** | Python `ctypes` wrapper + `langchain-rust-rag` |
| **LlamaIndex** | Python extension module |
| **AutoGen/CrewAI** | JSON over RPC |
| **HTTP** | `axum` REST / `warp` (future) |
| **WASM** | `wasm-pack` build for browser |

---

## 7. Test Harness (`tests/`)

- **Unit tests** per module (`cargo test`)
- **Property tests**: `proptest` for invariant checking (graph consistency, trie correctness)
- **Integration tests**: sample docs → `ragc compile` → `ragc query` → assert proof traces