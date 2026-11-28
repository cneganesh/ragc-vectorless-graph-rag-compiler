"""Run the pinned shared generator on release probes with BM25 and oracle evidence."""

import argparse
from collections import Counter
import json
from pathlib import Path

from release_facts import FACTS
from runbook_benchmark import Index, TOP_K, alias_matcher
from runbook_generation import MAX_CALLS, MAX_TOTAL_TOKENS, generate, score

RUBRIC = {
    "deprecated": ["deprecated", "deprecation", "warning"],
    "removed": ["removed", "no longer served", "stopped serving", "no longer supports"],
    "introduced": ["introduced", "available", "made available"],
}


def run():
    rows = json.loads(FACTS.read_bytes())
    cases = json.loads(FACTS.with_name("probes.json").read_bytes())
    by_id = {row["id"]: row for row in rows}
    if len(cases) * 2 > MAX_CALLS:
        raise ValueError("Experiment exceeds generation call budget")
    index = Index(by_id, alias_matcher({row["subject"] for row in rows}), None)
    results = []
    try:
        for case in cases:
            expected = [case["evidence"]] if case["status"] == "verified" else []
            rubric = [RUBRIC[case["event"]]] if expected else []
            arms = {
                "BM25 + Qwen": index.lexical(case["question"])[:TOP_K],
                "Oracle + Qwen": expected,
            }
            for arm, picked in arms.items():
                raw, input_count, output_count, elapsed = generate(
                    case["question"], [by_id[key]["text"] for key in picked]
                )
                results.append({
                    "case": case["id"], "question": case["question"], "arm": arm,
                    "expected": expected, "retrieved": picked, "raw": raw,
                    "tokens": input_count + output_count, "seconds": elapsed,
                    **score(raw, picked, set(expected), rubric),
                })
    finally:
        index.db.close()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    results = run()
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    for arm in sorted({row["arm"] for row in results}):
        subset = [row for row in results if row["arm"] == arm]
        outcome = Counter(row["outcome"] for row in subset)
        positive = sum(bool(row["expected"]) for row in subset)
        print(f"{arm}: supported {outcome['supported_answer']}/{positive}; "
              f"withheld on nonanswers {outcome['correct_abstention']}/{len(subset) - positive}; "
              f"unsupported {outcome['unsupported_answer']}; invalid {outcome['invalid']}")
    print(f"{len(results)} model calls, {sum(row['tokens'] for row in results)}/{MAX_TOTAL_TOKENS} tokens")


if __name__ == "__main__":
    main()
