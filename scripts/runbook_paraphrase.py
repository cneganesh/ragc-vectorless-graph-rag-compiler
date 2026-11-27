"""Evaluate a typed, zero-model paraphrase route on scoped runbook text."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
from time import perf_counter

from runbook_benchmark import visible_documents
from runbook_gate import DESTINATION, OWNER, evidence_proof

# Whole-line affirmative declarations with names verified against the catalog.
OWNER_FORMS = (
    OWNER,
    re.compile(r"(?P<value>[^.]+?) is the on-call team for (?P<entity>[^.]+)\.", re.I),
    re.compile(r"For (?P<entity>[^.]+?) incidents, page the (?P<value>[^.]+?) on-call rotation\.", re.I),
)
ROUTE_FORMS = (
    DESTINATION,
    re.compile(r"Events from (?P<entity>[^.]+?) are sent to (?P<value>[^.]+)\.", re.I),
    re.compile(r"(?P<entity>[^.]+?) publishes its events to (?P<value>[^.]+)\.", re.I),
)


def name_key(value):
    return " ".join(value.casefold().split())


def resolve(propositions, entity):
    candidates = propositions.get(name_key(entity), {})
    return next(iter(candidates.items())) if len(candidates) == 1 else None


class EvidenceIndex:
    def __init__(self, documents, entities, teams):
        self.owners = defaultdict(lambda: defaultdict(set))
        self.routes = defaultdict(lambda: defaultdict(set))
        for doc_id, document in sorted(documents.items()):
            for line in document["text"].splitlines():
                self.add_declaration(line.strip(), doc_id, OWNER_FORMS, entities, teams, self.owners)
                self.add_declaration(line.strip(), doc_id, ROUTE_FORMS, entities, entities, self.routes)

    @staticmethod
    def add_declaration(line, doc_id, patterns, entities, allowed_values, propositions):
        for pattern in patterns:
            match = pattern.fullmatch(line)
            if match is None:
                continue
            entity, value = name_key(match["entity"]), name_key(match["value"])
            if entity in entities and value in allowed_values:
                propositions[entity][allowed_values[value]].add(doc_id)
            break

    def answer(self, operation, entity):
        if operation == "owner":
            owner = resolve(self.owners, entity)
            return (owner[0], {min(owner[1])}) if owner else None
        if operation not in {"destination", "downstream_owner"}:
            raise ValueError(f"Unknown operation: {operation}")
        route = resolve(self.routes, entity)
        if route is None:
            return None
        destination, evidence = route
        if operation == "destination":
            return destination, {min(evidence)}
        owner = resolve(self.owners, destination)
        return (owner[0], {min(evidence), min(owner[1])}) if owner else None


def strict_answer(documents, case):
    ids = sorted(documents)
    proof = evidence_proof(case["operation"], case["entity"], [documents[key]["text"] for key in ids])
    return (proof[0], {ids[group[0] - 1] for group in proof[1]}) if proof else None


def grade(answer, case, visible):
    if answer is None:
        return "missed" if case["answer"] else "abstained"
    value, citations = answer
    if not citations or not citations.issubset(visible):
        raise ValueError(f"Invalid citation scope for {case['id']}")
    if (case["answer"] and name_key(value) == name_key(case["answer"])
            and citations == set(case["evidence"])):
        return "supported"
    return "unsupported"


def evaluate(dataset):
    entities = {name_key(value): value for value in dataset["entities"]}
    teams = {name_key(value): value for value in dataset["teams"]}
    cases = dataset["questions"]
    if len({case["id"] for case in cases}) != len(cases):
        raise ValueError("Question IDs must be unique")
    indexes = {}
    rows = []
    for case in cases:
        scope = visible_documents(dataset["documents"], case)
        if not set(case["evidence"]).issubset(scope) or bool(case["answer"]) != bool(case["evidence"]):
            raise ValueError(f"Invalid gold evidence for {case['id']}")
        key = tuple(sorted(scope))
        if key not in indexes:
            indexes[key] = EvidenceIndex(scope, entities, teams)
        for arm, answer in [
            ("strict", strict_answer(scope, case)),
            ("expanded", indexes[key].answer(case["operation"], case["entity"])),
        ]:
            rows.append({
                "case": case["id"], "kind": case["kind"], "arm": arm,
                "outcome": grade(answer, case, scope),
                "answer": answer[0] if answer else None,
                "evidence": sorted(answer[1]) if answer else [],
            })
    return rows


def report(rows, criteria):
    for arm in ("strict", "expanded"):
        samples = [row for row in rows if row["arm"] == arm]
        counts = Counter((row["kind"], row["outcome"]) for row in samples)
        explicit = sum(row["kind"] == "explicit" for row in samples)
        paraphrase = sum(row["kind"] == "paraphrase" for row in samples)
        negative = sum(row["kind"] == "unsupported" for row in samples)
        incorrect = sum(row["outcome"] == "unsupported" for row in samples)
        print(f"{arm}: explicit {counts['explicit', 'supported']}/{explicit}, "
              f"paraphrases {counts['paraphrase', 'supported']}/{paraphrase}, "
              f"correct abstentions {counts['unsupported', 'abstained']}/{negative}, "
              f"unsupported answers {incorrect}, model calls 0")
        misses = [row["case"] for row in samples if row["outcome"] in {"missed", "unsupported"}]
        print(f"{arm} misses or errors: {', '.join(misses) or 'none'}")
    accepted = (
        counts["explicit", "supported"] / explicit >= criteria["min_explicit_fraction"]
        and counts["paraphrase", "supported"] >= criteria["min_paraphrase_supported"]
        and incorrect <= criteria["max_unsupported_answers"]
    )
    print("Acceptance criteria: " + json.dumps(criteria, sort_keys=True))
    print(f"Result: {'met' if accepted else 'missed'} the acceptance criteria")
    return accepted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("tests/fixtures/paraphrase"))
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    dataset = (args.root / "holdout.json").read_bytes()
    criteria = json.loads((args.root / "acceptance.json").read_bytes())
    print("Holdout SHA-256: " + hashlib.sha256(dataset.replace(b"\r\n", b"\n")).hexdigest())
    start = perf_counter()
    rows = evaluate(json.loads(dataset))
    print(f"Both arms and scoped index construction: {(perf_counter() - start) * 1000:.2f} ms")
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    if not report(rows, criteria):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
