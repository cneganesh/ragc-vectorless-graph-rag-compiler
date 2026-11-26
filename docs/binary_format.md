# Binary Format for Vectorless Knowledge Engine

## Overview

Phase 2 introduces a compiled binary format (`.rustc` and `.bin` files) for pre-computed knowledge graphs. This enables microsecond query responses by eliminating runtime parsing and computation.

## File Formats

### .bin (Compiled Binary)

Binary format with magic number `RAGC` followed by pre-serialized graph data:

```
Offset  Size   Description
------  ----   -----------
0       4      Magic: "RAGC"
4       1      Version: 0x02
5       4      Node count (u32 LE)
9       4      Edge count (u32 LE)
13      ...    Nodes (serialized)
...     ...    Edgse (serialized)
```

### .rustc (Rust Source Code)

Rust source code that can be compiled into an optimized binary:

```rust
pub const NODE_COUNT: usize = N;
pub static NODES: [(usize; 32); NODE_COUNT] = [...];
pub static NODE_LABELS: &[&str] = &[...];
pub static EDGES: [(u32; 3); EDGE_COUNT] = [...];
pub static TYPE_INDICES: &[(&str, &[usize])] = &[...];
```

## API

### Compilation

```rust
use ragc::{compile_to_rustc, BinaryOptions};

let options = BinaryOptions {
    enable_bloom: false,
    precompute_type_index: true,
    include_snippets: false,
};

compile_to_rustc(&store, out_path, &options)?;
```

### Fast Querying

```rust
use ragc::CompiledWorkspace;

let compiled = CompiledWorkspace::load(path)?;

// O(1) count by entity type
let person_count = compiled.count_by_type("Person");

// O(1) entity type index lookup
let nodes = compiled.get_nodes_by_type("Organization");

// Neighbor lookup
let edges = compiled.get_neighbors("Person_0");

// Convert back to GraphStore if needed for pathfinding
let store = compiled.to_graph_store();
```

## Pre-computed Indices

1. **Type Index**: HashMap from entity label to node indices (for entity count queries)
2. **Bloom Filters** (optional): Probabilistic data structures for negative lookups
3. **Neighbor Index**: Edges grouped by source node (future optimization)

## Performance Characteristics

| Operation | Phase 1 (JSONL) | Phase 2 (Binary) |
|-----------|-----------------|------------------|
| Load time | ~10ms           | ~1ms             |
| Count by type | O(n) scan   | O(1) lookup      |
| Path query | O(V+E) A*    | O(V+E) A* (needs GraphStore) |

## Integration with Query Engine

The query module (`src/query.rs`) now automatically prefers binary format when available:

```rust
// Try .bin first, fall back to JSONL
fn load_workspace(workspace: &Path) -> Result<GraphStore, String> {
    let bin_path = workspace.with_extension("bin");
    if bin_path.exists() {
        let compiled = CompiledWorkspace::load(&bin_path)?;
        return Ok(compiled.to_graph_store());
    }
    GraphStore::load(workspace)
}
```

## Build Verification

Run tests to verify binary compilation:
```bash
cargo test --test count_mode_test
```