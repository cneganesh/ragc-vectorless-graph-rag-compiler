# RAGC

RAGC is an independent research prototype for answering bounded questions from verifiable records. The Rust CLI compiles documents into a local graph and queries explicit service-catalog facts. A small Python reference implementation tests a simpler idea for version-sensitive documentation. Where a question identifies a product, release, and item, an exact lookup can return the recorded event and its source without calling a model.

## Try the compiled `.ragc` snapshot

This experiment compiles explicit service relationships and owners into one SQLite-backed file. The mixed-source demo generates a searchable PDF, text, and CSV and checks the results through the Python adapter.

```text
cargo build
python -B scripts/snapshot_demo.py --binary target/debug/ragc
```

On Windows use `target/debug/ragc.exe` if you have a working Rust and C toolchain. The GitHub Actions Linux run also executes the demo and shows the cited result in its summary.

To use your own files, create a JSON manifest with one entry per source version. Each entry has `source`, `version`, `file`, `effective_at`, `expires_at`, and `audience`. File paths are relative to the manifest unless absolute. Times are Unix seconds and expiry is exclusive. Use a higher effective time to supersede an earlier version of the same source. The latest version governs even when it has expired or the caller cannot see it.

```json
[
  {"source":"architecture","version":"v1","file":"architecture.pdf","effective_at":0,"expires_at":2000000000,"audience":["staff"]},
  {"source":"owners","version":"v1","file":"owners.txt","effective_at":0,"expires_at":2000000000,"audience":["staff"]}
]
```

Use one explicit statement per extracted line in text and searchable PDFs, such as `Billing depends on Ledger.` or `Ledger is owned by Platform.` Names are case-sensitive. The starter prose profile accepts letters, digits, underscores, and hyphens in names. CSV inputs use the columns `service,relation,value` with `owner` or `depends_on`. Markdown also accepts solid arrows within a fenced Mermaid Service Diagram. That adapter preserves line citations and lowercases diagram identifiers. Compilation reports unmatched lines and textless PDF pages. The starter profile does not interpret arbitrary prose, OCR scans, or extract PDF tables.

```text
cargo run -- snapshot compile --manifest sources.json --out team.ragc
cargo run -- snapshot dependency-owners --artifact team.ragc --as-of 100 --group staff Billing
```

Use a new output filename for each build. The compiler rejects an existing output. The query reads the compiled file and returns a proof for each `dependency → owner` result, including source version and SHA-256, a PDF page or text/CSV line, and a supporting excerpt. An unverified result can include partial visible proofs and the names of visible dependencies with missing ownership evidence. It does not establish that the source documents are complete.

```python
from scripts.ragc_snapshot import Snapshot

knowledge = Snapshot("team.ragc", binary="target/debug/ragc")
result = knowledge.dependency_owners("Billing", as_of=100, groups=("staff",))
```

The Python adapter invokes the same Rust CLI. In an application, derive caller groups from verified identity and send only the authorized result to a model or UI. Treat the snapshot file itself as sensitive because it contains all compiled groups' evidence. See [the system goal](goal.md).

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
