use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn query(manifest: &Path, as_of: u64, groups: &[&str], question: &[&str]) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ragc"));
    command.args(["catalog", "--manifest"]).arg(manifest);
    command.args(["--as-of", &as_of.to_string()]);
    for group in groups {
        command.args(["--group", group]);
    }
    let output = command.args(question).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer = serde_json::from_slice(&output.stdout).unwrap();
    println!("t={as_of} groups={groups:?} {question:?}: {answer}");
    answer
}

#[test]
fn snapshot_selection_enforces_time_access_and_removal() {
    let fixture = tempfile::tempdir().unwrap();
    let directory = fixture.path();
    let manifest = directory.join("snapshots.json");
    std::fs::write(&manifest, json!([
        {"source":"catalog","version":"v3","file":"future.csv","effective_at":400,"expires_at":500,"audience":["staff"]},
        {"source":"catalog","version":"v1","file":"initial.csv","effective_at":100,"expires_at":500,"audience":["staff"]},
        {"source":"notes","version":"n1","file":"notes.csv","effective_at":100,"expires_at":500,"audience":["auditors"]},
        {"source":"catalog","version":"v2","file":"current.csv","effective_at":200,"expires_at":300,"audience":["staff","auditors"]},
        {"source":"hidden","version":"h1","file":"missing-private.csv","effective_at":100,"expires_at":500,"audience":[]}
    ]).to_string()).unwrap();
    let header = "service,relation,value\n";
    std::fs::write(
        directory.join("initial.csv"),
        format!("{header}Payments,owner,Commerce\nBilling,depends_on,Payments\n"),
    )
    .unwrap();
    std::fs::write(
        directory.join("current.csv"),
        format!("{header}Payments,owner,Platform\n"),
    )
    .unwrap();
    std::fs::write(
        directory.join("notes.csv"),
        format!("{header}Payments,owner,Infra\n"),
    )
    .unwrap();
    let owner = ["owner", "Payments"];
    let dependency = ["dependency", "Billing", "Payments"];

    let historical = query(&manifest, 199, &["staff"], &owner);
    assert_eq!(historical["claims"][0]["value"], "Commerce");
    assert_eq!(
        query(&manifest, 199, &["staff"], &dependency)["status"],
        "verified"
    );

    let current = query(&manifest, 200, &["staff"], &owner);
    assert_eq!(
        current,
        json!({"status":"verified","claims":[
            {"value":"Platform","evidence":[{"file":"current.csv","line":2,
             "snapshot":{"source":"catalog","version":"v2","effective_at":200,"expires_at":300}}]}
        ]})
    );
    assert_eq!(
        query(&manifest, 200, &["staff"], &dependency),
        json!({
            "status":"unverified", "claims":[]
        })
    );

    let conflict = query(&manifest, 200, &["staff", "auditors"], &owner);
    assert_eq!(conflict["status"], "conflicting");
    assert_eq!(conflict["claims"][0]["value"], "Infra");
    assert_eq!(conflict["claims"][1]["value"], "Platform");
    assert_eq!(
        query(&manifest, 200, &[], &owner),
        json!({"status":"unverified","claims":[]})
    );
    assert_eq!(
        query(&manifest, 300, &["staff"], &owner),
        json!({"status":"unverified","claims":[]})
    );
}

#[test]
fn inaccessible_newer_snapshot_does_not_expose_older_public_facts() {
    let fixture = tempfile::tempdir().unwrap();
    let manifest = fixture.path().join("snapshots.json");
    std::fs::write(&manifest, json!([
        {"source":"catalog","version":"v1","file":"missing-old.csv","effective_at":100,"expires_at":500,"audience":["staff"]},
        {"source":"catalog","version":"v2","file":"missing-private.csv","effective_at":200,"expires_at":500,"audience":["admins"]}
    ]).to_string()).unwrap();
    assert_eq!(
        query(&manifest, 200, &["staff"], &["owner", "Payments"]),
        json!({
            "status":"unverified","claims":[]
        })
    );
}

#[test]
fn ambiguous_manifest_fails_before_reading_sources() {
    let fixture = tempfile::tempdir().unwrap();
    let manifest = fixture.path().join("snapshots.json");
    std::fs::write(&manifest, json!([
        {"source":"catalog","version":"v1","file":"missing.csv","effective_at":100,"expires_at":500,"audience":["staff"]},
        {"source":"catalog","version":"v2","file":"missing.csv","effective_at":100,"expires_at":500,"audience":["staff"]}
    ]).to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ragc"))
        .args(["catalog", "--manifest"])
        .arg(manifest)
        .args(["--as-of", "200", "--group", "staff", "owner", "Payments"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Duplicate catalog snapshot"));
}
