use std::process::Command;

use serde_json::Value;

fn query(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_ragc"))
        .args([
            "catalog",
            "--source",
            "tests/fixtures/catalog/services.csv",
            "--source",
            "tests/fixtures/catalog/runbook.csv",
        ])
        .args(args)
        .output()
        .expect("run catalog command");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: Value = serde_json::from_slice(&output.stdout).expect("JSON catalog result");
    println!("{}: {}", args.join(" "), answer);
    answer
}

#[test]
fn service_catalog_questions_return_evidence_or_abstain() {
    let owner = query(&["owner", "Payments"]);
    assert_eq!(owner["status"], "verified");
    assert_eq!(owner["claims"][0]["value"], "Commerce");
    assert_eq!(owner["claims"][0]["evidence"][0]["line"], 2);

    let dependents = query(&["dependents", "Payments"]);
    assert_eq!(dependents["status"], "verified");
    let claims = dependents["claims"].as_array().unwrap();
    assert_eq!(claims.len(), 2);
    assert_eq!(claims[0]["value"], "Billing");
    assert_eq!(claims[1]["value"], "Reporting");
    assert_eq!(claims[1]["evidence"].as_array().unwrap().len(), 2);

    let conflict = query(&["owner", "Billing"]);
    assert_eq!(conflict["status"], "conflicting");
    assert_eq!(conflict["claims"][0]["value"], "Finance");
    assert_eq!(conflict["claims"][1]["value"], "Revenue Operations");

    let unknown = query(&["dependency", "Reporting", "Billing"]);
    assert_eq!(unknown["status"], "unverified");
    assert!(unknown["claims"].as_array().unwrap().is_empty());

    let known = query(&["dependency", "Reporting", "Payments"]);
    assert_eq!(known["status"], "verified");
    assert_eq!(known["claims"][0]["evidence"].as_array().unwrap().len(), 2);
}

#[test]
fn malformed_catalog_fails_instead_of_returning_a_partial_answer() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("invalid.csv");
    std::fs::write(
        &path,
        "service,relation,value\nPayments,owner,Commerce\nBilling,unknown,Finance\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ragc"))
        .args(["catalog", "--source"])
        .arg(path)
        .args(["owner", "Payments"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid.csv"));
}

#[test]
fn withdrawn_dependency_is_absent_from_the_next_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("catalog.csv");
    let header = "service,relation,value\n";
    let run = || {
        let output = Command::new(env!("CARGO_BIN_EXE_ragc"))
            .args(["catalog", "--source"])
            .arg(&path)
            .args(["dependency", "Billing", "Payments"])
            .output()
            .unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    std::fs::write(&path, format!("{header}Billing,depends_on,Payments\n")).unwrap();
    assert_eq!(run()["status"], "verified");
    std::fs::write(&path, header).unwrap();
    let answer = run();
    assert_eq!(answer["status"], "unverified");
    assert!(answer["claims"].as_array().unwrap().is_empty());
}
