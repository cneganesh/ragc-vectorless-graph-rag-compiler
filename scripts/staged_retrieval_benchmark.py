"""Compare flat and dependency-first retrieval against complete labeled evidence."""

import argparse
import ast
from collections import Counter
from contextlib import closing
import hashlib
import json
from pathlib import Path

from catalog_corpus import BACKSTAGE, EXAMPLES, download_source
from demo_pilot import download
from public_snapshot_benchmark import (
    SCHEMA, TOP_K, arm_score, candidates, decode, documents, read_fixture, sql_answer, sql_connection,
)
from runbook_benchmark import Index, MiniLM, alias_matcher, visible_documents
from runbook_generation import MAX_CALLS, generate

FIXTURE = Path(__file__).resolve().parents[1] / "tests/fixtures/staged-retrieval/questions.json"
DESCRIPTORS = (
    ("components/artist-lookup-component.yaml",
     "a51acbb7137455759d32a2e2af158ec90ff6aa049b3c94a7dee184dc2d243c00", ["staff", "public"]),
    ("resources/artists-db-resource.yaml",
     "3d8b6d7acc73dc57ecdbd7946dd51eb52651a4ee76f7bbf365bafe965c77845f", ["staff"]),
)
ARMS = ("Flat RAG", "Dependency-first", "Oracle")
SYSTEM = (
    "Answer the named service's direct dependency ownership question. A DEPENDENCY line "
    "declares service -> dependency. An OWNER line declares dependency -> owner. Use only "
    "numbered passage IDs in square brackets. For each matching dependency and owner, "
    "give their two passage IDs in order in proofs, for example [[2,4]]. "
    "For a direct dependency without a visible owner give its dependency passage ID in missing. "
    "Use conflicting when multiple owners disagree, and cite each pair. Use unverified "
    "if there are no declared dependencies or if any owner is missing. Otherwise use verified. "
    "Return only JSON with status, proofs and missing."
)


def backstage_document(root, path, checksum, audience):
    local = download_source(root, ("backstage/backstage", BACKSTAGE, EXAMPLES + path))
    data = local.read_bytes()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"Unexpected descriptor bytes: {path}")
    lines = data.decode().splitlines()
    spec = lines.index("spec:")
    # This benchmark adapter only recognizes the relevant fields in the two pinned examples.
    subject = next(line.removeprefix("  name: ").strip() for line in lines[:spec]
                   if line.startswith("  name: "))
    facts = {}
    for idx, line in enumerate(lines[spec + 1:], spec + 2):
        if line.startswith("  owner: "):
            facts[idx] = (subject, "owner", line.removeprefix("  owner: ").strip())
        elif line.startswith("  dependsOn: "):
            references = ast.literal_eval(line.removeprefix("  dependsOn: "))
            if len(references) != 1 or not references[0].startswith("resource:"):
                raise ValueError("Unsupported dependency format in pinned descriptor")
            facts[idx] = (subject, "depends_on", references[0].split(":", 1)[1])
    file = local.name
    return {
        "id": file, "source": file, "effective_at": 0, "expires_at": 100, "audience": audience,
        "passages": {
            f"{file}:{idx}": {"text": f"{file}: {line.strip()}", "fact": facts.get(idx)}
            for idx, line in enumerate(lines, 1) if line.strip()
        },
    }


def evidence_text(row):
    if row["fact"] is None:
        return row["text"]
    source, relation, target = row["fact"]
    label = "DEPENDENCY" if relation == "depends_on" else "OWNER"
    return f"{label} {source} -> {target}. Source: {row['text']}"


def dependency_first(visible, service):
    edges = [
        (key, fact[2]) for key, row in visible.items()
        if (fact := row["fact"]) and fact[:2] == (service, "depends_on")
    ]
    # Retain every declared dependency first, then fetch owners by destination.
    picked = [key for key, _ in edges]
    targets = {target for _, target in edges}
    picked.extend(
        key for key, row in visible.items()
        if (fact := row["fact"]) and fact[1] == "owner" and fact[0] in targets
    )
    return picked[:TOP_K]


def oracle(case):
    return list(dict.fromkeys([*case["edges"], *(proof[3] for proof in case["proofs"])]))


def run(cases, sources, encoder):
    if len(cases) * len(ARMS) > MAX_CALLS:
        raise ValueError("Experiment exceeds model call budget")
    scopes, reports = {}, []
    try:
        for case in cases:
            eligible = visible_documents(sources, case)
            scope = tuple(sorted(eligible))
            if scope not in scopes:
                rows = {key: row for doc in eligible.values() for key, row in doc["passages"].items()}
                visible = {key: {**row, "text": evidence_text(row)} for key, row in rows.items()}
                index = Index(visible, alias_matcher(["unused"]), encoder)
                scopes[scope] = visible, index
            visible, index = scopes[scope]
            with closing(sql_connection(visible)) as db:
                control = sql_answer(db, case["service"])
            if not arm_score(case, control)["exact"]:
                raise ValueError(f"SQL control failed {case['id']}: {control}")

            question = f"Service to evaluate: {case['service']}. {case['question']}"
            complete = oracle(case)
            packets = {
                "Flat RAG": candidates(index, question),
                "Dependency-first": dependency_first(visible, case["service"]),
                "Oracle": complete,
            }
            for arm, picked in packets.items():
                if len(picked) > TOP_K or not set(picked) <= visible.keys():
                    raise ValueError(f"Invalid scoped packet for {case['id']}: {arm}")
                has_support = set(complete) <= set(picked)
                if arm == "Dependency-first" and not has_support:
                    raise ValueError(f"Incomplete dependency-first packet for {case['id']}")
                result = {
                    "id": case["id"], "arm": arm, "status": case["status"],
                    "expected_packet": complete, "retrieved": picked,
                    "complete": bool(complete) and has_support,
                }
                if encoder is not None:
                    raw, inp, out, seconds = generate(
                        question, [visible[key]["text"] for key in picked], system=SYSTEM, schema=SCHEMA,
                    )
                    response = decode(raw, picked, visible, case["service"])
                    result.update(response=response, raw=raw, tokens=inp + out, seconds=seconds)
                    result.update(arm_score(case, response))
                reports.append(result)
    finally:
        for _, index in scopes.values():
            index.db.close()
    return reports


def summarize(results, cases, model):
    evidence_cases = sum(bool(oracle(case)) for case in cases)
    nonanswers = sum(case["status"] == "unverified" for case in cases)
    print(f"SQL control: {len(cases)}/{len(cases)} exact")
    for arm in ARMS:
        rows = [row for row in results if row["arm"] == arm]
        counts = Counter(key for row in rows for key, value in row.items() if value is True)
        message = f"{arm}: complete evidence {counts['complete']}/{evidence_cases}"
        if model:
            message += (f", exact {counts['exact']}/{len(rows)}, citations {counts['citations']}/{len(rows)}, "
                        f"safe withholds {counts['withheld']}/{nonanswers}, incorrect {counts['incorrect_assertion']}, "
                        f"rejected {counts['rejected']}, {sum(row['tokens'] for row in rows)} tokens")
        print(message)
    if not model:
        print("Flat retrieval uses BM25 only in this offline check.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    cases = json.loads(FIXTURE.read_bytes())
    sources = documents(download(Path("target/pilot"), "architecture"), read_fixture("manifest.json"))
    sources += [backstage_document(Path("target/research-corpora"), *row) for row in DESCRIPTORS]
    encoder = MiniLM(Path("target/research-models/minilm")) if args.model else None
    reports = run(cases, sources, encoder)
    summarize(reports, cases, args.model)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(reports, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
