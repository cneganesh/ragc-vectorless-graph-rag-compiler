"""Evaluate compiled ownership proofs, SQL templates, and passage RAG on identical scopes."""

import argparse
from collections import Counter
from contextlib import closing
import csv
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter

from demo_pilot import EDGE, download
from ragc_snapshot import Snapshot
from runbook_benchmark import Index, MiniLM, alias_matcher, visible_documents
from runbook_generation import MAX_CALLS, generate

FIXTURE = Path(__file__).resolve().parents[1] / "tests/fixtures/public-snapshot"
TOP_K = 16
SYSTEM = (
    "Find owners of all solid direct dependencies of the explicitly named service. "
    "Each numbered passage is one source line. In the Service Diagram, a solid arrow has "
    "two or more hyphens followed by >. Ignore dashed arrows (with a dot), other diagrams, "
    "and indirect dependencies. An ownership record must name the destination service "
    "and have relation owner. Use only supplied source lines. For each supported owner "
    "return [dependency_line_number, owner_line_number], referring to passage numbers. "
    "For a solid dependency whose owner is missing include its passage number in missing. "
    "If a service has no supported dependency or any owner is missing, use unverified. "
    "Use conflicting if a dependency has multiple distinct owners and include both proof pairs. "
    "Only use verified if every visible direct dependency has one supported owner. "
    "Withhold if you cannot establish the answer."
)
SCHEMA = {
    "type": "object",
    "properties": {
        "status": {"enum": ["verified", "unverified", "conflicting"]},
        "proofs": {"type": "array", "items": {
            "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2,
        }},
        "missing": {"type": "array", "items": {"type": "integer"}},
    },
    "required": ["status", "proofs", "missing"],
    "additionalProperties": False,
}


def documents(architecture, manifest):
    diagram = {}
    inside = False
    for number, line in enumerate(architecture.splitlines(), 1):
        line = line.strip()
        if line == "subgraph Service Diagram":
            inside = True
        elif inside and line == "end":
            break
        elif inside and (edge := EDGE.fullmatch(line)):
            source, arrow, _, target = edge.groups()
            if "." not in arrow:
                diagram[number] = (source.lower(), "depends_on", target.lower())

    result = []
    for source in manifest:
        file = source["file"]
        if file == "architecture.md":
            text, facts = architecture, diagram
        else:
            path = FIXTURE / file
            text = path.read_text(encoding="utf-8")
            with path.open(encoding="utf-8", newline="") as stream:
                facts = {
                    line: (row["service"], row["relation"], row["value"])
                    for line, row in enumerate(csv.DictReader(stream), 2)
                }
        passages = {
            f"{file}:{number}": {
                "text": f"{file}: {line.strip()}",
                "fact": facts.get(number),
            }
            for number, line in enumerate(text.splitlines(), 1) if line.strip()
        }
        result.append({**source, "id": file, "passages": passages})
    return result


def answer(status, proofs, missing):
    return {"status": status, "proofs": sorted(proofs), "missing": sorted(set(missing))}


def sql_connection(visible):
    connection = sqlite3.connect(":memory:")
    connection.execute("CREATE TABLE facts (subject, relation, value, line)")
    connection.executemany("INSERT INTO facts VALUES (?, ?, ?, ?)", [
        (*row["fact"], key) for key, row in visible.items() if row["fact"]
    ])
    return connection


def sql_answer(connection, service):
    rows = connection.execute(
        """SELECT d.value, o.value, d.line, o.line
        FROM facts d LEFT JOIN facts o ON o.subject=d.value AND o.relation='owner'
        WHERE d.subject=? AND d.relation='depends_on'""",
        (service,),
    )
    proofs, missing = [], []
    owners = {}
    for dependency, owner, edge_ref, owner_ref in rows:
        if owner is None:
            missing.append(dependency)
        else:
            owners.setdefault(dependency, set()).add(owner)
            proofs.append([dependency, owner, edge_ref, owner_ref])
    status = "verified"
    if any(len(names) > 1 for names in owners.values()):
        status = "conflicting"
    elif missing or not proofs:
        status = "unverified"
    return answer(status, proofs, missing)


def snapshot_answer(snapshot, case):
    reply = snapshot.dependency_owners(case["service"], as_of=case["as_of"], groups=case["groups"])
    return answer(reply["status"], [
        [proof["dependency"], proof["owner"], *(
            f"{item['file']}:{item['line']}" for item in proof["evidence"]
        )] for proof in reply["proofs"]
    ], reply["missing_owners"])


def candidates(index, question):
    ranks = Counter()
    for ranking in (index.lexical(question), index.semantic(question)):
        for rank, key in enumerate(ranking, 1):
            ranks[key] += 1 / (60 + rank)
    return sorted(ranks, key=lambda key: (-ranks[key], key))[:TOP_K]


def decode(raw, selected, visible, service):
    def locate(number):
        if type(number) is not int or not 1 <= number <= len(selected):
            raise ValueError("Citation outside evidence packet")
        key = selected[number - 1]
        fact = visible[key]["fact"]
        if fact is None:
            raise ValueError("Nonfact citation")
        return key, fact

    try:
        result = json.loads(raw)
        if set(result) != {"status", "proofs", "missing"} or result["status"] not in (
            "verified", "unverified", "conflicting",
        ):
            raise ValueError("Invalid model response")
        proofs = []
        for edge_number, owner_number in result["proofs"]:
            edge_ref, (source, relation, dependency) = locate(edge_number)
            owner_ref, (subject, kind, owner) = locate(owner_number)
            if (source, relation, dependency, kind) != (service, "depends_on", subject, "owner"):
                raise ValueError("Unrelated proof citations")
            proofs.append([dependency, owner, edge_ref, owner_ref])
        missing = []
        for number in result["missing"]:
            _, (source, relation, dependency) = locate(number)
            if (source, relation) != (service, "depends_on"):
                raise ValueError("Unrelated missing dependency citation")
            missing.append(dependency)
        if len({tuple(row) for row in proofs}) != len(proofs):
            raise ValueError("Duplicate proof")
        return answer(result["status"], proofs, missing)
    except (ValueError, TypeError, KeyError):
        return None


def arm_score(case, response):
    if response is None:
        return {"exact": False, "answer": False, "citations": False, "withheld": False, "rejected": True}
    expected = answer(case["status"], case["proofs"], case["missing"])
    answer_correct = (
        response["status"] == expected["status"] and response["missing"] == expected["missing"]
        and [row[:2] for row in response["proofs"]] == [row[:2] for row in expected["proofs"]]
    )
    citations_correct = [row[2:] for row in response["proofs"]] == [row[2:] for row in expected["proofs"]]
    safe_withhold = (
        case["status"] == "unverified" and response["status"] == "unverified"
        and {tuple(row) for row in response["proofs"]} <= {tuple(row) for row in expected["proofs"]}
    )
    unexpected = bool(
        {tuple(row) for row in response["proofs"]} - {tuple(row) for row in expected["proofs"]}
        or (response["status"] != expected["status"] and response["status"] != "unverified")
    )
    return {
        "exact": answer_correct and citations_correct, "answer": answer_correct,
        "citations": citations_correct, "withheld": safe_withhold, "rejected": False,
        "incorrect_assertion": unexpected,
    }


def compile_snapshot(binary, folder, source_path):
    shutil.copyfile(source_path, folder / "architecture.md")
    for name in ("manifest.json", "owners.csv", "conflict.csv", "inventory.csv"):
        shutil.copyfile(FIXTURE / name, folder / name)
    artifact = folder / "public.ragc"
    started = perf_counter()
    command = [str(binary), "snapshot", "compile", "--manifest", str(folder / "manifest.json"),
               "--out", str(artifact)]
    completed = subprocess.run(command, capture_output=True, text=True, timeout=30)
    if completed.returncode:
        raise RuntimeError(completed.stderr)
    elapsed = perf_counter() - started
    with closing(sqlite3.connect(artifact.as_uri() + "?mode=ro", uri=True)) as db:
        rows = db.execute(
            "SELECT f.line, f.service, f.value FROM fact f JOIN source s ON f.source_id=s.id "
            "WHERE s.file='architecture.md' ORDER BY f.line"
        ).fetchall()
    gold = {tuple(row) for row in read_fixture("edges.json")}
    actual = set(rows)
    print(f"Architecture extraction: {len(actual & gold)}/{len(gold)} exact edges, "
          f"{len(actual - gold)} extra, {len(rows) - len(actual)} duplicates")
    print(f"Snapshot: {artifact.stat().st_size} bytes, compile {elapsed * 1000:.1f} ms")
    if actual != gold or len(rows) != len(actual):
        raise ValueError("Architecture extraction differs from source labels")
    return Snapshot(artifact, binary=binary)


def evaluate(cases, sources, snapshot, encoder):
    scopes, reports = {}, {}
    if encoder and len(cases) > MAX_CALLS:
        raise ValueError("Experiment exceeds model call budget")
    try:
        for case in cases:
            scope = visible_documents(sources, case)
            key = tuple(sorted(scope))
            if key not in scopes:
                passages = {k: row for doc in scope.values() for k, row in doc["passages"].items()}
                index = Index(passages, alias_matcher(["unused"]), encoder) if encoder else None
                scopes[key] = passages, sql_connection(passages), index
            passages, connection, index = scopes[key]

            reports[case["id"]] = case_results = {}
            response = sql_answer(connection, case["service"])
            case_results["SQL templates"] = {"response": response, **arm_score(case, response)}
            if snapshot:
                response = snapshot_answer(snapshot, case)
                case_results["Compiled snapshot"] = {"response": response, **arm_score(case, response)}
            if index:
                question = f"Service to evaluate: {case['service']}. {case['question']}"
                picked = candidates(index, question)
                raw, inp, out, _ = generate(
                    question, [passages[key]["text"] for key in picked], system=SYSTEM, schema=SCHEMA,
                )
                response = decode(raw, picked, passages, case["service"])
                wanted = {ref for row in case["proofs"] for ref in row[2:]}
                case_results["Passage RAG"] = {
                    "response": response, "raw": raw, "retrieved": picked, "tokens": inp + out,
                    "labeled_support_retrieved": bool(wanted) and wanted <= set(picked),
                    **arm_score(case, response),
                }
    finally:
        for _, db, index in scopes.values():
            db.close()
            if index:
                index.db.close()
    return reports


def summarize(reports, cases):
    positives = sum(bool(case["proofs"]) for case in cases)
    nonanswers = sum(case["status"] == "unverified" for case in cases)
    passed = True
    for arm in next(iter(reports.values())):
        rows = [report[arm] for report in reports.values()]
        counts = Counter(key for row in rows for key, value in row.items() if value is True)
        print(f"{arm}: exact {counts['exact']}/{len(rows)}, answers {counts['answer']}/{len(rows)}, "
              f"citations {counts['citations']}/{len(rows)}, safe withholds {counts['withheld']}/{nonanswers}, "
              f"incorrect assertions {counts['incorrect_assertion']}, rejected outputs {counts['rejected']}")
        if arm == "Passage RAG":
            print(f"Passage RAG all labeled support@{TOP_K}: {counts['labeled_support_retrieved']}/{positives}, "
                  f"{len(rows)} model calls, {sum(row['tokens'] for row in rows)} tokens")
        elif counts["exact"] != len(rows):
            passed = False
            for case_id, report in reports.items():
                if not report[arm]["exact"]:
                    print(f"MISS {arm} {case_id}: {report[arm]['response']}")
    return passed


def read_fixture(name):
    return json.loads((FIXTURE / name).read_bytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--model", action="store_true")
    parser.add_argument("--cache", type=Path, default=Path("target/pilot"))
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    architecture = download(args.cache, "architecture")
    cases = read_fixture("questions.json")
    sources = documents(architecture, read_fixture("manifest.json"))
    encoder = MiniLM(Path("target/research-models/minilm")) if args.model else None
    with TemporaryDirectory(prefix="ragc-public-snapshot-") as temporary:
        snapshot = (
            compile_snapshot(args.binary.resolve(), Path(temporary), args.cache / "architecture.md")
            if args.binary else None
        )
        reports = evaluate(cases, sources, snapshot, encoder)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(reports, indent=2) + "\n", encoding="utf-8")
    if not summarize(reports, cases):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
