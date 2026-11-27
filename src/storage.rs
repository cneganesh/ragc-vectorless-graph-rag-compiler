use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use petgraph::graph::Graph;

/// Re-export NodeIndex for external use
pub use petgraph::graph::NodeIndex;

/// Graph storage using petgraph for efficient traversal
pub struct GraphStore {
    pub nodes: HashMap<String, Node>,
    pub edges: Vec<Edge>,
    /// petgraph representation for efficient traversal
    pub graph: Graph<NodeData, EdgeData>,
    /// Map from node ID to petgraph NodeIndex
    pub node_indices: HashMap<String, NodeIndex>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub weight: f32,
}

/// Internal node data for petgraph
#[derive(Debug, Clone)]
pub struct NodeData {
    pub id: String,
    pub label: String,
}

/// Internal edge data for petgraph
#[derive(Debug, Clone)]
pub struct EdgeData {
    pub label: String,
    pub weight: f32,
}

impl GraphStore {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
            graph: Graph::new(),
            node_indices: HashMap::new(),
        }
    }

    pub fn add_node(&mut self, id: &str, label: &str) {
        // Add to HashMap
        self.nodes.entry(id.to_string()).or_insert(Node {
            id: id.to_string(),
            label: label.to_string(),
            properties: HashMap::new(),
        });

        // Add to petgraph
        if !self.node_indices.contains_key(id) {
            let idx = self.graph.add_node(NodeData {
                id: id.to_string(),
                label: label.to_string(),
            });
            self.node_indices.insert(id.to_string(), idx);
        }
    }

    pub fn add_edge(&mut self, from: &str, to: &str, label: &str) {
        self.edges.push(Edge {
            from: from.to_string(),
            to: to.to_string(),
            label: label.to_string(),
            weight: 1.0,
        });

        // Add to petgraph
        let from_idx = *self.node_indices.get(from).unwrap_or(&NodeIndex::new(0));
        let to_idx = *self.node_indices.get(to).unwrap_or(&NodeIndex::new(0));
        self.graph.add_edge(
            from_idx,
            to_idx,
            EdgeData {
                label: label.to_string(),
                weight: 1.0,
            },
        );
    }

    /// Get the other endpoint and label of each incident edge.
    pub fn neighbors(&self, id: &str) -> Vec<(String, String)> {
        use petgraph::visit::EdgeRef;
        use petgraph::Direction::{Incoming, Outgoing};

        let Some(&index) = self.node_indices.get(id) else {
            return Vec::new();
        };
        self.graph
            .edges_directed(index, Outgoing)
            .map(|edge| (edge.target(), edge.weight()))
            .chain(
                self.graph
                    .edges_directed(index, Incoming)
                    .filter(|edge| edge.source() != index)
                    .map(|edge| (edge.source(), edge.weight())),
            )
            .map(|(other, edge)| (self.graph[other].id.clone(), edge.label.clone()))
            .collect()
    }

    /// Find shortest path between two nodes using A*
    pub fn find_path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        use petgraph::algo::astar;

        let from_idx = *self.node_indices.get(from)?;
        let to_idx = *self.node_indices.get(to)?;

        astar(
            &self.graph,
            from_idx,
            move |i| i == to_idx,
            |_| 1.0,
            |_| 0.0,
        )
        .map(|(_, path)| path.iter().map(|&i| self.graph[i].id.clone()).collect())
    }

    /// Get all entities (nodes by label type)
    pub fn get_entities(&self, label: &str) -> Vec<&Node> {
        self.nodes.values().filter(|n| n.label == label).collect()
    }
}

impl Default for GraphStore {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphStore {
    /// Save workspace to .rag directory in JSONL format
    pub fn save(&self, workspace: &Path) -> Result<(), String> {
        fs::create_dir_all(workspace).map_err(|e| e.to_string())?;

        // Write nodes.jsonl
        let nodes_file = workspace.join("nodes.jsonl");
        let mut nodes_out = File::create(&nodes_file).map_err(|e| e.to_string())?;
        for node in self.nodes.values() {
            let line = serde_json::to_string(node).map_err(|e| e.to_string())?;
            writeln!(nodes_out, "{}", line).map_err(|e| e.to_string())?;
        }

        // Write edges.jsonl
        let edges_file = workspace.join("edges.jsonl");
        let mut edges_out = File::create(&edges_file).map_err(|e| e.to_string())?;
        for edge in &self.edges {
            let line = serde_json::to_string(edge).map_err(|e| e.to_string())?;
            writeln!(edges_out, "{}", line).map_err(|e| e.to_string())?;
        }

        Ok(())
    }

    /// Load workspace from .rag directory in JSONL format
    pub fn load(workspace: &Path) -> Result<Self, String> {
        if !workspace.exists() {
            return Err(format!("Workspace not found: {:?}", workspace));
        }

        let mut store = Self::new();

        // Load nodes
        let nodes_file = workspace.join("nodes.jsonl");
        if nodes_file.exists() {
            let file = File::open(&nodes_file).map_err(|e| e.to_string())?;
            for line in BufReader::new(file).lines() {
                let line = line.map_err(|e| e.to_string())?;
                if !line.is_empty() {
                    let node: Node = serde_json::from_str(&line).map_err(|e| e.to_string())?;
                    let id = node.id.clone();
                    let label = node.label.clone();
                    store.nodes.insert(id.clone(), node);

                    // Also add to petgraph
                    let idx = store.graph.add_node(NodeData {
                        id: id.clone(),
                        label,
                    });
                    store.node_indices.insert(id, idx);
                }
            }
        }

        // Load edges
        let edges_file = workspace.join("edges.jsonl");
        if edges_file.exists() {
            let file = File::open(&edges_file).map_err(|e| e.to_string())?;
            for line in BufReader::new(file).lines() {
                let line = line.map_err(|e| e.to_string())?;
                if !line.is_empty() {
                    let edge: Edge = serde_json::from_str(&line).map_err(|e| e.to_string())?;
                    let (from, to, label, weight) = (
                        edge.from.clone(),
                        edge.to.clone(),
                        edge.label.clone(),
                        edge.weight,
                    );
                    store.edges.push(edge);

                    // Also add to petgraph
                    let from_idx = *store.node_indices.get(&from).unwrap_or(&NodeIndex::new(0));
                    let to_idx = *store.node_indices.get(&to).unwrap_or(&NodeIndex::new(0));
                    store
                        .graph
                        .add_edge(from_idx, to_idx, EdgeData { label, weight });
                }
            }
        }

        Ok(store)
    }
}
