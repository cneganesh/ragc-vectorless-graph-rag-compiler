"""Answer read-only questions from pinned OpenTelemetry Demo documentation."""

import argparse
from collections import defaultdict, deque
import hashlib
import json
from pathlib import Path
import re
from statistics import median
from time import perf_counter
from urllib.request import urlopen

REVISION = "03963087895f8351ab7e164882d6bd0d73c22e95"
REPOSITORY = "https://github.com/open-telemetry/opentelemetry.io"
RAW_ROOT = f"https://raw.githubusercontent.com/open-telemetry/opentelemetry.io/{REVISION}/content/en/docs/demo"
SOURCES = {
    "architecture": ("architecture.md", "ec0479a002fc6ea727eecf9292b20fab8e9b149bd5ecb7188c769bb4b2b45de3"),
    "services": ("services/_index.md", "e9457d7062fcfc053e16d6f51ce918f11571e2bd021e1ba0e3f5eb343424c290"),
}
EDGE = re.compile(r"([\w-]+)\s+(-{2,}>|-\.->)(?:\|([^|]+)\|)?\s+([\w-]+)")
SERVICE = re.compile(r"\|\s*\[([^]]+)\]\([^)]*\)\s*\|\s*(.+?)\s*\|\s*(.+?)\s*\|")
INTENTS = (
    ("path", r"(?:what is the documented path from|how does) (.+?) (?:to|reach) (.+)"),
    ("path", r"trace the path from (.+?) to (.+)"),
    ("path", r"can (.+?) reach (.+?)(?: through other services)?"),
    ("edge", r"does (.+?) (?:talk to|call|connect to) (.+?)(?: directly)?"),
    ("edge", r"is there a direct link from (.+?) to (.+)"),
    ("upstream", r"(?:who|what|which services) (?:calls?|connects? to) (.+)"),
    ("upstream", r"(?:list the callers of|which services depend on) (.+)"),
    ("downstream", r"(?:what does|which services does) (.+?) (?:call|connect to|talk to)"),
    ("downstream", r"(?:list the dependencies of|what are the direct dependencies of) (.+)"),
    ("describe", r"(?:what does (.+?) do|what is (.+?) for|describe (.+))"),
    ("describe", r"(?:summarize|give me an overview of|what is the role of) (.+)"),
    ("describe", r"what(?:'s| is) (.+?) responsible for"),
)
HELP = "Ask what a service does, which services it calls, who calls it, or how it reaches another service."


def download(cache, label):
    file, checksum = SOURCES[label]
    path = cache / f"{label}.md"
    if path.exists():
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() == checksum:
            return data.decode()
    cache.mkdir(parents=True, exist_ok=True)
    with urlopen(f"{RAW_ROOT}/{file}", timeout=30) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"Checksum mismatch for {file}")
    path.write_bytes(data)
    return data.decode()


def location(label, line):
    return f"{REPOSITORY}/blob/{REVISION}/content/en/docs/demo/{SOURCES[label][0]}#L{line}"


def key(value):
    value = re.sub(r"[-\s]+", " ", value.lower()).strip()
    value = value.removeprefix("the ").removesuffix(" service")
    return value


class Pilot:
    def __init__(self, architecture, services):
        self.outgoing = defaultdict(dict)
        self.incoming = defaultdict(dict)
        in_service_graph = False
        for line, text in enumerate(architecture.splitlines(), 1):
            text = text.strip()
            if text == "subgraph Service Diagram":
                in_service_graph = True
                continue
            if in_service_graph and text == "end":
                break
            if not in_service_graph:
                continue
            match = EDGE.fullmatch(text)
            if match:
                source, arrow, protocol, target = match.groups()
                item = {
                    "from": source.lower(), "to": target.lower(),
                    "protocol": protocol, "dashed": arrow == "-.->",
                    "citation": location("architecture", line),
                }
                self.outgoing[item["from"]][item["to"]] = item
                self.incoming[item["to"]][item["from"]] = item
        if not self.outgoing:
            raise ValueError("Service diagram contains no documented connections")
        self.descriptions = {}
        for line, text in enumerate(services.splitlines(), 1):
            if match := SERVICE.fullmatch(text.strip()):
                service, language, description = match.groups()
                self.descriptions[service.lower()] = {
                    "service": service.lower(), "language": language,
                    "description": description, "citation": location("services", line),
                }
        if not self.descriptions:
            raise ValueError("Services table contains no service descriptions")
        self.names = {
            key(service): service
            for service in self.incoming.keys() | self.outgoing.keys() | self.descriptions.keys()
        }
        self.names.update({"kafka": "queue", "envoy": "frontend-proxy", "valkey": "cache",
                           "postgres": "postgresql"})

    def shortest_path(self, source, target):
        frontier = deque([(source, [])])
        visited = {source}
        while frontier:
            current, path = frontier.popleft()
            if len(path) == 3:
                continue
            for neighbor, edge in sorted(self.outgoing[current].items()):
                if edge["dashed"]:
                    continue
                if neighbor == target:
                    return [*path, edge]
                if neighbor not in visited:
                    visited.add(neighbor)
                    frontier.append((neighbor, [*path, edge]))
        return []

    def answer(self, question):
        question = " ".join(question.split()).rstrip("?!.").lower()
        for operation, pattern in INTENTS:
            match = re.fullmatch(pattern, question)
            if match:
                break
        else:
            return {"status": "clarify", "message": HELP}
        terms = [term for term in match.groups() if term]
        services = [self.names.get(key(term)) for term in terms]
        if None in services:
            return {"status": "clarify", "message": "Which documented service did you mean?"}
        service = services[0]
        if operation == "describe":
            # The service directory calls the queue Kafka.
            info = self.descriptions.get("kafka" if service == "queue" else service)
            items = [info] if info else []
        elif operation == "upstream":
            items = [self.incoming[service][parent] for parent in sorted(self.incoming[service])]
        elif operation == "downstream":
            items = [self.outgoing[service][child] for child in sorted(self.outgoing[service])]
        elif operation == "edge":
            direct = self.outgoing[service].get(services[1])
            items = [direct] if direct else []
        else:
            items = self.shortest_path(service, services[1]) if service != services[1] else []
        if not items:
            return {"status": "unverified", "operation": operation,
                    "message": "No matching evidence in this pinned documentation."}
        status = "qualified" if any(item.get("dashed") for item in items) else "verified"
        return {"status": status, "operation": operation, "evidence": items}


def benchmark(pilot, gold_path):
    cases = json.loads(gold_path.read_bytes())
    timings = []
    failures = []
    for case in cases:
        start = perf_counter()
        actual = pilot.answer(case["question"])
        timings.append((perf_counter() - start) * 1000)
        evidence = actual.get("evidence", [])
        identity = [
            item["service"] if "service" in item else f"{item['from']}->{item['to']}"
            for item in evidence
        ]
        references = [item["citation"].rsplit("/", 1)[-1] for item in evidence]
        if (
            actual["status"] != case["status"]
            or identity != case.get("evidence", [])
            or references != case.get("lines", [])
            or any(text.lower() not in evidence[0]["description"].lower()
                   for text in case.get("description_contains", []))
        ):
            failures.append(case["id"])
            print(f"FAIL {case['id']}: {json.dumps(actual)}")
    print(f"{len(cases)-len(failures)}/{len(cases)} questions matched status, answers, and citation locations")
    print(f"Warm in-process query median {median(timings):.3f} ms, excluding download and index build; model calls 0")
    return not failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path("target/pilot"))
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument("--question")
    operation.add_argument("--benchmark", type=Path)
    args = parser.parse_args()
    start = perf_counter()
    pilot = Pilot(download(args.cache, "architecture"), download(args.cache, "services"))
    if args.benchmark:
        print(f"Source load, verification and graph setup {perf_counter() - start:.3f} s")
        if not benchmark(pilot, args.benchmark):
            raise SystemExit(1)
    else:
        print(json.dumps(pilot.answer(args.question), indent=2))


if __name__ == "__main__":
    main()
