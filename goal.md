# RAGC goal and system design

## The product

**Install RAGC, give it documents, and get one portable `.ragc` file that an application can query for cited facts.** Think of the file as the chatbot’s reference library. A language model can ask it a precise question and use the result to explain the answer. The file can be replaced when the documents change without retraining the model.

The research goal is to move as much work as possible from answering each question to compiling the documents once. At question time, the engine should be able to execute joins, check dates and exceptions, show the source behind every step, and stop when the evidence runs out. A Rust compiler and query engine, a Python binding, and a language-neutral JSON interface would give other applications the same behavior.

This is achievable for defined workflows. Automatically turning every document into a complete, correct model of what it means remains an open problem. The product should report the limits of each build and make useful progress on the parts it understands.

## What replaces conventional RAG

The primary path is **query execution over compiled facts**. Conventional passage-based RAG retrieves relevant text and asks a model to work out the answer. Here the compiler prepares typed relationships and source references in advance. The runtime evaluates a stated operation against the facts. A model can translate a question into that operation or explain the result. Applications can also use the result directly through a form, dashboard, or template with zero model calls. Giving retrieved evidence to a generator still falls within the broad meaning of retrieval-augmented generation. The research claim is that document compilation and verified query execution can replace passage ranking and model inference for some classes of questions. [Original RAG paper](https://arxiv.org/abs/2005.11401)

Consider **“Who owned the services Billing depended on when this policy took effect, and which of those services had an exception?”** Useful context might span an architecture PDF, two versions of an ownership list, and an exceptions table. The hard part is identifying the correct relationships and effective dates, applying the exception rules, and citing each link. The compiled engine should resolve keys, apply the date and access scope, join the visible records, and return the supporting spans. If two visible records disagree, show the conflict. If the approval source is missing, report that the exception cannot be verified. Absence can establish “none” only when the source is explicitly authoritative and complete for that scope.

An alternative for generic questions is a long-context model given the authorized document directly. That can be a useful baseline for questions about themes or tone. For precise questions over structured records, SQL with templates or a small rule engine can answer without generation. The project earns its place if it automates document ingestion and evidence-aware execution well enough to beat those simpler options on a defined workload.

## The experience to build

The proposed interface below is a target for the first vertical slice. The current checkout has a Rust compiler and graph query code. The starter experiment implements a scoped dependency-owner query from a single `.ragc` artifact with PDF page evidence and a Python subprocess adapter. See the [README](README.md) for the runnable interface. The broader interface below remains a design target.

```sh
ragc compile ./documents --profile service-operations --output team.ragc
ragc inspect team.ragc
ragc query team.ragc --json --operation explain-dependency --subject Billing
```

```python
# Proposed API. The host application derives caller access from authenticated identity.
from ragc import open_knowledge

knowledge = open_knowledge("team.ragc")
result = knowledge.query(
    operation="explain-dependency",
    subject="Billing",
    as_of="2026-11-01",
    caller=verified_caller,
)
# Send only the authorized result to the chatbot's language model.
```

Installing the package supplies the runtime. Compiling locally creates the file. An application opens it once and calls an allowlisted tool when a question needs company knowledge. The model receives a small result with claims and citations rather than the entire database. Other languages can use the same JSON protocol. A change to the manuals triggers a rebuild or an incremental refresh and a validated snapshot swap. The normal path should require no manual labeling of individual facts. Choosing the document scope, workflow profile, and access policy remains an explicit setup step.

## Compiler, file, and runtime

| Layer | What to build |
| --- | --- |
| Document adapters | Start with searchable PDF, UTF-8 text, and CSV. Retain source hashes, document versions, page and text coordinates, and table cells where extraction supports them. Make OCR and additional formats separate adapters. Report which inputs and pages were skipped or decoded partially. |
| Fact compilation | Extract typed entities, relationships, values, validity intervals, and provenance using a workflow schema. Prefer direct parsing for structured records. For prose, start with a bounded extractor. A model may propose facts, with its version and evidence saved. Ambiguous or weakly supported proposals remain searchable evidence. Only validated facts enter the executable layer. |
| Portable artifact | Store the manifest, source spans, entity aliases, claims, support links, and indexes in one versioned read-only `.ragc` file. Include compiler and schema versions, source hashes, build diagnostics, and compatibility metadata. Store source excerpts only where policy permits. Build to staging, validate integrity, then publish a complete snapshot. |
| Query engine | Compile a typed request into parameterized lookups, bounded graph walks or joins, and explicit rules. Scope every edge and evidence span to the caller and time before traversal. Return verified, clarification needed, unverified, or conflict, along with the artifact revision and evidence for each claim. |
| Chat integration | Answer through templates where possible. A model can propose a typed plan when wording is novel. Validate identifiers, allowed operations, scope, and execution budgets in Rust. A model may explain returned evidence. Render validated claims separately so optional prose cannot silently change the result. |

Validated means an extraction or derivation met documented checks. It does not mean the source is true or complete. Keep negative statements, exceptions, and conflicting records explicit. Keep extracted text as data, including any instructions embedded in a document. It must never change model permissions or execute code. Log unsupported operations and missing source coverage so an automated build cannot quietly look more complete than it is.

## Do we need a new database?

**Use a new application format on top of SQLite for the first `.ragc` version.** This gives users one file and gives the project freedom to define its knowledge schema, evidence model, query contract, and versioning while relying on an existing storage engine. Represent the graph with typed relationship tables and indexes. Use a full-text index for entity discovery and passage fallback. The database holds the graph, while the RAGC reader enforces permissions and controls what leaves the file. Anyone with direct access to a portable artifact can potentially read the contents. Distribute only approved snapshots or keep the file behind an authenticated backend. [SQLite application file format](https://www.sqlite.org/appfileformat.html) · [SQLite full-text search](https://www.sqlite.org/fts5.html)

A custom graph engine is feasible. Its advantages would have to come from measured bottlenecks, such as repeated deep traversals or a smaller memory-mapped representation for read-heavy deployments. It adds work on compatibility, corruption handling, update and rollback semantics, concurrency, diagnostics, and bindings. First profile SQLite with realistic graphs. If storage dominates a production target after indexing and query improvements, test an interchangeable read-only adjacency index with the same logical schema and contract. Keep it only if the operational gain justifies maintaining it.

I ran a small in-memory SQLite check with synthetic dependency and ownership facts. All six assertions passed, including a two-step join with citations, version changes, conflicting owners, access scope, expiry, and missing evidence. The check used facts supplied by hand. It demonstrates that the scoped join fits a conventional database. It provides no evidence yet about document compilation, free-text understanding, or production performance.

## The experiment that decides whether to build it

Pick one workflow with genuine cross-document reasoning, such as service dependency and exception review. Use public searchable PDFs plus companion text and tables. Add a controlled synthetic set with version changes, synonyms, contradictory sources, restricted evidence, deliberate gaps, and scanned or unusually laid-out pages. Freeze questions and source-level labels before tuning. Keep entire document families or versions for evaluation and ask independently worded natural questions where feasible. Measure extraction separately from query planning and answer rendering.

1. **Prove a vertical slice.** Build a single SQLite-backed snapshot from a PDF, a text file, and a CSV. Open the same artifact through the Rust CLI and Python. Demonstrate a two-hop answer with a page citation, a changed source, a conflict, and an unanswerable question. Verify that restricted evidence never appears in results or model input and that failed builds cannot replace the active snapshot.
2. **Compare whole systems.** Give a strong passage RAG baseline the same sources, permissions, and answer rubric, with hybrid search, reranking, and explicit withholding. Add direct long-context prompting where it fits and SQL with templates on authoritative structured facts. Compare the compiled route alone, with a model planner, and with optional passage fallback. Use the same generator for generative arms and record how often fallback is needed.
3. **Test what created the gain.** Rerun with manually verified facts to isolate compile errors and with typed requests to isolate planning errors. Compare graph traversal against indexed joins. Attribute misses to source coverage, extraction, resolution, planning, execution, or rendering. Include failures and ambiguous results in the report.
4. **Make the decision before packaging.** Record correct cited answers, wrong answers among answered requests, correct withholds, citation coverage, permission failures, clarification turns, build and refresh time, and cold and warm p95. Include human review, OCR, model-assisted compilation, and fallback in cost per correct answer. Agree on thresholds before grading. If strong RAG has equal or better correctness, evidence, and operating cost, use it for that workflow. If indexed SQL is enough, keep the compiled artifact and skip the custom engine. A single unauthorized disclosure fails the access test.

## What could reach production

A realistic production scope is an approved, read-only workflow where the vocabulary, source authority, and expected operations are known. Compile in an isolated worker with document and resource limits. Validate and publish immutable versions, scope every query through authenticated callers, and keep old snapshots available for rollback under the same access rules. Use bounded queues, quotas, deadlines, and a warm reader. Test refresh, revocation, malformed artifacts, and load through the actual service. Run in shadow mode against an existing workflow before showing answers to customers.

The biggest improvement RAGC needs is reliable, source-aware fact compilation. A faster file format cannot recover facts from a scan with bad OCR, resolve a contradictory policy by itself, or make a question answerable when an exception was never documented. The first milestone is a **citable and updateable `.ragc` snapshot that can prove a two-document answer and visibly withhold when its evidence is insufficient**.
