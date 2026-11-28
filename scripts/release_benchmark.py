"""Measure evidence coverage and release-scope errors on two public corpora."""

import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median
from time import perf_counter

from release_facts import FACTS, ReleaseFacts, parse_question
from runbook_benchmark import Index, MiniLM, alias_matcher


def run(encoder=None, probes=False):
    rows = json.loads(FACTS.read_bytes())
    fixture = "probes.json" if probes else "questions.json"
    print("Natural wording probes" if probes else "Controlled release questions")
    cases = json.loads(FACTS.with_name(fixture).read_bytes())
    by_id = {row["id"]: row for row in rows}
    start = perf_counter()
    engine = ReleaseFacts(rows)
    compile_ms = (perf_counter() - start) * 1000
    index = Index(by_id, alias_matcher({row["subject"] for row in rows}), encoder)
    methods = {"BM25": index.lexical}
    if encoder is not None:
        methods["MiniLM"] = index.semantic

    counts = Counter()
    timings = []
    retrieval = {name: Counter() for name in (*methods, "Version-filtered BM25")}
    for case in cases:
        question = case["question"]
        expected = case["status"]
        expected_id = case.get("evidence")
        start = perf_counter()
        result = engine.answer(question)
        timings.append((perf_counter() - start) * 1000)
        counts[expected] += 1
        status_matches = expected == result["status"]
        answer_matches = result.get("event") == case.get("event")
        citation_matches = result.get("citations", []) == ([case["citation"]] if expected_id else [])
        evidence_matches = result.get("evidence") == expected_id
        passed = status_matches and answer_matches and evidence_matches and citation_matches
        counts[f"correct_{expected}"] += passed
        counts["correct_citations"] += bool(expected_id and citation_matches)
        counts["incorrect_emissions"] += result["status"] == "verified" and not passed
        if not passed:
            print(f"MISS {case['id']}: {question} -> {result}")

        ranked = {name: method(question) for name, method in methods.items()}
        query = parse_question(question)
        ranked["Version-filtered BM25"] = [
            key for key in ranked["BM25"] if query and
            (by_id[key]["product"], by_id[key]["release"]) == query[:2]
        ]
        for name, ids in ranked.items():
            stats = retrieval[name]
            if expected_id:
                stats["top1"] += expected_id in ids[:1]
                stats["top3"] += expected_id in ids[:3]
                if ids:
                    first = by_id[ids[0]]
                    wanted = by_id[expected_id]
                    stats["wrong_release"] += (first["product"], first["release"]) != (
                        wanted["product"], wanted["release"]
                    )
            else:
                stats["nonanswer_candidates"] += bool(ids)
    index.db.close()

    verified = counts["verified"]
    nonanswers = counts["clarify"] + counts["unverified"]
    for name, stats in retrieval.items():
        print(f"{name}: evidence@1 {stats['top1']}/{verified}, evidence@3 {stats['top3']}/{verified}, "
              f"wrong release at rank 1 {stats['wrong_release']}/{verified}, "
              f"candidates on nonanswers {stats['nonanswer_candidates']}/{nonanswers}")
    for status in ("verified", "clarify", "unverified"):
        print(f"Exact {status}: {counts[f'correct_{status}']}/{counts[status]}")
    print(f"Exact citations: {counts['correct_citations']}/{verified}")
    print(f"Incorrect emitted answers: {counts['incorrect_emissions']}")
    print(f"Lookup index build {compile_ms:.3f} ms, warm median {median(timings):.3f} ms, model calls 0")
    if probes:
        return counts["incorrect_emissions"] == 0
    return sum(counts[f"correct_{status}"] for status in ("verified", "clarify", "unverified")) == len(cases)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--embeddings", action="store_true")
    args = parser.parse_args()
    encoder = MiniLM(Path("target/research-models/minilm")) if args.embeddings else None
    controlled_passed = run(encoder)
    probes_passed = run(encoder, probes=True)
    if not (controlled_passed and probes_passed):
        raise SystemExit(1)