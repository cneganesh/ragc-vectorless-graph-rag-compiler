"""Compare scoped exact release facts with a retrieve-and-select model."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re
from time import perf_counter

from runbook_benchmark import Index, MiniLM, alias_matcher
from runbook_generation import MAX_CALLS, generate

ROOT = Path(__file__).resolve().parents[1] / "tests/fixtures/go-release"
GO_RELEASE = re.compile(r"\bgo\s+v?(\d+\.\d+)(?!\w|\.\d)")
VERSION = re.compile(r"(?<![\w.])v?\d+\.\d+(?!\w|\.\d)")
STRUCTURED = re.compile(r"@release: ([a-z][a-z0-9./_-]*(?: [a-z][a-z0-9./_-]*)*)")
INTENTS = re.compile(
    r"(?:(?:in|on|for) @release,? )?(?:"
    r"what (?:changed for|does the) @item(?: do| offer)?|"
    r"what is the @item used for|"
    r"what did @release add in @item|"
    r"(?:can i use|do i need a flag for|does @release document|did) @item(?: change)?|"
    r"is @item (?:still a preview|experimental)"
    r")(?: in @release)?"
)
SYSTEM = (
    "Select the single numbered passage that directly answers the user's Go release-note "
    "question. The user must name exactly one Go release and one item. Use that release "
    "only. Withhold on comparisons, requests to write code, application-specific predictions, "
    "or questions with no direct support. Return JSON with citation set to the passage number, "
    "or 0 to withhold. Do not answer from memory."
)
SCHEMA = {
    "type": "object", "properties": {"citation": {"type": "integer"}},
    "required": ["citation"], "additionalProperties": False,
}


def release_scope(text):
    declared = GO_RELEASE.findall(text)
    return declared[0] if len(declared) == len(VERSION.findall(text)) == 1 else None


class ExactRelease:
    def __init__(self, rows):
        self.facts = {(row["release"], row["subject"]): row["id"] for row in rows}
        if len(self.facts) != len(rows):
            raise ValueError("Duplicate release and subject")
        self.matcher = alias_matcher({row["subject"] for row in rows})

    def choose(self, question):
        text = " ".join(question.lower().replace("`", "").split()).rstrip(".?!")
        release = release_scope(text)
        if release is None:
            return "clarify", None
        scoped = GO_RELEASE.sub("@release", text)
        subjects = list(self.matcher.finditer(scoped))
        if len(subjects) > 1:
            return "clarify", None
        if structured := STRUCTURED.fullmatch(scoped):
            subject = structured[1]
            if subjects and subject != subjects[0][0]:
                return "clarify", None
        elif len(subjects) == 1 and INTENTS.fullmatch(self.matcher.sub("@item", scoped)):
            subject = subjects[0][0]
        else:
            return "clarify", None
        selected = self.facts.get((release, subject))
        return ("verified", selected) if selected else ("unverified", None)


def rank(index, rows, question):
    release = release_scope(question.lower())
    eligible = {key for key, row in rows.items() if release is None or row["release"] == release}
    scores = Counter()
    for ranking in (index.lexical(question), index.semantic(question)):
        for position, key in enumerate((key for key in ranking if key in eligible), 1):
            scores[key] += 1 / (60 + position)
    return sorted(eligible, key=lambda key: (-scores[key], key))[:3]


def decode_selection(raw, passages):
    try:
        result = json.loads(raw)
    except json.JSONDecodeError:
        return "invalid", None
    if not isinstance(result, dict) or set(result) != {"citation"}:
        return "invalid", None
    number = result["citation"]
    if type(number) is not int or not 0 <= number <= len(passages):
        return "invalid", None
    return ("verified", passages[number - 1]) if number else ("withheld", None)


def grade(case, status, selected):
    expected = case.get("evidence")
    if status == "invalid":
        return "invalid"
    if status == "verified":
        return "correct" if selected == expected and expected else "incorrect"
    return "miss" if expected else "withheld"


def entry(case, arm, status, selected, elapsed, **extra):
    return {
        "id": case["id"], "question": case["question"], "arm": arm, "status": status,
        "expected_status": case["status"], "expected_evidence": case.get("evidence"),
        "selected": selected, "seconds": elapsed, "outcome": grade(case, status, selected), **extra,
    }


def run(rows, cases, encoder=None):
    exact = ExactRelease(rows)
    by_id = {row["id"]: row for row in rows}
    if len(by_id) != len(rows) or any(case.get("evidence") not in by_id for case in cases
                                      if case["status"] == "verified"):
        raise ValueError("Invalid passage IDs")
    index = Index(by_id, exact.matcher, encoder) if encoder else None
    results = []
    try:
        for case in cases:
            started = perf_counter()
            status, selected = exact.choose(case["question"])
            results.append(entry(case, "Exact", status, selected, perf_counter() - started))
            if index is None:
                continue
            started = perf_counter()
            picked = rank(index, by_id, case["question"])
            if picked:
                passages = [f"Go {by_id[key]['release']}. {by_id[key]['text']}" for key in picked]
                raw, used_input, used_output, _ = generate(
                    case["question"], passages, system=SYSTEM, schema=SCHEMA,
                )
                status, selected = decode_selection(raw, picked)
            else:
                raw, used_input, used_output = None, 0, 0
                status, selected = "withheld", None
            results.append(entry(case, "Scoped RAG", status, selected, perf_counter() - started,
                                 retrieved=picked, raw=raw, tokens=used_input + used_output))
    finally:
        if index is not None:
            index.db.close()

    for result in results:
        if result["selected"]:
            selected_row = by_id[result["selected"]]
            result.update(answer=selected_row["text"], citation=selected_row["citation"])
    return results


def summarize(results, primary):
    for name in dict.fromkeys(item["arm"] for item in results):
        subset = [item for item in results if item["arm"] == name]
        counts = Counter(item["outcome"] for item in subset)
        positives = sum(item["expected_status"] == "verified" for item in subset)
        times = sorted(item["seconds"] * 1000 for item in subset)
        calls = sum(item.get("raw") is not None for item in subset)
        print(
            f"{name}: correct {counts['correct']}/{positives}, "
            f"withheld {counts['withheld']}/{len(subset) - positives}, "
            f"incorrect {counts['incorrect']}, invalid {counts['invalid']}, "
            f"p95 {times[math.ceil(.95 * len(times)) - 1]:.3f} ms, "
            f"{calls} model calls, {sum(item.get('tokens', 0) for item in subset)} tokens"
        )
        if name == "Scoped RAG":
            in_context = sum(item["expected_evidence"] in item["retrieved"] for item in subset)
            print(f"Scoped RAG evidence@3: {in_context}/{positives}")
        if name == "Exact" and primary:
            for status in ("clarify", "unverified"):
                cases = [item for item in subset if item["expected_status"] == status]
                correct = sum(item["status"] == status for item in cases)
                print(f"Exact {status}: {correct}/{len(cases)}")
            eligible = counts["correct"] >= 9 and counts["incorrect"] == 0 and counts["withheld"] >= 9
            print(f"Deterministic acceptance: {'met' if eligible else 'missed'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", action="store_true", help="Score model selection via localhost")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    rows = json.loads((ROOT / "passages.json").read_bytes())
    suites = {
        "Prelabeled Go comparison": json.loads((ROOT / "questions.json").read_bytes()),
        "Post-freeze natural wording": json.loads((ROOT / "wording.json").read_bytes()),
    }
    if sum(map(len, suites.values())) > MAX_CALLS:
        raise ValueError("Comparison exceeds model call budget")
    encoder = MiniLM(Path("target/research-models/minilm")) if args.model else None
    results = []
    for suite, cases in suites.items():
        print(suite)
        scored = run(rows, cases, encoder)
        summarize(scored, primary=suite == "Prelabeled Go comparison")
        results.extend({"suite": suite, **item} for item in scored)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
