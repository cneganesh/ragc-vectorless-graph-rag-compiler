use std::path::Path;
use std::collections::HashMap;

/// Simple in-memory graph storage for Phase 0/1
/// Will be replaced with sled-backed storage later when build is fixed
pub struct GraphStore {
    pub nodes: HashMap<String, Node>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub weight: f32,
}

impl GraphStore {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
        }
    }

    pub fn add_node(&mut self, id: &str, label: &str) {
        self.nodes.entry(id.to_string()).or_insert(Node {
            id: id.to_string(),
            label: label.to_string(),
            properties: HashMap::new(),
        });
    }

    pub fn add_edge(&mut self, from: &str, to: &str, label: &str) {
        self.edges.push(Edge {
            from: from.to_string(),
            to: to.to_string(),
            label: label.to_string(),
            weight: 1.0,
        });
    }
}

impl Default for GraphStore {
    fn default() -> Self {
        Self::new()
    }
}

pub fn persist(workspace: &Path) -> Result<(), String> {
    let _ = workspace;
    Err("Not implemented yet — Phase 0 scaffold only".to_string())
}