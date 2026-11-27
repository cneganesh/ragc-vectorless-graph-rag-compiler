"""Compare two local models on identical labeled evidence and unsupported controls."""

import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median

from runbook_benchmark import Index, TOP_K, alias_matcher, visible_documents
from runbook_generation import INPUT_LIMIT, OUTPUT_LIMIT, generate, score

MAX_CALLS = 31
REVIEW_CASES = {"worker-behind-eu", "fraud-hidden", "queue-policy-absent"}


def evaluate(root, generator):
    manifest = json.loads((root / "manifest.json").read_bytes())
    cases = json.loads((root / "questions.json").read_bytes())
    rubrics = json.loads((root / "answer-rubric.json").read_bytes())
    if set(rubrics) != {case["id"] for case in cases if case["evidence"]}:
        raise ValueError("Fact rubric must cover the answerable cases")
    if len(cases) + sum(not case["evidence"] for case in cases) > MAX_CALLS:
        raise ValueError("Experiment would exceed the model call budget")
    matcher = alias_matcher(manifest["aliases"])
    rows = []
    for case in cases:
        visible = visible_documents(manifest["documents"], case)
        gold = case["evidence"]
        if not set(gold).issubset(visible) or len(gold) > TOP_K:
            raise ValueError(f"Invalid oracle evidence for {case['id']}")
        passages = {
            doc_id: {**doc, "text": (root / doc["file"]).read_text(encoding="utf-8")}
            for doc_id, doc in visible.items()
        }
        conditions = [("oracle" if gold else "empty", gold)]
        if not gold:
            index = Index(passages, matcher, None)
            try:
                distractors = index.lexical(case["question"])[:TOP_K]
            finally:
                index.db.close()
            if not distractors:
                raise ValueError(f"No visible distractors found for {case['id']}")
            conditions.append(("distractors", distractors))
        for condition, picked in conditions:
            if not set(picked).issubset(visible) or len(picked) != len(set(picked)):
                raise ValueError(f"Invalid passage selection for {case['id']}")
            raw, inbound, outbound, seconds = generator(
                case["question"], [passages[key]["text"] for key in picked]
            )
            rows.append({
                "case": case["id"], "condition": condition, "picked": picked,
                "input_tokens": inbound, "output_tokens": outbound, "seconds": seconds,
                "raw": raw, **score(raw, picked, set(gold), rubrics.get(case["id"], ())),
            })
    return rows


def report(model, rows):
    total = sum(row["input_tokens"] + row["output_tokens"] for row in rows)
    print(f"{model}: {len(rows)}/{MAX_CALLS} calls, {total}/{MAX_CALLS * (INPUT_LIMIT + OUTPUT_LIMIT)} tokens")
    for condition in ("oracle", "empty", "distractors"):
        trials = [row for row in rows if row["condition"] == condition]
        counts = Counter(row["outcome"] for row in trials)
        supported = counts["supported_answer"]
        seconds = sum(row["seconds"] for row in trials)
        tokens = sum(row["input_tokens"] + row["output_tokens"] for row in trials)
        efficiency = f", {tokens / supported:.0f} tokens/supported, {seconds / supported:.2f} s/supported" if supported else ""
        print(f"{model} {condition}: supported {supported}/{len(trials)}, "
              f"correct abstentions {counts['correct_abstention']}/{len(trials)}, "
              f"unsupported answers {counts['unsupported_answer']}, "
              f"missed answers {counts['missed_answer']}, invalid {counts['invalid']}, "
              f"facts matched {sum(row['facts_match'] for row in trials)}, "
              f"citations matched {sum(row['citations_match'] for row in trials)}, "
              f"p50 {median(row['seconds'] for row in trials):.3f} s{efficiency}")
    empty = [row for row in rows if not row["picked"]]
    saved_tokens = sum(row["input_tokens"] + row["output_tokens"] for row in empty)
    print(f"{model} empty-context rule replay: abstain on {len(empty)}/{len(empty)} empty cases, "
          f"skip {len(empty)} calls and {saved_tokens} tokens; retain the raw distractor results")
    for row in rows:
        if row["case"] in REVIEW_CASES and row["condition"] != "empty":
            snippet = json.dumps(row["raw"].strip(), ensure_ascii=True)
            print(f"{model} audit {row['case']} {row['condition']} {row['outcome']} "
                  f"passages={','.join(row['picked'])} response={snippet}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True)
    parser.add_argument("--root", type=Path, default=Path("tests/fixtures/runbooks"))
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    rows = evaluate(args.root, generate)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps({"model": args.model, "trials": rows}, indent=2) + "\n", encoding="utf-8")
    report(args.model, rows)
    if all(row["outcome"] == "invalid" for row in rows):
        raise SystemExit("The model produced no valid responses")


if __name__ == "__main__":
    main()
