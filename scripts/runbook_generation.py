"""Evaluate a shared local generator on three retrieval methods and oracle evidence."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re
from statistics import median
from time import perf_counter
from urllib.request import Request, urlopen

from runbook_benchmark import Index, MiniLM, TOP_K, alias_matcher, visible_documents

ENDPOINT = "http://127.0.0.1:8080"
INPUT_LIMIT = 768
OUTPUT_LIMIT = 96
MAX_CALLS = 100
MAX_TOTAL_TOKENS = MAX_CALLS * (INPUT_LIMIT + OUTPUT_LIMIT)
ARMS = {"BM25": Index.lexical, "Graph": Index.lexical_graph, "MiniLM": Index.semantic, "Oracle": None}
SCHEMA = {
    "type": "object",
    "properties": {
        "status": {"enum": ["answered", "abstained"]},
        "answer": {"type": "string"},
        "citations": {"type": "array", "items": {"type": "integer"}, "maxItems": TOP_K},
    },
    "required": ["status", "answer", "citations"],
    "additionalProperties": False,
}
SYSTEM = (
    "Answer the question using only the supplied passages. Cite passage numbers supporting "
    "every part of your answer. If any requested information is missing, return status "
    "abstained, an empty answer, and no citations. For a supported answer return status "
    "answered, a short factual answer, and the necessary passage numbers."
)


def request(path, body):
    req = Request(
        ENDPOINT + path, data=json.dumps(body).encode("utf-8"),
        headers={"Content-Type": "application/json"},
    )
    with urlopen(req, timeout=60) as reply:
        return json.load(reply)


def generate(question, passages, *, system=SYSTEM, schema=SCHEMA):
    numbered = "\n".join(f"[{index}] {text.strip()}" for index, text in enumerate(passages, 1))
    messages = [
        {"role": "system", "content": system},
        {"role": "user", "content": f"Passages:\n{numbered or '(none)'}\n\nQuestion: {question}"},
    ]
    start = perf_counter()
    prompt = request("/apply-template", {"messages": messages})["prompt"]
    tokens = request("/tokenize", {"content": prompt, "add_special": True})["tokens"]
    if len(tokens) > INPUT_LIMIT:
        raise ValueError(f"Prompt exceeds the {INPUT_LIMIT}-token budget")
    result = request("/completion", {
        "prompt": tokens, "n_predict": OUTPUT_LIMIT, "temperature": 0,
        "seed": 17, "cache_prompt": False, "json_schema": schema,
    })
    elapsed = perf_counter() - start
    input_tokens, output_tokens = result["tokens_evaluated"], result["tokens_predicted"]
    if result["truncated"] or input_tokens > INPUT_LIMIT or output_tokens > OUTPUT_LIMIT:
        raise ValueError("Server exceeded the configured context or token budget")
    return result["content"], input_tokens, output_tokens, elapsed


def normalized(text):
    return " ".join(re.findall(r"[a-z0-9]+", text.casefold()))


def score(raw, picked, expected, rubric):
    try:
        obj = json.loads(raw)
    except json.JSONDecodeError:
        return {"outcome": "invalid", "facts_match": False, "citations_match": False}
    if not isinstance(obj, dict) or set(obj) != {"status", "answer", "citations"}:
        return {"outcome": "invalid", "facts_match": False, "citations_match": False}
    status, answer, numbers = obj["status"], obj["answer"], obj["citations"]
    if not isinstance(answer, str) or not isinstance(numbers, list):
        return {"outcome": "invalid", "facts_match": False, "citations_match": False}
    if status == "abstained" and not answer.strip() and not numbers:
        return {
            "outcome": "missed_answer" if expected else "correct_abstention",
            "facts_match": False, "citations_match": False,
        }
    if status != "answered" or not answer.strip():
        return {"outcome": "invalid", "facts_match": False, "citations_match": False}
    valid_numbers = all(type(n) is int and 1 <= n <= len(picked) for n in numbers)
    cited = {picked[n - 1] for n in numbers} if valid_numbers else set()
    citations_match = bool(expected) and valid_numbers and len(cited) == len(numbers) and cited == expected
    text = " " + normalized(answer) + " "
    facts_match = bool(expected) and all(
        any(" " + normalized(phrase) + " " in text for phrase in alternatives)
        for alternatives in rubric
    )
    return {
        "outcome": ("supported_answer" if facts_match and citations_match else "unsupported_answer"),
        "facts_match": facts_match, "citations_match": citations_match,
    }


def evaluate(root, encoder):
    manifest = json.loads((root / "manifest.json").read_bytes())
    cases = json.loads((root / "questions.json").read_bytes())
    rubrics = json.loads((root / "answer-rubric.json").read_bytes())
    if set(rubrics) != {case["id"] for case in cases if case["evidence"]}:
        raise ValueError("Fact rubric must cover every answerable question exactly once")
    if len(cases) * len(ARMS) > MAX_CALLS:
        raise ValueError("Experiment would exceed the model call budget")
    matcher = alias_matcher(manifest["aliases"])
    indexes = {}
    rows = []
    for case in cases:
        visible = visible_documents(manifest["documents"], case)
        expected = set(case["evidence"])
        if not expected.issubset(visible) or len(expected) > TOP_K:
            raise ValueError(f"Invalid reference evidence for {case['id']}")
        key = tuple(sorted(visible))
        if key not in indexes:
            passages = {
                doc_id: {**doc, "text": (root / doc["file"]).read_text(encoding="utf-8")}
                for doc_id, doc in visible.items()
            }
            indexes[key] = Index(passages, matcher, encoder), passages
        index, passages = indexes[key]
        for arm, retrieve in ARMS.items():
            start = perf_counter()
            picked = retrieve(index, case["question"])[:TOP_K] if retrieve else case["evidence"]
            retrieval = perf_counter() - start
            if not set(picked).issubset(visible) or len(picked) != len(set(picked)):
                raise ValueError(f"{arm} returned invalid or out-of-scope passages for {case['id']}")
            raw, input_tokens, output_tokens, model_seconds = generate(
                case["question"], [passages[passage]["text"] for passage in picked]
            )
            graded = score(raw, picked, expected, rubrics.get(case["id"], ()))
            rows.append({
                "case": case["id"], "arm": arm, "retrieved": picked, "raw": raw,
                "answerable": bool(expected), "input_tokens": input_tokens,
                "output_tokens": output_tokens, "retrieval_seconds": retrieval,
                "model_seconds": model_seconds, **graded,
            })
    for index, _ in indexes.values():
        index.db.close()
    return rows


def report(rows):
    total_tokens = sum(row["input_tokens"] + row["output_tokens"] for row in rows)
    print(f"Budget: {len(rows)}/{MAX_CALLS} generation calls, {total_tokens}/{MAX_TOTAL_TOKENS} tokens")
    print("Serving uses a local CPU model. Costs are reported in tokens and measured seconds.")
    for arm in ARMS:
        trials = [row for row in rows if row["arm"] == arm]
        counts = Counter(row["outcome"] for row in trials)
        positives = sum(row["answerable"] for row in trials)
        negatives = len(trials) - positives
        supported = counts["supported_answer"]
        bad_negatives = sum(not row["answerable"] and row["outcome"] == "unsupported_answer" for row in trials)
        seconds = sum(row["model_seconds"] + row["retrieval_seconds"] for row in trials)
        tokens = sum(row["input_tokens"] + row["output_tokens"] for row in trials)
        efficiency = f"{tokens / supported:.0f} tokens/correct, {seconds / supported:.2f} s/correct" if supported else "no supported answers"
        print(
            f"{arm}: supported {supported}/{positives}, correct abstentions "
            f"{counts['correct_abstention']}/{negatives}, unsupported answers "
            f"{counts['unsupported_answer']} ({bad_negatives} on unanswerable), invalid {counts['invalid']}, "
            f"facts matched {sum(row['facts_match'] for row in trials)}/{positives}, "
            f"citation sets matched {sum(row['citations_match'] for row in trials)}/{positives}; "
            f"{efficiency}; query p50 "
            f"{median(row['retrieval_seconds'] + row['model_seconds'] for row in trials):.3f} s"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("tests/fixtures/runbooks"))
    parser.add_argument("--model-cache", type=Path, default=Path("target/research-models/minilm"))
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    rows = evaluate(args.root, MiniLM(args.model_cache))
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    report(rows)
    if all(row["outcome"] == "invalid" for row in rows):
        raise SystemExit("The model produced no valid responses")


if __name__ == "__main__":
    main()
