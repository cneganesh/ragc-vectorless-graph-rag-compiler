# Rust Graph RAG Compiler - Implementation Phases

## Phase 0: Project Skeleton (COMPLETE - Build Environment Issue)
- [x] Cargo.toml with basic dependencies
- [x] CLI scaffolding with `compile`, `query`, `update` subcommands
- [x] Module stubs: compiler.rs, ingest.rs, parser.rs, schema.rs, query.rs, storage.rs
- [x] Storage module uses in-memory HashMap (sled deferred due to build issues)
- [x] Schema parser uses simple manual YAML parsing (serde_yaml deferred)

**Build Status:** Rust toolchain installed but `dlltool` not available. Requires MSYS2 or proper MinGW-w64 installation.

## Phase 1: Schema Parser and Compiler
- [ ] Parse YAML schema into entity/relation definitions
- [ ] Generate pattern matchers from schema entities
- [ ] Implement pattern matching for entity extraction
- [ ] Create compile-time macro rules from schema

## Phase 2: Tokenization and Span Tree
- [ ] Streaming tokenizer (unicode-segmentation)
- [ ] Build span tree from tokens
- [ ] Entity boundary detection via patterns
- [ ] Pass-through graph node creation

## Phase 3: ONNX Scorer Training
- [ ] Collect training data from KG graphs
- [ ] Train node/rel scorer model
- [ ] Export to ONNX format
- [ ] Verify Rust inference with ort crate

## Phase 4: Leiden Clustering
- [ ] Implement pure Rust Leiden
- [ ] Integrate community detection
- [ ] Build community summaries

## Phase 5: Provenance Graph
- [ ] Hash-based proof_token generation
- [ ] Traceable query results
- [ ] Faithfulness verification

## Phase 6: Full Pipeline Integration
- [ ] End-to-end compile working
- [ ] Query interface functional
- [ ] Performance benchmarks

## Notes
- Rust installation complete (stable-x86_64-pc-windows-gnu)
- Build requires MSYS2/MinGW-w64 for dlltool
- Focus on zero-LLM indexing cost
- Pure graph, no hybrid fallback
- Code structure is modular and ready for build environment fix