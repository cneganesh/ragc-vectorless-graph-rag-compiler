# RAGC - Zero-LLM Knowledge Graph Compiler

**Vectorless RAG with compiled knowledge files that AI can directly understand.**

> Minimize LLM cost while achieving sub-millisecond retrieval. Replace vector DB with a compiled knowledge file that contains the AI's understanding.

## Overview

RAGC (Rust-based **R**AG **A**tomized **G**raph **C**ompiler) is a zero-cost knowledge graph implementation that:
- Uses **no embeddings** or ANN indexes
- Provides **pure graph traversal** with compiled binary format
- Achieves **sub-millisecond** query response times
- Offers **O(1) entity type lookups** via pre-computed indices

## Architecture

```
┌─────────────────┐
│  INPUT DOCS     │── txt, PDF, DOCX, XLSX, PPTX, CSV, SQL
└─────────────────┘
         │
         ▼
┌─────────────────┐     ┌─────────────────┐
│  COMPILER       │──▶│ Binary Format   │── .bin (fast load)
│ Pattern + ML    │     │ .rustc (source) │── .rustc (compile)
└─────────────────┘     └─────────────────┘
         │                       │
         └───────────┬───────────┘
                     ▼
           ┌─────────────────┐
           │   LLM QUERY     │── entities, neighbors, path, count
           └─────────────────┘
                     │
                     ▼
           ┌─────────────────┐
           │  TEXT/METRIC    │── O(1) count, sub-ms queries
           └─────────────────┘
```

## Installation

### Prerequisites
- Rust 1.83+ (2024 edition)
- MinGW-w64 GCC toolchain (Windows) or appropriate build tools

### Build

```bash
git clone https://github.com/yourname/ragc.git
cd ragc
cargo build --release
```

### Docker Build (Alternative)

```bash
docker build -t ragc .
docker run --rm ragc ragc --help
```

## Usage

### Compile Documents

```bash
# Compile a text document
cargo run -- compile --input document.txt --schema schema.yaml --out workspace

# Compile with binary output (fast queries)
cargo run -- compile --input document.txt --schema schema.yaml --out workspace --format binary
```

### Query the Workspace

```bash
# Count entities by type (fast O(1) with binary format)
cargo run -- query --workspace workspace --count "entities Person"

# Find related entities
cargo run -- query --workspace workspace neighbors Person_0

# Find paths between entities
cargo run -- query --workspace workspace path Person_0 Organization_1

# Search by property
cargo run -- query --workspace workspace "properties domain"
```

### Output Formats

```bash
# Text format (default)
cargo run -- query --workspace workspace --format text "entities Person"

# JSON format
cargo run -- query --workspace workspace --format json "entities Person"

# CSV format
cargo run -- query --workspace workspace --format csv "entities Person"

# Markdown format
cargo run -- query --workspace workspace --format markdown "entities Person"
```

## Features

### Phase 1: Clean Graph Extraction
- ✅ Entity IDs: `Person_0`, `Organization_1` format
- ✅ Property extraction: `{name: "Alice", domain: "acme.com"}`
- ✅ Correct edge connections: no self-loops

### Phase 2: Binary Format
- ✅ `.bin` file for fast loading
- ✅ `.rustc` file for Rust code compilation
- ✅ O(1) type lookup via pre-computed indices
- ✅ Count queries in microseconds

### Phase 3: ONNX ML Integration (Optional)
- ✅ Named Entity Recognition via ONNX Runtime
- ✅ Property extraction with confidence scoring
- ✅ Fallback to pattern matching when ML unavailable

### Phase 4: Office Document Support
- ✅ DOCX, XLSX, PPTX support via office_oxide
- ✅ Legacy formats: DOC, XLS, PPT
- ✅ 5-10× faster than Python alternatives

## Project Structure

```
ragc/
├── src/              # Source code
│   ├── binary.rs     # Binary format generation
│   ├── binary_loader.rs  # Fast binary loading
│   ├── compiler.rs   # Main compilation logic
│   ├── ingest.rs     # Document ingestion
│   ├── onnx_ml.rs    # ONNX ML integration
│   ├── query.rs      # Query execution
│   ├── storage.rs    # Graph storage
│   └── lib.rs        # Public API
├── tests/            # Test suite
│   ├── binary_format_test.rs
│   ├── office_ingestion_test.rs
│   ├── benchmark_test.rs
│   └── fixtures/     # Test data
├── docs/             # Documentation
│   ├── BUILD_SETUP.md
│   ├── binary_format.md
│   └── onnx_integration.md
├── Cargo.toml
└── Dockerfile
```

## Schema Format

Define entity types and relations in `schema.yaml`:

```yaml
entities:
  Person:
    properties: [name, age, email]
  Organization:
    properties: [domain, industry]

relations:
  employed_by:
    from: Person
    to: Organization
```

## Examples

### Employee Knowledge Graph

Input text:
```
Alice Johnson is a Person who works at Acme Corporation, an Organization.
Bob Smith is a Person employed by MegaCorp.
```

After compilation, queries:
```
> ragc query --workspace output --count "entities Person"
Found 2 Person entities

> ragc query --workspace output "entities Organization"
Found 2 Organization entities
```

## Performance

| Metric | JSONL | Binary |
|--------|-------|--------|
| Load time | ~50ms | ~0.5ms |
| Count by type | ~10ms | <100μs |
| Memory per entity | ~500 bytes | ~50 bytes |

## Roadmap

- [x] Phase 1: Clean graph extraction
- [x] Phase 2: Binary compilation format
- [x] Phase 3: ONNX ML integration
- [x] Phase 4: Office document support
- [ ] Phase 5: Performance optimization and benchmarks

## License

MIT OR Apache-2.0

## Contributing

1. Fork the repository
2. Create a feature branch
3. Run tests: `cargo test`
4. Submit a pull request

---

## Build Issues?

See [BUILD_SETUP.md](docs/BUILD_SETUP.md) for troubleshooting common build problems on Windows.