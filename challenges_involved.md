# Challenges in Building Vectorless (Knowledge-Graph) RAG

**Date:** 2026-11-25  
**Sources:** arXiv:2507.03608, Microsoft GraphRAG docs, gdb-engines survey

---

## 1. Indexing cost and latency (the biggest practical hurdle)

**The problem:** Building a knowledge graph is LLM-heavy at indexing time.

Microsoft GraphRAG requires:
1. Entity/relationship extraction via LLM NER
2. Community detection and summarization (more LLM calls)
3. Leiden clustering over the entire extracted graph

This is resource-intensive and costly. For simple Q&A lookups, the overhead may not justify the setup.

> "GraphRAG improves global search via dynamic community selection, but this introduces indexing cost." — Microsoft GraphRAG blog (2024)

**Mitigations:**
- LazyGraphRAG (Microsoft, 2024): defer graph construction until needed
- Zero-LLM path: rule-based extraction (graphrag-rs 0.3)

---

## 2. Graph maintenance and staleness

Vector RAG adds a document → embed → insert. GraphRAG requires:
- New entities merge into existing communities
- Relationships may connect previously disjoint graphs
- Community summaries may need updating
- Full re-indexing to capture new cross-document patterns

Microsoft notes: "static LLM-generated summaries that require periodic full reindexing to capture updates."

---

## 3. Retrieval strategy selection per query

No single mode fits all queries:

| Query type | Best mode | Why |
|---|---|---|
| "Contract terms for X" | Local search | Neighborhood fan-out |
| "Common features across contracts" | Global search | Community summary aggregation |
| "What is product A priced at?" | Basic/vector fallback | Simple lookup |

A production system needs a **query classifier/router** to pick the right strategy.

---

## 4. Evaluation is harder than vector RAG

Standard metrics (Precision, Recall, ROUGE, F1) are chunk-level. GraphRAG returns subgraphs serialized into text. You need:

- Multi-hop reasoning benchmarks (e.g. MuSiQue, STaARK)
- Answer faithfulness metrics
- Path traceability verification

The ORAN paper uses: faithfulness, answer relevance, context relevance, factual correctness — all LLM-as-evaluator metrics.

---

## 5. Graph-only retrieval lacks semantic matching

Vector search finds conceptually related entities. Pure graph traversal finds connected entities.

**Risk:** Query "memory safety" won't reach "ownership" chunk unless the word co-occurs.

---

## 6. Rust engine selection complexity

| Need | Tradeoff |
|---|---|
| **Embedded (simple)** | petgraph + sled |
| **Server (prod)** | SurrealDB / HelixDB |
| **RDF/SPARQL** | oxigraph |
| **Cypher** | KGLite, Nebula |

Each has different commit cycles, query languages, and scaling characteristics.

---

## 7. Zero-LLM compiler innovation opportunity

To solve these challenges:

1. **Provenance Graph (p-graph):** Every edge carries `proof_token` = hash of source sentence
2. **Community signatures:** Replace LLM summaries with extractive top-k sentences via PageRank
3. **Tiny ONNX scorer:** One-time trained on your domain; replaces LLM relation extraction
4. **Append-only storage:** No merge storms; incremental updates preserve history

---

## 8. Bottom line

The research is clear: **GraphRAG/HybridRAG outperform vector-only RAG** on factual correctness (+8%) and context relevance (+7-11%).  

The cost is: LLM-heavy indexing, graph maintenance, and evaluation complexity.  

The Rust ecosystem now provides all building blocks (graphrag-rs, petgraph, sled, ONNX runtime). The innovation space is in combining them into a **single-file, zero-runtime-LLM, provenance-tracked RAG compiler**.