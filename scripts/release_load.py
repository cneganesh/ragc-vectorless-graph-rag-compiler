"""Exercise a burst of in-process lookups through the chatbot's normal answer path."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
from time import perf_counter

from release_facts import FACTS, ReleaseFacts


def percentile(values, quantile):
    return values[math.ceil(quantile * len(values)) - 1]


def run(engine, cases, requests, workers):
    start = perf_counter()

    def ask(index):
        case = cases[index % len(cases)]
        result = engine.answer(case["question"])
        elapsed = perf_counter() - start
        expected_citations = [case["citation"]] if "citation" in case else []
        correct = (
            result["status"] == case["status"]
            and result.get("event") == case.get("event")
            and result.get("evidence") == case.get("evidence")
            and result.get("citations", []) == expected_citations
        )
        return correct, elapsed

    with ThreadPoolExecutor(max_workers=workers) as pool:
        results = list(pool.map(ask, range(requests)))
    duration = perf_counter() - start
    timings = sorted(elapsed * 1000 for _, elapsed in results)
    exact = sum(correct for correct, _ in results)
    print(
        f"{requests} requests, {workers} workers: {exact}/{requests} exact, "
        f"{requests / duration:,.0f} requests/s; "
        f"burst completion p50 {percentile(timings, .50):.1f} ms, "
        f"p95 {percentile(timings, .95):.1f} ms, p99 {percentile(timings, .99):.1f} ms"
    )
    return exact == requests


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--requests", type=int, default=10_000)
    parser.add_argument("--workers", type=int, nargs="+", default=[1, 8, 32])
    args = parser.parse_args()
    if args.requests < 1 or any(count < 1 for count in args.workers):
        parser.error("request and worker counts must be positive")
    cases = json.loads(FACTS.with_name("questions.json").read_bytes())
    engine = ReleaseFacts.load()
    print("One shared in-process index, all arrivals at burst start, no HTTP or generation.")
    results = [run(engine, cases, args.requests, count) for count in args.workers]
    if not all(results):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
