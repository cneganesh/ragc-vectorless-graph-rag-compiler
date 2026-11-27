"""Score exact catalog answers against a separately labeled CSV workload."""

import argparse
import csv
import hashlib
import json
import math
import sqlite3
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import median
from time import perf_counter_ns


QUERIES = {
    "owner": ("fact.value", "fact.relation = 'owner' AND fact.service = :service"),
    "dependents": ("fact.service", "fact.relation = 'depends_on' AND fact.value = :service"),
    "dependency": (
        "fact.value",
        "fact.relation = 'depends_on' AND fact.service = :service AND fact.value = :target",
    ),
}
ROUTES = {
    "verified": "answer_locally",
    "conflicting": "ask_for_clarification",
    "unverified": "needs_more_evidence",
}


def build_sqlite(root, snapshots):
    db = sqlite3.connect(":memory:")
    db.executescript("""
        CREATE TABLE snapshots (
            id INTEGER PRIMARY KEY, source TEXT, version TEXT, file TEXT,
            effective_at INTEGER, expires_at INTEGER
        );
        CREATE TABLE audience (snapshot INTEGER, caller_group TEXT);
        CREATE TABLE fact (
            snapshot INTEGER, line INTEGER, service TEXT, relation TEXT, value TEXT
        );
        CREATE INDEX snapshot_time ON snapshots(source, effective_at DESC);
        CREATE INDEX audience_lookup ON audience(snapshot, caller_group);
        CREATE INDEX fact_service ON fact(relation, service, value);
        CREATE INDEX fact_target ON fact(relation, value, service);
    """)
    with db:
        for index, snapshot in enumerate(snapshots):
            db.execute("INSERT INTO snapshots VALUES (?, ?, ?, ?, ?, ?)", (
                index, snapshot["source"], snapshot["version"], snapshot["file"],
                snapshot["effective_at"], snapshot["expires_at"],
            ))
            db.executemany("INSERT INTO audience VALUES (?, ?)",
                           [(index, group) for group in snapshot["audience"]])
            with (root / snapshot["file"]).open(encoding="utf-8", newline="") as source:
                reader = csv.reader(source)
                if next(reader) != ["service", "relation", "value"]:
                    raise ValueError("Unexpected CSV columns")
                start = reader.line_num + 1
                facts = []
                for service, relation, value in reader:
                    facts.append((index, start, service, relation, value))
                    start = reader.line_num + 1
                db.executemany("INSERT INTO fact VALUES (?, ?, ?, ?, ?)", facts)
    return db


def query_sqlite(db, case):
    operation, service, *target = case["query"]
    column, condition = QUERIES[operation]
    groups = {f"group_{i}": group for i, group in enumerate(case["groups"])}
    visible_groups = ", ".join(f":{name}" for name in groups) or "NULL"
    rows = db.execute(f"""
        SELECT {column}, snapshot.source, snapshot.version, snapshot.file,
               snapshot.effective_at, snapshot.expires_at, fact.line
        FROM fact
        JOIN snapshots snapshot ON snapshot.id = fact.snapshot
        WHERE {condition}
          AND snapshot.effective_at <= :as_of AND :as_of < snapshot.expires_at
          AND NOT EXISTS (
              SELECT 1 FROM snapshots newer
              WHERE newer.source = snapshot.source
                AND newer.effective_at > snapshot.effective_at
                AND newer.effective_at <= :as_of
          )
          AND EXISTS (
              SELECT 1 FROM audience
              WHERE audience.snapshot = snapshot.id
                AND audience.caller_group IN ({visible_groups})
          )
        ORDER BY 1, snapshot.source, fact.line
        """, {
            "service": service, "target": target[0] if target else None,
            "as_of": case["as_of"], **groups,
        })
    claims = defaultdict(list)
    for value, source, version, file, start, end, line in rows:
        claims[value].append({
            "file": file, "line": line, "snapshot": {
                "source": source, "version": version, "effective_at": start, "expires_at": end,
            },
        })
    status = ("unverified" if not claims else
              "conflicting" if operation == "owner" and len(claims) > 1 else "verified")
    return {"status": status, "claims": [
        {"value": value, "evidence": evidence} for value, evidence in claims.items()
    ]}


def query_ragc(binary, root, case):
    command = [
        str(binary), "catalog", "--manifest", str(root / "manifest.json"),
        "--as-of", str(case["as_of"]),
    ]
    for group in case["groups"]:
        command.extend(["--group", group])
    output = subprocess.check_output([*command, *case["query"]], text=True)
    return json.loads(output)


def expected_answer(case, snapshots):
    claims = []
    for value, references in case["claims"].items():
        evidence = []
        for reference in references:
            snapshot_key, line = reference.rsplit(":", 1)
            snapshot = snapshots[snapshot_key]
            evidence.append({
                "file": snapshot["file"], "line": int(line), "snapshot": {
                    key: snapshot[key] for key in ("source", "version", "effective_at", "expires_at")
                },
            })
        claims.append({"value": value, "evidence": evidence})
    return {"status": case["status"], "claims": claims}


def normalized(answer):
    claims = [
        (claim["value"], sorted(json.dumps(item, sort_keys=True) for item in claim["evidence"]))
        for claim in answer["claims"]
    ]
    return answer["status"], sorted(claims)


def score(name, query, cases, expected):
    exact = correct_citations = answered = wrong_answered = correct_abstentions = 0
    timings = []
    routes = defaultdict(int)
    for case, gold in zip(cases, expected):
        start = perf_counter_ns()
        answer = query(case)
        timings.append((perf_counter_ns() - start) / 1_000_000)
        actual_status, actual_claims = normalized(answer)
        gold_status, gold_claims = normalized(gold)
        citation_match = actual_claims == gold_claims
        values_match = [value for value, _ in actual_claims] == [value for value, _ in gold_claims]
        exact_match = actual_status == gold_status and values_match
        exact += exact_match
        correct_citations += citation_match
        if actual_status == "verified":
            answered += 1
            wrong_answered += not (exact_match and citation_match)
        correct_abstentions += actual_status == gold_status == "unverified"
        routes[ROUTES[actual_status]] += 1
        if not (exact_match and citation_match):
            print(f"{name} {case['id']}: expected {gold!r}, got {answer!r}")
    p95 = sorted(timings)[math.ceil(0.95 * len(timings)) - 1]
    total = len(cases)
    abstention_total = sum(case["status"] == "unverified" for case in cases)
    correct_cited_answers = answered - wrong_answered
    route_summary = ", ".join(f"{key}={routes[key]}" for key in ROUTES.values())
    print(f"{name}: answers {exact}/{total}, citation sets {correct_citations}/{total}, "
          f"verified coverage {answered}/{total}, wrong verified {wrong_answered}/{answered}, "
          f"correct abstentions {correct_abstentions}/{abstention_total}")
    print(f"{name}: p50 {median(timings):.3f} ms, p95 {p95:.3f} ms; {route_summary}")
    print(f"{name}: model calls 0; {correct_cited_answers} correct verified answers")
    return exact == correct_citations == total


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="Release ragc CLI. Omit for SQLite-only runs.")
    parser.add_argument("--root", type=Path, default=Path("tests/fixtures/phase3"))
    args = parser.parse_args()
    root = args.root.resolve()
    snapshots = json.loads((root / "manifest.json").read_bytes())
    cases = json.loads((root / "questions.json").read_bytes())
    snapshot_index = {f"{item['source']}/{item['version']}": item for item in snapshots}
    expected = [expected_answer(case, snapshot_index) for case in cases]
    digest = hashlib.sha256()
    for name in sorted({"manifest.json", "questions.json", *(item["file"] for item in snapshots)}):
        digest.update(name.encode() + b"\0")
        # Use the same corpus identity with Windows and Linux Git line endings.
        digest.update((root / name).read_bytes().replace(b"\r\n", b"\n"))
    print(f"Catalog corpus SHA-256 {digest.hexdigest()} | SQLite {sqlite3.sqlite_version}")
    start = perf_counter_ns()
    db = build_sqlite(root, snapshots)
    print(f"SQLite in-memory import and index build: {(perf_counter_ns() - start) / 1_000_000:.3f} ms")
    try:
        passed = score("SQLite indexed in-process", lambda case: query_sqlite(db, case), cases, expected)
    finally:
        db.close()
    if args.binary:
        binary = args.binary.resolve(strict=True)
        passed &= score("RAGC fresh CLI process", lambda case: query_ragc(binary, root, case), cases, expected)
    print("Latency boundaries differ. SQLite reuses an index. RAGC launches and rereads files per case.")
    if not passed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
