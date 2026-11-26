use crate::storage::{Edge, Node};
use csv::Writer;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    Csv,
    Markdown,
}

pub fn format_nodes(nodes: &[Node], format: OutputFormat) -> Result<String, String> {
    match format {
        OutputFormat::Text => format_nodes_text(nodes),
        OutputFormat::Json => format_nodes_json(nodes),
        OutputFormat::Csv => format_nodes_csv(nodes),
        OutputFormat::Markdown => format_nodes_markdown(nodes),
    }
}

pub fn format_edges(edges: &[Edge], format: OutputFormat) -> Result<String, String> {
    match format {
        OutputFormat::Text => format_edges_text(edges),
        OutputFormat::Json => format_edges_json(edges),
        OutputFormat::Csv => format_edges_csv(edges),
        OutputFormat::Markdown => format_edges_markdown(edges),
    }
}

pub fn format_paths(paths: &[Vec<String>], format: OutputFormat) -> Result<String, String> {
    match format {
        OutputFormat::Text => format_paths_text(paths),
        OutputFormat::Json => format_paths_json(paths),
        OutputFormat::Csv => format_paths_csv(paths),
        OutputFormat::Markdown => format_paths_markdown(paths),
    }
}

// ============ Text Format (original behavior) ============

fn format_nodes_text(nodes: &[Node]) -> Result<String, String> {
    if nodes.is_empty() {
        return Ok("No entities found".to_string());
    }

    let output: Vec<String> = nodes
        .iter()
        .map(|e| {
            let props_str = if e.properties.is_empty() {
                "{}".to_string()
            } else {
                let props: Vec<String> = e
                    .properties
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect();
                format!("{{{}}}", props.join(", "))
            };
            format!("  - {}: {}", e.id, props_str)
        })
        .collect();

    Ok(format!("Entities:\n{}", output.join("\n")))
}

fn format_edges_text(edges: &[Edge]) -> Result<String, String> {
    if edges.is_empty() {
        return Ok("No edges found".to_string());
    }

    let output: Vec<String> = edges
        .iter()
        .map(|e| format!("  - {} --{}--> {}", e.from, e.label, e.to))
        .collect();

    Ok(format!("Edges:\n{}", output.join("\n")))
}

fn format_paths_text(paths: &[Vec<String>]) -> Result<String, String> {
    if paths.is_empty() {
        return Ok("No paths found".to_string());
    }

    let output: Vec<String> = paths
        .iter()
        .map(|p| format!("  {}", p.join(" -> ")))
        .collect();

    Ok(format!("Paths:\n{}", output.join("\n")))
}

// ============ JSON Format ============

#[derive(Serialize)]
struct JsonNode<'a> {
    id: &'a str,
    label: &'a str,
    properties: HashMap<&'a str, &'a str>,
}

fn format_nodes_json(nodes: &[Node]) -> Result<String, String> {
    let json_nodes: Vec<JsonNode> = nodes
        .iter()
        .map(|n| JsonNode {
            id: &n.id,
            label: &n.label,
            properties: n
                .properties
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect(),
        })
        .collect();

    serde_json::to_string_pretty(&json_nodes).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct JsonEdge<'a> {
    from: &'a str,
    to: &'a str,
    label: &'a str,
    weight: f32,
}

fn format_edges_json(edges: &[Edge]) -> Result<String, String> {
    let json_edges: Vec<JsonEdge> = edges
        .iter()
        .map(|e| JsonEdge {
            from: &e.from,
            to: &e.to,
            label: &e.label,
            weight: e.weight,
        })
        .collect();

    serde_json::to_string_pretty(&json_edges).map_err(|e| e.to_string())
}

fn format_paths_json(paths: &[Vec<String>]) -> Result<String, String> {
    serde_json::to_string_pretty(paths).map_err(|e| e.to_string())
}

// ============ CSV Format ============

fn format_nodes_csv(nodes: &[Node]) -> Result<String, String> {
    // Collect all property keys across all nodes
    let mut all_keys: Vec<String> = vec!["id".to_string(), "label".to_string()];
    let mut seen = std::collections::HashSet::new();
    seen.insert("id".to_string());
    seen.insert("label".to_string());

    for node in nodes {
        for key in node.properties.keys() {
            if !seen.contains(key) {
                seen.insert(key.clone());
                all_keys.push(key.clone());
            }
        }
    }

    let mut writer = Writer::from_writer(vec![]);

    // Write header
    writer.write_record(&all_keys).map_err(|e| e.to_string())?;

    // Write rows
    for node in nodes {
        let mut record = Vec::with_capacity(all_keys.len());
        record.push(node.id.clone());
        record.push(node.label.clone());

        for key in &all_keys[2..] {
            record.push(node.properties.get(key).cloned().unwrap_or_default());
        }

        writer.write_record(&record).map_err(|e| e.to_string())?;
    }

    writer.flush().map_err(|e| e.to_string())?;
    let output = String::from_utf8(writer.into_inner().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(output)
}

fn format_edges_csv(edges: &[Edge]) -> Result<String, String> {
    let mut writer = Writer::from_writer(vec![]);

    writer
        .write_record(&["from", "to", "label", "weight"])
        .map_err(|e| e.to_string())?;

    for edge in edges {
        writer
            .write_record(&[&edge.from, &edge.to, &edge.label, &edge.weight.to_string()])
            .map_err(|e| e.to_string())?;
    }

    writer.flush().map_err(|e| e.to_string())?;
    let output = String::from_utf8(writer.into_inner().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(output)
}

fn format_paths_csv(paths: &[Vec<String>]) -> Result<String, String> {
    let mut writer = Writer::from_writer(vec![]);

    // Find max path length for header
    let max_len = paths.iter().map(|p| p.len()).max().unwrap_or(0);
    let mut header = Vec::with_capacity(max_len);
    for i in 0..max_len {
        header.push(format!("step_{}", i));
    }

    writer.write_record(&header).map_err(|e| e.to_string())?;

    for path in paths {
        let mut record = Vec::with_capacity(max_len);
        for step in path {
            record.push(step.clone());
        }
        // Pad with empty strings if path is shorter
        while record.len() < max_len {
            record.push("".to_string());
        }
        writer.write_record(&record).map_err(|e| e.to_string())?;
    }

    writer.flush().map_err(|e| e.to_string())?;
    let output = String::from_utf8(writer.into_inner().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    Ok(output)
}

// ============ Markdown Format ============

fn format_nodes_markdown(nodes: &[Node]) -> Result<String, String> {
    if nodes.is_empty() {
        return Ok("No entities found".to_string());
    }

    // Collect all property keys
    let mut all_keys: Vec<String> = vec!["id".to_string(), "label".to_string()];
    let mut seen = std::collections::HashSet::new();
    seen.insert("id".to_string());
    seen.insert("label".to_string());

    for node in nodes {
        for key in node.properties.keys() {
            if !seen.contains(key) {
                seen.insert(key.clone());
                all_keys.push(key.clone());
            }
        }
    }

    let mut output = String::new();

    // Header
    output.push_str("|");
    for key in &all_keys {
        output.push_str(&format!(" {} |", key));
    }
    output.push('\n');

    // Separator
    output.push_str("|");
    for _ in &all_keys {
        output.push_str(" --- |");
    }
    output.push('\n');

    // Rows
    for node in nodes {
        output.push_str("|");
        output.push_str(&format!(" {} |", node.id));
        output.push_str(&format!(" {} |", node.label));
        for key in &all_keys[2..] {
            let val = node.properties.get(key).cloned().unwrap_or_default();
            output.push_str(&format!(" {} |", val));
        }
        output.push('\n');
    }

    Ok(output)
}

fn format_edges_markdown(edges: &[Edge]) -> Result<String, String> {
    if edges.is_empty() {
        return Ok("No edges found".to_string());
    }

    let mut output = String::new();
    output.push_str("| from | to | label | weight |\n");
    output.push_str("| --- | --- | --- | --- |\n");

    for edge in edges {
        output.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            edge.from, edge.to, edge.label, edge.weight
        ));
    }

    Ok(output)
}

fn format_paths_markdown(paths: &[Vec<String>]) -> Result<String, String> {
    if paths.is_empty() {
        return Ok("No paths found".to_string());
    }

    let max_len = paths.iter().map(|p| p.len()).max().unwrap_or(0);

    let mut output = String::new();
    output.push_str("|");
    for i in 0..max_len {
        output.push_str(&format!(" step_{} |", i));
    }
    output.push('\n');

    output.push_str("|");
    for _ in 0..max_len {
        output.push_str(" --- |");
    }
    output.push('\n');

    for path in paths {
        output.push_str("|");
        for step in path {
            output.push_str(&format!(" {} |", step));
        }
        // Pad if needed
        for _ in path.len()..max_len {
            output.push_str("  |");
        }
        output.push('\n');
    }

    Ok(output)
}
