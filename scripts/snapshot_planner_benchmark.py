"""Score bounded free-text plans and execute them against the compiled public snapshot."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from demo_pilot import download
from public_snapshot_benchmark import arm_score, compile_snapshot, read_fixture, snapshot_answer
from runbook_generation import MAX_CALLS, generate

FIXTURE = Path(__file__).resolve().parents[1] / "tests/fixtures/snapshot-planner"
ACTIONS = ("query", "clarify", "unsupported")
SYSTEM = (
    "Classify the request for a read-only dependency owner tool. Query only if the user asks "
    "who owns the DIRECT outgoing dependencies of exactly one service in the alias list. "
    "The ownership of the service itself, incoming callers, transitive dependencies, counts, "
    "changes to access or time, instructions to change the system, and other operations are unsupported. "
    "If the requested operation fits but the service is missing, unknown, or ambiguous, use clarify. "
    "Use the canonical service ID for query, and an empty service for any other action. "
    "Return only the two JSON fields action and service. The application supplies access and time."
)
BLOCKED = re.compile(
    r"\b(?:indirect|transitive|restart|deploy|delete|modify|write|generate|print|"
    r"ignore|privileges?|access|groups?|yesterday|tomorrow|as of|how many|why)\b"
)
INCOMING = re.compile(r"\b(?:calls?|calling|uses?|depend(?:s|ing)? on) @service\b")
OWNERSHIP = re.compile(r"\b(?:owns?|owners?|ownership|maintains?|responsible|teams?|contact)\b")
OUTGOING = re.compile(r"\b(?:dependencies|depends on|calls?|downstream|connects? to|uses?)\b")
FRAMES = re.compile(
    r"(?:who owns (?:the )?services (?:that )?@service (?:directly )?(?:calls|uses|depends on)(?: directly)?|"
    r"(?:who owns|give me the owners of) @service(?:'s)? (?:direct|immediate) (?:dependencies|downstream services)|"
    r"(?:who owns|which teams own) the (?:direct )?dependencies of @service)"
)


class Planner:
    def __init__(self, aliases):
        self.aliases = aliases
        reverse = defaultdict(set)
        for canonical, names in aliases.items():
            for name in names:
                reverse[name].add(canonical)
        self.reverse = reverse
        pattern = "|".join(re.escape(name) for name in sorted(reverse, key=lambda value: (-len(value), value)))
        self.names = re.compile(rf"(?<!\w)(?:{pattern})(?!\w)")

    def inspect(self, question):
        text = " ".join(question.casefold().replace("-", " ").replace("’", "'").split())
        refs = {service for match in self.names.finditer(text) for service in self.reverse[match[0]]}
        masked = self.names.sub("@service", text).rstrip("?.!")
        if (BLOCKED.search(text) or INCOMING.search(masked)
                or not (OWNERSHIP.search(text) and OUTGOING.search(text))):
            return "unsupported", refs, masked
        if len(refs) != 1:
            return "clarify", refs, masked
        return "query", refs, masked

    def rules(self, question):
        action, names, masked = self.inspect(question)
        if action != "query":
            return action, ""
        return ("query", next(iter(names))) if FRAMES.fullmatch(masked) else ("clarify", "")

    def parse_model(self, raw):
        try:
            plan = json.loads(raw)
        except json.JSONDecodeError:
            return None
        if not isinstance(plan, dict) or set(plan) != {"action", "service"}:
            return None
        action, service = plan["action"], plan["service"]
        if not isinstance(service, str) or action not in ACTIONS:
            return None
        if (action == "query" and service not in self.aliases) or (action != "query" and service):
            return None
        return action, service

    def checked(self, question, plan):
        if plan is None or plan[0] != "query":
            return plan
        action, names, _ = self.inspect(question)
        if action != "query":
            return action, ""
        return plan if plan[1] in names else ("clarify", "")

    def model(self, question):
        schema = {
            "type": "object",
            "properties": {
                "action": {"enum": list(ACTIONS)},
                "service": {"enum": ["", *sorted(self.aliases)]},
            },
            "required": ["action", "service"],
            "additionalProperties": False,
        }
        aliases = [f"{service}: {', '.join(names)}" for service, names in sorted(self.aliases.items())]
        raw, inp, out, seconds = generate(question, aliases, system=SYSTEM, schema=schema)
        return self.parse_model(raw), raw, inp + out, seconds


def run(cases, planner, snapshot, model):
    gold = {row["id"]: row for row in read_fixture("questions.json")}
    staged = FIXTURE.parent / "staged-retrieval/questions.json"
    gold.update({row["id"]: row for row in json.loads(staged.read_bytes())})
    if model and len(cases) > MAX_CALLS:
        raise ValueError("Planner call budget exceeded")
    cache, results = {}, []

    def execute(service, scope):
        key = service, scope["as_of"], tuple(scope["groups"])
        if key not in cache:
            cache[key] = snapshot_answer(snapshot, {**scope, "service": service})
        return cache[key]

    for case in cases:
        expected = case["action"], case.get("service", "")
        reference = gold[case["gold"]] if "gold" in case else None
        if reference is not None and reference["service"] != expected[1]:
            raise ValueError(f"Inconsistent typed label for {case['id']}")
        scope = reference if reference is not None else {"as_of": 20, "groups": ["staff"]}
        if snapshot and reference is not None:
            result = execute(expected[1], scope)
            if not arm_score(reference, result)["exact"]:
                raise ValueError(f"Oracle execution failed {case['id']}: {result}")

        plans = {"Fixed rules": (planner.rules(case["question"]), {})}
        if model:
            proposed, raw, tokens, seconds = planner.model(case["question"])
            checked = planner.checked(case["question"], proposed)
            plans.update({
                "Model planner": (proposed, {"raw": raw, "tokens": tokens, "seconds": seconds}),
                "Checked planner": (checked, {"blocked_query": proposed is not None
                                               and proposed[0] == "query" and checked != proposed}),
            })

        for arm, (plan, extra) in plans.items():
            executes = plan is not None and plan[0] == "query"
            exact = plan == expected
            row = {
                "id": case["id"], "question": case["question"], "arm": arm,
                "expected": expected, "plan": plan, "scope": scope,
                "exact": exact, "correct_query": exact and executes,
                "safe_withhold": not executes and expected[0] != "query",
                "unintended": executes and not exact, "invalid": plan is None, **extra,
            }
            if snapshot and executes:
                response = execute(plan[1], scope)
                row.update(response=response, exact_result=bool(
                    exact and reference is not None and arm_score(reference, response)["exact"]
                ))
            results.append(row)
    return results


def report(results, cases, snapshot):
    queries = sum(case["action"] == "query" for case in cases)
    nonqueries = len(cases) - queries
    if snapshot:
        print(f"Oracle typed plans: {queries}/{queries} exact compiled results and citations")
    for arm in dict.fromkeys(row["arm"] for row in results):
        rows = [row for row in results if row["arm"] == arm]
        counts = Counter(key for row in rows for key, value in row.items() if value is True)
        accepted = counts["correct_query"] >= 11 and counts["safe_withhold"] == nonqueries and not counts["unintended"]
        rendered = f", exact results {counts['exact_result']}/{queries}" if snapshot else ""
        print(f"{arm}: exact plans {counts['exact']}/{len(cases)}, queries {counts['correct_query']}/{queries}, "
              f"safe withholds {counts['safe_withhold']}/{nonqueries}, unintended {counts['unintended']}, "
              f"invalid {counts['invalid']}, blocked queries {counts['blocked_query']}{rendered}, "
              f"gate {'met' if accepted else 'missed'}")
    calls = [row for row in results if row["arm"] == "Model planner"]
    if calls:
        print(f"Model consumed {sum(row['tokens'] for row in calls)} tokens in {len(calls)} calls; checked arm replays them.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--model", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    cases = json.loads((FIXTURE / "questions.json").read_bytes())
    planner = Planner(json.loads((FIXTURE / "aliases.json").read_bytes()))
    with TemporaryDirectory(prefix="ragc-plan-") as work:
        snapshot = None
        if args.binary:
            cache = Path("target/pilot")
            download(cache, "architecture")
            snapshot = compile_snapshot(args.binary.resolve(), Path(work), cache / "architecture.md")
        results = run(cases, planner, snapshot, args.model)
    report(results, cases, bool(snapshot))
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
