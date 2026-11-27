"""Compare short answers, a deterministic evidence gate, and direct evidence answers."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
from time import perf_counter

from runbook_benchmark import TOP_K, visible_documents
from runbook_generation import INPUT_LIMIT, OUTPUT_LIMIT, SCHEMA, generate, normalized, request, score

COMPACT_LIMIT = 48
MAX_CASES = 16
ARMS = ("baseline", "compact", "compact_gated", "direct")
OWNER = re.compile(r"The on-call team for (?P<entity>[^.]+?) is (?P<value>[^.]+)\.", re.I)
DESTINATION = re.compile(r"(?P<entity>[^.]+?) routes events to (?P<value>[^.]+)\.", re.I)
ABSTENTION = '{"status":"abstained","answer":"","citations":[]}'


def candidate(pattern, entity, passages):
    values = defaultdict(list)
    for number, passage in enumerate(passages, 1):
        for statement in passage.splitlines():
            match = pattern.fullmatch(statement.strip())
            if match and match["entity"].casefold() == entity.casefold():
                values[match["value"].strip()].append(number)
    if len(values) != 1:
        return None
    return next(iter(values.items()))


def evidence_proof(operation, entity, passages):
    if operation == "owner":
        owner = candidate(OWNER, entity, passages)
        return (owner[0], [owner[1]]) if owner else None
    destination = candidate(DESTINATION, entity, passages)
    if not destination:
        return None
    if operation == "destination":
        return destination[0], [destination[1]]
    if operation != "downstream_owner":
        raise ValueError(f"Unknown operation {operation}")
    owner = candidate(OWNER, destination[0], passages)
    return (owner[0], [destination[1], owner[1]]) if owner else None


def answer_json(value, numbers):
    return json.dumps({"status": "answered", "answer": value, "citations": sorted(set(numbers))})


def accepted(raw, proof):
    try:
        result = json.loads(raw)
    except json.JSONDecodeError:
        return False
    if not isinstance(result, dict) or set(result) != {"status", "answer", "citations"}:
        return False
    if result["status"] != "answered" or not isinstance(result["answer"], str):
        return False
    value, support_groups = proof
    if result["answer"].strip().casefold() != value.casefold():
        return False
    numbers = result["citations"]
    if not isinstance(numbers, list) or not all(type(number) is int for number in numbers):
        return False
    cited = set(numbers)
    return (
        len(cited) == len(numbers)
        and cited <= set().union(*support_groups)
        and all(cited.intersection(group) for group in support_groups)
    )


def compact_generate(question, passages):
    numbered = "\n".join(f"[{index}] {text}" for index, text in enumerate(passages, 1))
    messages = [
        {"role": "system", "content": (
            "Use only the passages. Return JSON keys status, answer, citations in that order. "
            "Use status answered only when the passages prove a single answer. "
            "Answer with only the exact team or service name, never a sentence. Cite passage numbers. "
            "If evidence is missing, ambiguous, or conflicting, return abstained with an empty answer and no citations."
        )},
        {"role": "user", "content": f"Passages:\n{numbered or '(none)'}\n\nQuestion: {question}"},
    ]
    start = perf_counter()
    prompt = request("/apply-template", {"messages": messages})["prompt"]
    tokens = request("/tokenize", {"content": prompt, "add_special": True})["tokens"]
    if len(tokens) > INPUT_LIMIT:
        raise ValueError("Compact prompt exceeds the input token budget")
    result = request("/completion", {
        "prompt": tokens, "n_predict": COMPACT_LIMIT, "temperature": 0,
        "seed": 17, "cache_prompt": False, "json_schema": SCHEMA,
    })
    inbound, outbound = result["tokens_evaluated"], result["tokens_predicted"]
    if result["truncated"] or inbound > INPUT_LIMIT or outbound > COMPACT_LIMIT:
        raise ValueError("Server exceeded compact token budget")
    return result["content"], inbound, outbound, perf_counter() - start


def open_holdout(path):
    fixture = json.loads(path.read_bytes())
    cases = fixture["questions"]
    if len(cases) > MAX_CASES or len({case["id"] for case in cases}) != len(cases):
        raise ValueError("Invalid cases or model call budget exceeded")
    for case in cases:
        visible = visible_documents(fixture["documents"], case)
        picked = [key for key in case["packet"] if key in visible][:TOP_K]
        gold = set(case["evidence"])
        if not gold.issubset(picked) or bool(gold) != bool(case["answer"]):
            raise ValueError(f"Invalid gold evidence for {case['id']}")
        yield case, picked, [visible[key]["text"] for key in picked]


def exact_score(raw, picked, gold, expected):
    graded = score(raw, picked, gold, [[expected]] if expected else [])
    if graded["outcome"] == "supported_answer":
        value = json.loads(raw)["answer"]
        graded["exact_name"] = normalized(value) == normalized(expected)
    else:
        graded["exact_name"] = False
    return graded


def evaluate(path, baseline, compact):
    rows = []
    for case, picked, passages in open_holdout(path):
        expected = case["answer"]
        question = case["question"]
        start = perf_counter()
        proof = evidence_proof(case["operation"], case["entity"], passages)
        gate_seconds = perf_counter() - start
        if baseline is not None:
            baseline_result = baseline(question, passages)
            compact_result = compact(question, passages)
            raw, inbound, outbound, seconds = compact_result
            if proof is None:
                gated = (ABSTENTION, 0, 0, gate_seconds)
                gate_status = "insufficient"
            elif accepted(raw, proof):
                gated = (raw, inbound, outbound, seconds + gate_seconds)
                gate_status = "accepted"
            else:
                gated = (ABSTENTION, inbound, outbound, seconds + gate_seconds)
                gate_status = "rejected_output"
            arms = [
                ("baseline", baseline_result, None),
                ("compact", compact_result, None),
                ("compact_gated", gated, gate_status),
            ]
        else:
            arms = []
        direct = answer_json(proof[0], [group[0] for group in proof[1]]) if proof else ABSTENTION
        arms.append(("direct", (direct, 0, 0, gate_seconds), "proved" if proof else "insufficient"))
        for arm, (raw, inbound, outbound, seconds), gate_status in arms:
            gold = set(case["evidence"])
            rows.append({
                "case": case["id"], "arm": arm, "picked": picked, "raw": raw,
                "answerable": bool(expected), "input_tokens": inbound, "output_tokens": outbound,
                "seconds": seconds, "gate": gate_status, **exact_score(raw, picked, gold, expected),
            })
    return rows


def report(rows):
    print("The gated arm replays the compact outputs and counts only calls allowed by the policy.")
    actual_calls = sum(row["arm"] in {"baseline", "compact"} for row in rows)
    actual_tokens = sum(row["input_tokens"] + row["output_tokens"] for row in rows if row["arm"] in {"baseline", "compact"})
    limit = MAX_CASES * (2 * INPUT_LIMIT + OUTPUT_LIMIT + COMPACT_LIMIT)
    print(f"Physical experiment: {actual_calls}/{2 * MAX_CASES} model calls, {actual_tokens}/{limit} tokens")
    for arm in ARMS:
        sample = [row for row in rows if row["arm"] == arm]
        if not sample:
            continue
        counts = Counter(row["outcome"] for row in sample)
        gate = Counter(row["gate"] for row in sample)
        positives = sum(row["answerable"] for row in sample)
        calls = sum(bool(row["input_tokens"]) for row in sample)
        tokens = sum(row["input_tokens"] + row["output_tokens"] for row in sample)
        print(
            f"{arm}: supported {counts['supported_answer']}/{positives}, exact names "
            f"{sum(row['exact_name'] for row in sample)}/{positives}, "
            f"correct abstentions {counts['correct_abstention']}/{len(sample) - positives}, "
            f"unsupported answers {counts['unsupported_answer']}, invalid {counts['invalid']}, "
            f"calls {calls}, tokens {tokens}, elapsed {sum(row['seconds'] for row in sample):.2f} s"
        )
        if arm == "compact_gated":
            print(f"{arm}: skipped {gate['insufficient']} insufficient packets and rejected {gate['rejected_output']} model outputs")
        if arm in {"baseline", "compact", "direct"}:
            misses = [row["case"] for row in sample
                      if row["outcome"] not in {"supported_answer", "correct_abstention"}]
            print(f"{arm} misses: {', '.join(misses) or 'none'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixture", type=Path, default=Path("tests/fixtures/evidence-gate/holdout.json"))
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--direct-only", action="store_true")
    args = parser.parse_args()
    rows = evaluate(args.fixture, None if args.direct_only else generate, compact_generate)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    report(rows)


if __name__ == "__main__":
    main()
