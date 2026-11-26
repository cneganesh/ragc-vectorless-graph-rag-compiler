# RAGC - Zero-LLM Knowledge Graph Compiler

## Overview

RAGC (Rust-based **R**AG **A**tomized **G**raph **C**ompiler) is a zero-cost knowledge graph implementation that replaces vector RAG with compiled knowledge files.

## Development Guidelines

### Graphify (Knowledge Graph)
- Use `/graphify` to convert any input into a knowledge graph
- Any codebase content should be graphified for analysis

### Ponytail Mode (Lazy Senior Dev)
- Prefer the simplest solution that works
- Use existing patterns and helpers
- No premature abstraction
- Comment shortcuts: `shortcut: <limit>, <when to upgrade>`

### Code Review Standards
- All code must pass `cargo clippy -- -D warnings`
- No compiler warnings in production code
- Tests required for new functionality

## Build System

### Prerequisites
- Rust 1.83+ (2024 edition)
- MinGW-w64 GCC toolchain (Windows) or appropriate build tools

### Build Commands
```bash
# Debug build
cargo build

# Release build
cargo build --release

# Run tests
cargo test --all-features

# Format code
cargo fmt

# Lint
cargo clippy -- -D warnings
```

### Windows Build Fix
If encountering `dlltool.exe: program not found`:
1. Install MinGW-w64: `pacman -S mingw-w64-x86_64-gcc` in MSYS2
2. Or use MSVC toolchain: `rustup default stable-x86_64-pc-windows-msvc`
3. Or use Docker: `docker build -t ragc .`

## Project Structure

```
ragc/
├── src/              # Source code
├── tests/            # Test suite
├── docs/             # Documentation
├── fixtures/         # Test data
├── Cargo.toml
└── Dockerfile
```

## Key Files

- `src/lib.rs` - Public API exports
- `src/compiler.rs` - Main compilation logic
- `src/binary.rs` - Binary format generation
- `src/binary_loader.rs` - Fast binary file loader
- `src/onnx_ml.rs` - ONNX ML integration (optional)

## Feature Flags

- `onnx` - Enable ONNX Runtime for NER
- `pdfium` - Enable PDFium PDF extraction

## Commit Guidelines

Use conventional commit messages:
- `feat:` - New features
- `fix:` - Bug fixes
- `test:` - Test additions
- `docs:` - Documentation
- `refactor:` - Code changes without feature change
- `chore:` - Maintenance tasks

## Testing

```bash
# All tests
cargo test

# Specific test
cargo test binary_format

# Benchmarks
cargo test benchmark --release
```