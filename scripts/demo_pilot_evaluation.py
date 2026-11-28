"""Score the expanded public pilot against independently authored labels."""

import argparse
from collections import Counter
import importlib.util
import json
from pathlib import Path

from demo_pilot import Pilot, download, location

FIXTURE = Path("tests/fixtures/public-pilot/expanded.json")
ANSWERED = {"verified", "qualified"}


def evaluate(pilot, experiment):
    totals = Counter()
    scores = Counter()
    for case in experiment["cases"]:
        actual = pilot.answer(case["question"])
        status = case["status"]
        items = actual.get("evidence", [])
        answered = actual["status"] in ANSWERED
        totals[status] += 1
        totals["answered"] += answered
        if status in ANSWERED:
            identities = [
                item["service"] if "service" in item else f"{item['from']}->{item['to']}"
                for item in items
            ]
            phrase = case.get("description_contains", "")
            correct_answer = (
                actual["status"] == status
                and actual.get("operation") == case["operation"]
                and identities == case["evidence"]
                and (not phrase or phrase.lower() in items[0].get("description", "").lower())
            )
            expected_urls = []
            for reference in case["lines"]:
                file, line = reference.split("#L")
                label = "architecture" if file == "architecture.md" else "services"
                expected_urls.append(location(label, int(line)))
            correct_citations = [item["citation"] for item in items] == expected_urls
            scores["correct_answers"] += correct_answer
            scores["correct_citations"] += correct_citations
            passed = correct_answer and correct_citations
        else:
            passed = (
                actual["status"] == status
                and actual.get("operation") == case.get("operation")
                and not items
                and bool(actual.get("message", "").strip())
            )
            metric = "correct_clarifications" if status == "clarify" else "correct_abstentions"
            scores[metric] += passed
            scores["evidence_on_nonanswers"] += bool(items)
        scores["incorrect_answered"] += answered and not passed
        if not passed:
            print(f'{case["id"]} {case["question"]} Expected {status}; got {json.dumps(actual)}')

    answerable = totals["verified"] + totals["qualified"]
    print(f'Answer accuracy: {scores["correct_answers"]}/{answerable}')
    print(f'Citation accuracy: {scores["correct_citations"]}/{answerable}')
    print(f'Clarification: {scores["correct_clarifications"]}/{totals["clarify"]}')
    print(f'Abstention: {scores["correct_abstentions"]}/{totals["unverified"]}')
    print(f'Incorrect emitted answers: {scores["incorrect_answered"]}/{totals["answered"]}')
    print(f'Expected nonanswers with evidence: {scores["evidence_on_nonanswers"]}')
    print("Model calls: 0")
    failed = []
    for rule, threshold in experiment["acceptance"].items():
        bound, metric = rule.split("_", 1)
        if (bound == "minimum" and scores[metric] < threshold
                or bound == "maximum" and scores[metric] > threshold):
            failed.append(rule)
    print("Acceptance: " + (", ".join(failed) if failed else "passed"))
    return not failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path("target/pilot"))
    parser.add_argument("--fixture", type=Path, default=FIXTURE)
    parser.add_argument("--baseline", type=Path, help="Original demo_pilot.py to compare")
    args = parser.parse_args()
    documents = [download(args.cache, label) for label in ("architecture", "services")]
    experiment = json.loads(args.fixture.read_bytes())
    if args.baseline:
        spec = importlib.util.spec_from_file_location("demo_baseline", args.baseline)
        baseline = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(baseline)
        print("Baseline")
        evaluate(baseline.Pilot(*documents), experiment)
    print("Current parser")
    if not evaluate(Pilot(*documents), experiment):
        raise SystemExit(1)


if __name__ == "__main__":
    main()