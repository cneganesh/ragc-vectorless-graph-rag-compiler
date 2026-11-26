use std::collections::HashMap;

use petgraph::graph::{Edge as PetEdge, Graph, NodeIndex};
use petgraph::visit::EdgeRef;

/// Graph storage using petgraph for efficient traversal
pub struct GraphStore {
    pub nodes: HashMap<String, Node>,
    pub edges: Vec<Edge>,
    /// petgraph representation for efficient traversal
    pub graph: Graph<NodeData, EdgeData>,
    /// Map from node ID to petgraph NodeIndex
    node_indices: HashMap<String, NodeIndex>,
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
        self.graph.add_edge(from_idx, to_idx, EdgeData {
            label: label.to_string(),
            weight: 1.0,
        });
    }

    /// Get neighbors of a node by ID
    pub fn neighbors(&self, id: &str) -> Vec<(String, String)> {
        match self.node_indices.get(id) {
            Some(&idx) => self.graph
                .neighbors(idx)
                .map(|neighbor| {
                    let node = &self.graph[neighbor];
                    let (label, weight) = self.graph
                        .edge_weight(self.graph.find_edge(idx, neighbor).unwrap())
                        .map(|e| (e.label.clone(), e.weight))
                        .unwrap_or_default();
                    (node.id.clone(), label)
                })
                .collect(),
            None => Vec::new(),
        }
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
        ).map(|(_, path)| {
            path.iter().map(|&i| self.graph[i].id.clone()).collect()
        })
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