use std::path::{Path, PathBuf};

pub fn compile(input: &Path, schema: &Path, out: &Path) -> Result<(), String> {
    // Pass 0: load schema
    // Pass 1: token tree
    // Pass 2: pattern matcher
    // Pass 3: scorer
    // Pass 4: leiden
    // Pass 5: signatures
    // Pass 6: persist
    let _ = input;
    let _ = schema;
    let _ = out;
    Err("Not implemented yet — Phase 0 scaffold only".to_string())
}

pub fn update(input: &Path, workspace: &Path, out: Option<&Path>) -> Result<(), String> {
    let _ = input;
    let _ = workspace;
    let _ = out;
    Err("Not implemented yet — Phase 0 scaffold only".to_string())
}
