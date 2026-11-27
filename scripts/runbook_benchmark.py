"""Compare runbook evidence retrieval on identical time- and access-scoped inputs."""

import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import sqlite3
from statistics import mean, median
from time import perf_counter
from urllib.request import urlopen

MODEL_REVISION = "1110a243fdf4706b3f48f1d95db1a4f5529b4d41"
MODEL_URL = f"https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2/resolve/{MODEL_REVISION}"
MODEL_FILES = {
    "tokenizer.json": "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037",
    "onnx/model_O2.onnx": "1de3905029190b398c7d300b530e320cf4b5e7d3dfb9af1429ebd73fd9a16faf",
}
TOP_K = 3


def model_file(directory, name):
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / Path(name).name
    if path.exists():
        with path.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() == MODEL_FILES[name]:
                return path
    staging = path.with_suffix(path.suffix + ".part")
    with urlopen(f"{MODEL_URL}/{name}", timeout=90) as remote, staging.open("wb") as output:
        while chunk := remote.read(256 * 1024):
            output.write(chunk)
    with staging.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != MODEL_FILES[name]:
            raise ValueError(f"Checksum mismatch for {name}")
    staging.replace(path)
    return path


class MiniLM:
    def __init__(self, directory):
        import numpy as np
        import onnxruntime as ort
        from tokenizers import Tokenizer

        self.np = np
        self.tokenizer = Tokenizer.from_file(str(model_file(directory, "tokenizer.json")))
        self.tokenizer.enable_truncation(max_length=256)
        self.tokenizer.enable_padding()
        options = ort.SessionOptions()
        options.intra_op_num_threads = 1
        self.session = ort.InferenceSession(
            str(model_file(directory, "onnx/model_O2.onnx")),
            sess_options=options,
            providers=["CPUExecutionProvider"],
        )
        self.inputs = {item.name for item in self.session.get_inputs()}

    def encode(self, texts):
        np = self.np
        tokens = self.tokenizer.encode_batch(texts)
        mask = np.asarray([item.attention_mask for item in tokens], dtype=np.int64)
        fields = {
            "input_ids": np.asarray([item.ids for item in tokens], dtype=np.int64),
            "attention_mask": mask,
            "token_type_ids": np.asarray([item.type_ids for item in tokens], dtype=np.int64),
        }
        hidden, *_ = self.session.run(None, {key: fields[key] for key in self.inputs})
        weights = mask[..., None]
        vectors = (hidden * weights).sum(axis=1) / weights.sum(axis=1).clip(min=1)
        return vectors / np.linalg.norm(vectors, axis=1, keepdims=True).clip(min=1e-12)


def visible_documents(documents, case):
    latest = {}
    for doc in documents:
        if doc["effective_at"] > case["as_of"]:
            continue
        current = latest.get(doc["source"])
        if current is None or doc["effective_at"] > current["effective_at"]:
            latest[doc["source"]] = doc
    return {
        doc["id"]: doc for doc in latest.values()
        if case["as_of"] < doc["expires_at"] and set(doc["audience"]).intersection(case["groups"])
    }


def alias_matcher(aliases):
    alternatives = "|".join(re.escape(alias) for alias in sorted(aliases, key=len, reverse=True))
    return re.compile(rf"(?<!\w)(?:{alternatives})(?!\w)", re.IGNORECASE)


class Index:
    def __init__(self, visible, matcher, encoder):
        self.ids = sorted(visible)
        self.id_order = {key: index for index, key in enumerate(self.ids)}
        self.matcher = matcher
        self.db = sqlite3.connect(":memory:")
        self.db.execute("CREATE VIRTUAL TABLE passages USING fts5(id UNINDEXED, body, tokenize='porter unicode61')")
        self.db.executemany("INSERT INTO passages VALUES (?, ?)", [
            (key, visible[key]["text"]) for key in self.ids
        ])
        self.entities = {key: self.mentions(visible[key]["text"]) for key in self.ids}
        self.entity_documents = defaultdict(set)
        for key, entities in self.entities.items():
            for entity in entities:
                self.entity_documents[entity].add(key)
        self.encoder = encoder
        self.vectors = encoder.encode([visible[key]["text"] for key in self.ids]) if encoder and self.ids else None

    def mentions(self, text):
        return {match.group(0).lower() for match in self.matcher.finditer(text)}

    def lexical(self, question):
        tokens = set(re.findall(r"[^\W_]+", question.lower()))
        if not tokens:
            return []
        expression = " OR ".join(f'"{token}"' for token in sorted(tokens))
        return [key for (key,) in self.db.execute(
            "SELECT id FROM passages WHERE passages MATCH ? ORDER BY bm25(passages), id",
            (expression,),
        )]

    def lexical_graph(self, question):
        lexical = self.lexical(question)
        frontier = self.mentions(question).intersection(self.entity_documents)
        if not frontier and lexical:
            frontier = self.entities[lexical[0]]
        visited = set()
        depth = {}
        for hop in range(3):
            visited.update(frontier)
            matches = {key for entity in frontier for key in self.entity_documents[entity]}
            newly_found = matches.difference(depth)
            depth.update((key, hop) for key in newly_found)
            frontier = {entity for key in newly_found for entity in self.entities[key]} - visited
        lexical_order = {key: index for index, key in enumerate(lexical)}
        return sorted(depth.keys() | lexical_order.keys(), key=lambda key: (
            depth.get(key, 3), lexical_order.get(key, len(lexical)), key,
        ))

    def semantic(self, question):
        if self.vectors is None:
            return []
        scores = self.vectors @ self.encoder.encode([question])[0]
        return sorted(self.ids, key=lambda key: (-scores[self.id_order[key]], key))


def grade(cases, rankings):
    positive = [item for item in cases if item["evidence"]]
    recall = []
    complete = 0
    reciprocal_ranks = []
    for case in positive:
        wanted = set(case["evidence"])
        returned = rankings[case["id"]]
        hits = len(wanted.intersection(returned[:TOP_K]))
        recall.append(hits / len(wanted))
        complete += hits == len(wanted)
        reciprocal_ranks.append(next((1 / rank for rank, key in enumerate(returned, 1) if key in wanted), 0))
    negatives = [item for item in cases if not item["evidence"]]
    surfaced = sum(bool(rankings[item["id"]]) for item in negatives)
    return (f"recall@{TOP_K}={mean(recall):.1%}, complete@{TOP_K}={complete}/{len(positive)}, "
            f"MRR={mean(reciprocal_ranks):.3f}, candidates on unsupported cases={surfaced}/{len(negatives)}")


def run(root, encoder):
    manifest = json.loads((root / "manifest.json").read_bytes())
    cases = json.loads((root / "questions.json").read_bytes())
    documents = manifest["documents"]
    for doc in documents:
        doc["text"] = (root / doc["file"]).read_text(encoding="utf-8")
    matcher = alias_matcher(manifest["aliases"])
    identity = hashlib.sha256()
    for name in sorted({"manifest.json", "questions.json", *(doc["file"] for doc in documents)}):
        identity.update(name.encode() + b"\0" + (root / name).read_bytes().replace(b"\r\n", b"\n"))
    print(f"Runbook corpus SHA-256 {identity.hexdigest()}")
    methods = {
        "SQLite BM25": Index.lexical,
        "BM25 plus entity graph": Index.lexical_graph,
    }
    if encoder:
        methods["MiniLM cosine"] = Index.semantic
        print(f"Embedding model: all-MiniLM-L6-v2 at {MODEL_REVISION}")
    rankings = {name: {} for name in methods}
    timings = defaultdict(list)
    indexes = {}
    build_seconds = 0
    for case in cases:
        visible = visible_documents(documents, case)
        if not set(case["evidence"]).issubset(visible):
            raise ValueError(f"{case['id']} has a gold passage outside its access and time scope")
        key = tuple(sorted(visible))
        if key not in indexes:
            start = perf_counter()
            indexes[key] = Index(visible, matcher, encoder)
            build_seconds += perf_counter() - start
        index = indexes[key]
        for name, retrieve in methods.items():
            start = perf_counter()
            ranked = retrieve(index, case["question"])
            timings[name].append((perf_counter() - start) * 1_000)
            if not set(ranked).issubset(visible) or len(set(ranked)) != len(ranked):
                raise ValueError(f"{name} returned inaccessible, obsolete, or duplicate evidence for {case['id']}")
            rankings[name][case["id"]] = ranked
    print(f"{len(documents)} passages, {len(cases)} questions, {len(indexes)} visibility sets, "
          f"combined scoped index setup {build_seconds:.3f} s")
    for name, ranked in rankings.items():
        print(f"{name}: {grade(cases, ranked)}; query p50 {median(timings[name]):.3f} ms")
        misses = [case["id"] for case in cases if not set(case["evidence"]).issubset(ranked[case["id"]][:TOP_K])]
        print("  Incomplete top-three evidence: " + (", ".join(misses) if misses else "none"))
    for index in indexes.values():
        index.db.close()
    print("Returned candidates are evidence leads. Unsupported cases are reported separately from positive recall.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("tests/fixtures/runbooks"))
    parser.add_argument("--model-cache", type=Path, default=Path("target/research-models/minilm"))
    parser.add_argument("--embeddings", action="store_true")
    args = parser.parse_args()
    run(args.root, MiniLM(args.model_cache) if args.embeddings else None)


if __name__ == "__main__":
    main()
