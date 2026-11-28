# RAGC

RAGC is an independent research prototype for answering bounded questions from verifiable records. The Rust CLI compiles documents into a local graph and queries explicit service-catalog facts. A small Python reference implementation tests a simpler idea for version-sensitive documentation. Where a question identifies a product, release, and item, an exact lookup can return the recorded event and its source without calling a model.

## Try the chatbot

From the repository root with Python 3.11 or newer:

```text
python -B scripts/release_chat.py
```

Try these messages:

- `Python 3.10: distutils` reports deprecation.
- `Python 3.12: distutils` reports removal.
- `Kubernetes 1.25: batch/v1beta1 CronJob` gives the documented API change.
- `Python 3.13: distutils` reports that there is no matching event in this dataset.
- `What happened to CronJob?` asks for the release and API version.

The chatbot uses the bundled public-source facts. It runs offline without Docker, a Rust build, or an API key. Ask about one release at a time. Type `/quit` to exit.

## Connect an existing chatbot

Call the command below from your backend for a single JSON result. Pass the question as a subprocess argument with shell execution disabled. In a Python service, import `ReleaseFacts` from `scripts/release_facts.py`, load it once at startup, and call `answer(question)` for each turn.

```text
python -B scripts/release_chat.py --question "Python 3.12: distutils"
```

Render `message` and `citations` for `verified`. For `clarify`, ask for the missing release or item or present a structured selector. For `unverified`, show that the approved catalog lacks evidence. If you later add fallback, keep its answer provenance visible and validate any asserted facts against policy and sources.

## Test the research

```text
python -B scripts/test_release_facts.py
python -B scripts/release_benchmark.py
python -B scripts/release_load.py
python -B scripts/demo_pilot.py --benchmark tests/fixtures/public-pilot/questions.json
```

[Research roadmap](docs/RESEARCH_ROADMAP.md) records the hypotheses, scores, and limitations. See the [production path](docs/PRODUCTION_PATH.md) for an organization-facing pilot.

## Rust CLI and library

Use a Rust toolchain on Linux with native build tools. GitHub Actions runs the Rust suite on Linux for contributors on restricted Windows machines.

```text
cargo test
cargo test --test pdf_extraction_test -- --nocapture
cargo run -- compile --input tests/fixtures/docs/example.txt --schema tests/fixtures/schema.yaml --out scratch.rag
cargo run -- query --workspace scratch.rag --format json "entities Person"
cargo run -- catalog --source tests/fixtures/catalog/services.csv owner Billing
```

The compiler writes a JSONL workspace directory and sibling binary artifacts. The query command prefers a sibling binary when present. Text, CSV, SQL, and PDF have ingestion paths. SQL is parsed as input. Office ingestion returns an unavailable error. The library exports the same core operations through `src/lib.rs`. See [contributor instructions](AGENTS.md) and the [binary format](docs/binary_format.md).
