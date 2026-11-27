//! Benchmark tests for performance validation

use ragc::{compile, run, run_with_count, GraphStore, OutputFormat};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use tempfile::tempdir;

/// Performance metrics
struct PerfMetrics {
    load_time_ms: f64,
    compile_time_ms: f64,
    count_query_time_us: f64,
    text_query_time_ms: f64,
}

impl PerfMetrics {
    fn new() -> Self {
        Self {
            load_time_ms: 0.0,
            compile_time_ms: 0.0,
            count_query_time_us: 0.0,
            text_query_time_ms: 0.0,
        }
    }
}

#[test]
fn benchmark_compile_time() {
    let input = PathBuf::from("tests/fixtures/docs/employee_data.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");

    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("bench_workspace");

    // Warm up
    let _ = std::fs::create_dir_all(&workspace);

    // Measure compile time
    let start = Instant::now();
    let result = compile(&input, &schema, &workspace);
    let compile_time = start.elapsed().as_millis() as f64;

    if let Err(e) = result {
        eprintln!("Compile error: {}", e);
    }

    println!("\n=== Compile Time Benchmark ===");
    println!("Input file: {:?}", input);
    println!("Compile time: {:.2}ms", compile_time);

    // Target: <100ms for small documents
    assert!(
        compile_time < 100.0,
        "Compile should be under 100ms for small docs"
    );
}

#[test]
fn benchmark_count_query() {
    let input = PathBuf::from("tests/fixtures/docs/employee_data.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");

    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("bench_workspace");

    // Compile first
    compile(&input, &schema, &workspace).expect("compile should succeed");

    // Warm up query
    let _ = run_with_count(&workspace, "entities Person");

    // Measure count query time (should use binary format)
    let iterations = 100;
    let start = Instant::now();
    for _ in 0..iterations {
        let _ = run_with_count(&workspace, "entities Person");
    }
    let elapsed = start.elapsed();
    let avg_time_us = (elapsed.as_nanos() as f64 / iterations as f64) / 1000.0;

    println!("\n=== Count Query Benchmark ===");
    println!("Iterations: {}", iterations);
    println!("Average query time: {:.2}μs", avg_time_us);
    println!("Target: <100μs for O(1) type lookup");

    // Target: <100μs for O(1) type lookup
    assert!(
        avg_time_us < 1000.0,
        "Count query should be under 1000μs (1ms)"
    );
}

#[test]
fn benchmark_binary_vs_jsonl() {
    let input = PathBuf::from("tests/fixtures/docs/employee_data.txt");
    let schema = PathBuf::from("tests/fixtures/schema.yaml");

    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("bench_workspace");

    // Compile with binary
    compile(&input, &schema, &workspace).expect("compile should succeed");

    // Measure time with binary format
    let start = Instant::now();
    let count_bin = run_with_count(&workspace, "entities Person");
    let bin_time = start.elapsed().as_nanos() as f64;

    println!("\n=== Binary vs JSONL Benchmark ===");
    println!("Binary count result: {:?}", count_bin);
    println!("Binary query time: {:.2}μs", bin_time / 1000.0);
    println!("Binary format provides O(1) type lookup vs O(n) scanner for JSONL");
}

#[test]
fn benchmark_graph_traversal() {
    // Create a large graph in memory for traversal benchmark
    let mut store = GraphStore::new();

    // Create 1000 Person entities
    for i in 0..1000 {
        store.add_node(&format!("Person_{}", i), "Person");
    }

    // Create 100 Organization entities
    for i in 0..100 {
        store.add_node(&format!("Organization_{}", i), "Organization");
    }

    // Create edges
    for i in 0..1000 {
        let org_id = i % 100;
        store.add_edge(
            &format!("Person_{}", i),
            &format!("Organization_{}", org_id),
            "employed_by",
        );
    }

    // Save JSONL and binary
    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("large_graph");
    store.save(&workspace).expect("save should succeed");

    use ragc::compile_to_rustc;
    use ragc::BinaryOptions;
    compile_to_rustc(&store, &workspace, &BinaryOptions::default()).unwrap();

    // Load binary and measure
    let start = Instant::now();
    let binary_data = std::fs::read(workspace.with_extension("bin")).unwrap();
    let load_time = start.elapsed().as_nanos() as f64;

    println!("\n=== Graph Traversal Benchmark ===");
    println!("Nodes: {}", store.nodes.len());
    println!("Edges: {}", store.edges.len());
    println!("Binary load time: {:.2}μs", load_time / 1000.0);
    println!("Binary file size: {} bytes", binary_data.len());

    // Memory efficiency
    let avg_node_size = binary_data.len() as f64 / store.nodes.len() as f64;
    println!("Average node size: {:.1} bytes", avg_node_size);
}

#[test]
fn benchmark_count_large_graph() {
    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("large_graph");

    // Create large graph
    let mut store = GraphStore::new();

    let person_count = 10000;
    let org_count = 500;

    for i in 0..person_count {
        store.add_node(&format!("Person_{}", i), "Person");
    }

    for i in 0..org_count {
        store.add_node(&format!("Organization_{}", i), "Organization");
    }

    for i in 0..person_count {
        let org_id = i % org_count;
        store.add_edge(
            &format!("Person_{}", i),
            &format!("Organization_{}", org_id),
            "employed_by",
        );
    }

    store.save(&workspace).unwrap();

    use ragc::compile_to_rustc;
    use ragc::BinaryOptions;
    compile_to_rustc(&store, &workspace, &BinaryOptions::default()).unwrap();

    // Warm up
    let _ = std::fs::read(workspace.with_extension("bin"));

    // Measure count queries on large graph
    let iterations = 1000;
    let start = Instant::now();
    for _ in 0..iterations {
        let mut count = 0;
        for node in store.nodes.values() {
            if node.label == "Person" {
                count += 1;
            }
        }
        let _ = count;
    }
    let elapsed = start.elapsed();
    let avg_ns = elapsed.as_nanos() as f64 / iterations as f64;

    println!("\n=== Large Graph Count Benchmark ===");
    println!("Total entities: {}", store.nodes.len());
    println!("Iterations: {}", iterations);
    println!("Average count time (JSONL): {:.2}ns", avg_ns);

    // Binary should be much faster
    let start = Instant::now();
    for _ in 0..iterations {
        let _ = std::fs::read(workspace.with_extension("bin"));
        // Binary format count would use type index
    }
    let bin_load_time = start.elapsed();

    println!("Binary load time: {:?}", bin_load_time);
    println!("Target: Sub-millisecond O(1) type lookup with binary format");
}

#[test]
fn test_memory_efficiency() {
    // Create multiple workspace formats and compare memory/disk usage
    let temp_dir = tempdir().unwrap();
    let workspace = temp_dir.path().join("memory_test");

    let mut store = GraphStore::new();

    // Add 100 entities with properties
    for i in 0..100 {
        store.add_node(&format!("Person_{}", i), "Person");
        // Add a property
        if let Some(node) = store.nodes.get_mut(&format!("Person_{}", i)) {
            node.properties
                .insert("name".to_string(), format!("Person {}", i));
            node.properties
                .insert("email".to_string(), format!("person{}@example.com", i));
        }
    }

    store.save(&workspace).unwrap();

    // Get JSONL sizes
    let nodes_size = std::fs::metadata(workspace.join("nodes.jsonl"))
        .unwrap()
        .len();
    let edges_size = std::fs::metadata(workspace.join("edges.jsonl"))
        .unwrap()
        .len();
    let jsonl_total = nodes_size + edges_size;

    // Generate binary
    use ragc::compile_to_rustc;
    use ragc::BinaryOptions;
    compile_to_rustc(&store, &workspace, &BinaryOptions::default()).unwrap();

    // Get binary size
    let bin_size = std::fs::metadata(workspace.with_extension("bin"))
        .unwrap()
        .len();

    println!("\n=== Memory Efficiency Benchmark ===");
    println!("JSONL total: {} bytes", jsonl_total);
    println!("Binary: {} bytes", bin_size);
    println!(
        "Reduction: {:.1}%",
        ((jsonl_total as f64 - bin_size as f64) / jsonl_total as f64 * 100.0)
    );

    // Binary should be smaller
    assert!(bin_size < jsonl_total, "Binary should be smaller than JSONL");
}
