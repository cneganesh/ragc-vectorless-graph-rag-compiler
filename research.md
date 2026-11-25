# Research Digest: Vectorless RAG via Knowledge Graphs (GraphRAG)

**Date:** 2026-11-25  
**Sources:** arXiv papers (2507.03608, 2408.04948), Microsoft GraphRAG project, Rust graph ecosystem

---

## 1. Core Definition

**Vectorless RAG** = Retrieval Augmented Generation that replaces vector similarity search with a **knowledge graph (KG)** as the retrieval index.

- **Instead of:** Document chunks → embeddings → cosine similarity → top-k chunks
- **GraphRAG:** Raw text → entity extraction → relationship extraction → nodes/edges → graph traversal → subgraph → prompt

### Quantitative Results (verified from arXiv PDFs)

| Study | Result | Improvement |
|---|---|---|
| **ORAN benchmark** (Ahmad et al., arXiv:2507.03608) | Hybrid GraphRAG factual correctness | **8%** over baseline Vector RAG |
| ORAN benchmark | GraphRAG context relevance | **7-11%** over baseline Vector RAG |
| **HybridRAG** (Sarmah et al., arXiv:2408.04948) | Retrieval accuracy | Beats both VectorRAG and GraphRAG individually |
| HybridRAG | Answer generation | Beats both individually |

---

## 2. The indexing pipeline (Microsoft GraphRAG)

```
1. Slice corpus into TextUnits (analyzable, fine-grained references)
2. Extract entities, relationships, key claims from TextUnits (LLM-driven NER)
3. Hierarchical clustering via Leiden algorithm → communities
4. Generate summaries for each community (bottom-up)
5. Persist graph + summaries for query-time augmentation
```

### Query modes (Microsoft)

| Mode | Use case |
|---|---|
| **Global search** | Aggregate community summaries → holistic corpus understanding |
| **Local search** | Neighborhood fan-out from entity → specific entity facts |
| **DRIFT search** | Same as local, adds community context |
| **Basic search** | Fallback to vector RAG |

---

## 3. Rust ecosystem for vectorless RAG

### Library options (choose based on persistence needs)

| Engine | License | Use case |
|---|---|---|
| **graphrag-rs** (automataIA) | MIT | Standalone Rust GraphRAG library; local path (no LLM) uses rule-based extraction |
| **petgraph** | MIT/Apache-2.0 | Embedded graph data structure; BFS/DFS/PageRank/Leiden implementations |
| **oxigraph** | Apache-2.0 | RDF/SPARQL store in Rust; good for structured schemas |
| **surrealdb** | BUSL-1.1 | Multi-model DB (docs/graph/relational) with ACID + Cypher-like SurrealQL |
| **hexa/HelixDB** | Apache-2.0 | Graph-vector hybrid; targets AI/RAG applications |

---

## 4. Research papers downloaded locally to workspace/

| File | Title | Key insight |
|---|---|---|
| benchmark_hybrid_rag_real.pdf | ORAN RAG benchmark | 8% factual correctness gain; 7-11% context relevance |
| hybrid_rag_real.pdf | HybridRAG for Finance | Combines vector recall + graph reasoning; beats both individually |

---

## 5. Next steps for compiler design

1. **Rust module architecture** (see design.md draft)
2. **Zero-LLM indexing** (token spans → pattern matcher → tiny ONNX scorer)
3. **Provenance Graph (p-graph)** — every edge carries a `proof_token` = hash of source sentence
4. **Community signatures** — replace LLM summaries with extractive top-k sentences via PageRank
5. **Single-file `workspace.rag` bundle** — embedded DB, no server required