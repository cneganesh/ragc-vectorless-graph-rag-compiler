//! Runtime loader for compiled .bin files
//!
//! Provides fast loading of pre-compiled knowledge graphs with O(1) query lookups.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::Path;

use crate::storage::{Edge, EdgeData, GraphStore, Node, NodeData};
use crate::NodeIndex;

/// Version magic number check
const MAGIC: &[u8; 4] = b"RAGC";
const VERSION: u8 = 0x02;

/// Loaded binary workspace with pre-computed indices
pub struct CompiledWorkspace {
    /// Pre-computed nodes
    pub nodes: Vec<Node>,
    /// Pre-computed edges
    pub edges: Vec<Edge>,
    /// Index: entity type -> node indices
    pub type_index: HashMap<String, Vec<usize>>,
    /// Size in bytes
    pub size_bytes: u64,
}

impl CompiledWorkspace {
    /// Load a compiled .bin file
    pub fn load(path: &Path) -> Result<Self, String> {
        let data = fs::read(path).map_err(|e| format!("Failed to read binary file: {}", e))?;

        Self::from_bytes(&data, path.metadata().map(|m| m.len()).unwrap_or(0))
    }

    /// Load from raw bytes (useful for testing)
    pub fn from_bytes(data: &[u8], size: u64) -> Result<Self, String> {
        let mut cursor = Cursor::new(data);

        // Verify magic number
        let mut magic = [0u8; 4];
        cursor
            .read_exact(&mut magic)
            .map_err(|e| format!("Failed to read magic: {}", e))?;
        if &magic != MAGIC {
            return Err(format!(
                "Invalid magic number: expected {:?}, got {:?}",
                MAGIC, magic
            ));
        }

        // Verify version
        let mut version = [0u8; 1];
        cursor
            .read_exact(&mut version)
            .map_err(|e| format!("Failed to read version: {}", e))?;
        if version[0] != VERSION {
            return Err(format!(
                "Unsupported version: {} (expected {})",
                version[0], VERSION
            ));
        }

        let mut result = Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            type_index: HashMap::new(),
            size_bytes: size,
        };

        // Read node count
        let mut node_count = [0u8; 4];
        cursor
            .read_exact(&mut node_count)
            .map_err(|e| format!("Failed to read node count: {}", e))?;
        let node_count = u32::from_le_bytes(node_count) as usize;

        // Read edge count
        let mut edge_count = [0u8; 4];
        cursor
            .read_exact(&mut edge_count)
            .map_err(|e| format!("Failed to read edge count: {}", e))?;
        let edge_count = u32::from_le_bytes(edge_count) as usize;

        // Load nodes
        for _ in 0..node_count {
            let mut len = [0u8; 2];
            cursor
                .read_exact(&mut len)
                .map_err(|e| format!("Failed to read ID length: {}", e))?;
            let id_len = u16::from_le_bytes(len) as usize;

            let mut id_bytes = vec![0u8; id_len];
            cursor
                .read_exact(&mut id_bytes)
                .map_err(|e| format!("Failed to read ID: {}", e))?;
            let id = String::from_utf8(id_bytes).map_err(|e| format!("Invalid ID UTF-8: {}", e))?;

            cursor
                .read_exact(&mut len)
                .map_err(|e| format!("Failed to read label length: {}", e))?;
            let label_len = u16::from_le_bytes(len) as usize;

            let mut label_bytes = vec![0u8; label_len];
            cursor
                .read_exact(&mut label_bytes)
                .map_err(|e| format!("Failed to read label: {}", e))?;
            let label = String::from_utf8(label_bytes)
                .map_err(|e| format!("Invalid label UTF-8: {}", e))?;

            cursor
                .read_exact(&mut len)
                .map_err(|e| format!("Failed to read props count: {}", e))?;
            let props_count = u16::from_le_bytes(len) as usize;

            let mut properties = HashMap::new();
            for _ in 0..props_count {
                let mut short_len = [0u8; 1];
                cursor
                    .read_exact(&mut short_len)
                    .map_err(|e| format!("Failed to read prop key length: {}", e))?;
                let key_len = short_len[0] as usize;

                let mut key_bytes = vec![0u8; key_len];
                cursor
                    .read_exact(&mut key_bytes)
                    .map_err(|e| format!("Failed to read prop key: {}", e))?;
                let key = String::from_utf8(key_bytes)
                    .map_err(|e| format!("Invalid prop key UTF-8: {}", e))?;

                cursor
                    .read_exact(&mut len)
                    .map_err(|e| format!("Failed to read prop value length: {}", e))?;
                let value_len = u16::from_le_bytes(len) as usize;

                let mut value_bytes = vec![0u8; value_len];
                cursor
                    .read_exact(&mut value_bytes)
                    .map_err(|e| format!("Failed to read prop value: {}", e))?;
                let value = String::from_utf8(value_bytes)
                    .map_err(|e| format!("Invalid prop value UTF-8: {}", e))?;

                properties.insert(key, value);
            }

            // Track for type index
            result
                .type_index
                .entry(label.clone())
                .or_default()
                .push(result.nodes.len());

            result.nodes.push(Node {
                id,
                label,
                properties,
            });
        }

        // Load edges
        for _ in 0..edge_count {
            let mut len = [0u8; 2];
            cursor
                .read_exact(&mut len)
                .map_err(|e| format!("Failed to read edge from length: {}", e))?;
            let from_len = u16::from_le_bytes(len) as usize;

            let mut from_bytes = vec![0u8; from_len];
            cursor
                .read_exact(&mut from_bytes)
                .map_err(|e| format!("Failed to read edge from: {}", e))?;
            let from = String::from_utf8(from_bytes)
                .map_err(|e| format!("Invalid edge from UTF-8: {}", e))?;

            cursor
                .read_exact(&mut len)
                .map_err(|e| format!("Failed to read edge to length: {}", e))?;
            let to_len = u16::from_le_bytes(len) as usize;

            let mut to_bytes = vec![0u8; to_len];
            cursor
                .read_exact(&mut to_bytes)
                .map_err(|e| format!("Failed to read edge to: {}", e))?;
            let to =
                String::from_utf8(to_bytes).map_err(|e| format!("Invalid edge to UTF-8: {}", e))?;

            let mut short_len = [0u8; 1];
            cursor
                .read_exact(&mut short_len)
                .map_err(|e| format!("Failed to read edge label length: {}", e))?;
            let label_len = short_len[0] as usize;

            let mut label_bytes = vec![0u8; label_len];
            cursor
                .read_exact(&mut label_bytes)
                .map_err(|e| format!("Failed to read edge label: {}", e))?;
            let label = String::from_utf8(label_bytes)
                .map_err(|e| format!("Invalid edge label UTF-8: {}", e))?;

            let mut weight = [0u8; 4];
            cursor
                .read_exact(&mut weight)
                .map_err(|e| format!("Failed to read edge weight: {}", e))?;
            let weight = f32::from_le_bytes(weight);

            result.edges.push(Edge {
                from,
                to,
                label,
                weight,
            });
        }

        Ok(result)
    }

    /// Get count of entities by type - O(1) lookup
    pub fn count_by_type(&self, type_name: &str) -> usize {
        self.type_index.get(type_name).map(|v| v.len()).unwrap_or(0)
    }

    /// Get nodes by type
    pub fn get_nodes_by_type(&self, type_name: &str) -> Vec<&Node> {
        self.type_index
            .get(type_name)
            .map(|ids| ids.iter().map(|&i| &self.nodes[i]).collect())
            .unwrap_or_default()
    }

    /// Get neighbors by source node ID
    pub fn get_neighbors(&self, from: &str) -> Vec<&Edge> {
        self.edges.iter().filter(|e| e.from == from).collect()
    }

    /// Convert to GraphStore for compatibility with existing code
    pub fn to_graph_store(&self) -> GraphStore {
        let mut store = GraphStore::new();

        // Add all nodes with property indices
        for node in &self.nodes {
            store.nodes.insert(node.id.clone(), node.clone());

            // Add to petgraph
            let idx = store.graph.add_node(NodeData {
                id: node.id.clone(),
                label: node.label.clone(),
            });
            store.node_indices.insert(node.id.clone(), idx);
        }

        // Add all edges
        for edge in &self.edges {
            store.edges.push(edge.clone());

            let from_idx = *store.node_indices.get(&edge.from).unwrap_or(&NodeIndex::new(0));
            let to_idx = *store.node_indices.get(&edge.to).unwrap_or(&NodeIndex::new(0));
            store.graph.add_edge(
                from_idx,
                to_idx,
                EdgeData {
                    label: edge.label.clone(),
                    weight: edge.weight,
                },
            );
        }

        store
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_roundtrip() {
        let mut original = GraphStore::new();
        original.add_node("Person_0", "Person");
        original.add_node("Organization_0", "Organization");
        original.add_edge("Person_0", "Organization_0", "employed_by");

        // Generate binary
        let temp_dir = tempdir().unwrap();
        let bin_path = temp_dir.path().join("test.bin");
        let binary_data = generate_test_binary_format(&original);
        std::fs::write(&bin_path, binary_data).unwrap();

        // Load it back
        let loaded = CompiledWorkspace::load(&bin_path).unwrap();

        assert_eq!(loaded.nodes.len(), 2);
        assert_eq!(loaded.edges.len(), 1);
        assert_eq!(loaded.count_by_type("Person"), 1);
        assert_eq!(loaded.count_by_type("Organization"), 1);

        // Convert to GraphStore and verify
        let back = loaded.to_graph_store();
        assert_eq!(back.nodes.len(), 2);
        assert_eq!(back.edges.len(), 1);
    }

    fn generate_test_binary_format(store: &GraphStore) -> Vec<u8> {
        let mut bytes = Vec::new();

        bytes.extend_from_slice(b"RAGC");
        bytes.push(0x02);
        bytes.extend_from_slice(&(store.nodes.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(store.edges.len() as u32).to_le_bytes());

        for node in store.nodes.values() {
            let id_bytes = node.id.as_bytes();
            bytes.extend_from_slice(&(id_bytes.len() as u16).to_le_bytes());
            bytes.extend_from_slice(id_bytes);

            let label_bytes = node.label.as_bytes();
            bytes.extend_from_slice(&(label_bytes.len() as u16).to_le_bytes());
            bytes.extend_from_slice(label_bytes);

            bytes.extend_from_slice(&(node.properties.len() as u16).to_le_bytes());

            for (key, value) in &node.properties {
                let k_bytes = key.as_bytes();
                bytes.extend_from_slice(&(k_bytes.len() as u8).to_le_bytes());
                bytes.extend_from_slice(k_bytes);

                let v_bytes = value.as_bytes();
                bytes.extend_from_slice(&(v_bytes.len() as u16).to_le_bytes());
                bytes.extend_from_slice(v_bytes);
            }
        }

        for edge in &store.edges {
            let from_bytes = edge.from.as_bytes();
            bytes.extend_from_slice(&(from_bytes.len() as u16).to_le_bytes());
            bytes.extend_from_slice(from_bytes);

            let to_bytes = edge.to.as_bytes();
            bytes.extend_from_slice(&(to_bytes.len() as u16).to_le_bytes());
            bytes.extend_from_slice(to_bytes);

            let label_bytes = edge.label.as_bytes();
            bytes.extend_from_slice(&(label_bytes.len() as u8).to_le_bytes());
            bytes.extend_from_slice(label_bytes);

            bytes.extend_from_slice(&edge.weight.to_le_bytes());
        }

        bytes
    }
}
