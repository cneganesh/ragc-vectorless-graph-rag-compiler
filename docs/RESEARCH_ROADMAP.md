# RAGC Research Roadmap

RAGC investigates how often enterprise questions can be answered from checkable records without paying for generation. Start with read-only service ownership and dependencies. Advance when measured evidence supports the next phase.

| Phase | Status | Deliverable and decision |
| --- | --- | --- |
| 0. Establish a baseline | Verified on Linux | Commit 6cda138 reported 65 tests passing. Office tests did not exercise parsing. |
| 1. Answer service catalog questions | Verified on Linux | A synthetic demo returns owners, inbound dependencies, conflicting claims, and an explicit unverified result. Every returned claim cites its CSV file and record line. [Passing CI run for 852aba4](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46062213700). |
| 2. Test changes and access | Planned | Add versioned snapshots, removal and freshness cases, and caller-specific filtering before claims are assembled. Test that access and freshness restrictions hold for claims and citations. |
| 3. Measure retrieval and routing | Planned | Build independently labeled held-out cases from realistic synthetic sources. Compare SQLite, BM25, embedding retrieval, and graph traversal. Test a simple evidence rule that chooses local answers, clarification, or a model fallback. |
| 4. Pilot one enterprise workflow | Conditional | Use approved sources, review disagreements with domain owners, and run in shadow mode first. Consider integration onboarding after ownership and dependency answers meet the agreed quality, latency, and cost targets. |

## Run the first demonstration

Open GitHub Actions, select **RAGC tests**, and open the service catalog demonstration step. It prints the answers and validates them against the synthetic fixtures. Pushes to main start the Linux check automatically. The run summary shows the demonstration output.

Locally, the equivalent check is `cargo test --test catalog_test -- --nocapture`. For a direct query, run:

```text
cargo run -- catalog --source tests/fixtures/catalog/services.csv --source tests/fixtures/catalog/runbook.csv owner Billing
```

The prototype uses explicit facts and exact service references. Treat each input file as a snapshot. The catalog returns JSON with a status and cited claims. An unverified relationship means that the loaded records did not establish it. A verified list reflects the records supplied to that run.

## Phase 1 catalog accuracy

Linux CI on e6949a6 passed the full test suite. The accuracy step matched 32 of 32 questions for each controlled format and seven of seven manually labeled questions on public YAML. [Verified run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46063530300).

The benchmark exercises CSV fact rows and Backstage YAML and JSON descriptors. Use canonical Backstage references such as `component:default/artist-lookup` for descriptor queries. YAML citations give a one-based document number. JSON citations give a one-based object position. CSV citations give a line number.

- Controlled scale suite. Eight files per format, 4,096 services and 8,192 facts per format. It checks 32 exact answers per format and the file and position for every returned citation.
- Public-source suite. Nineteen pinned descriptors from Backstage and its demo deployment, with seven manually checked questions covering ownership, dependency direction, unsupported claims, and citations in multi-document YAML.
- Reproduction. Run `cargo test --test catalog_accuracy_test -- --nocapture` and `python scripts/catalog_corpus.py --binary target/debug/ragc` after a build on Linux. Run the downloader with `--archives` to retain the full pinned upstream repositories under ignored `target/research-corpora`. CI downloads only the descriptors used by the evaluation. The retained full archives contain 12,658 and 122 files respectively (204,222,821 and 2,784,813 compressed bytes).

These measurements cover explicitly declared catalog facts. The research still needs independently labeled examples for ambiguous names, unstructured runbooks, source freshness, and caller access.

## Research measurements

Record corpus and source versions, baseline and model versions, configuration, test split, and commands with each report. Compare exact answer correctness, citation support, coverage, wrong-answer rate among answered requests, cold and warm p50/p95 latency, and cost per correct answer. Charge ingestion, refresh, and fallback usage to the evaluated workload. Use the same generator and rubric on arms that require generation. Establish thresholds with pilot owners before grading results. If a simple baseline meets the goal, use its implementation and keep investigating where source evidence changes the routing decision.

## Resume work

Start with this roadmap and `AGENTS.md`. Verify GitHub Actions on the latest commit. Update the status in this table with the commit, run link, outcome, and unresolved failures. A regression test covers a withdrawn dependency when the CSV is reread. Phase 2 begins by adding explicit version and freshness data, then enforcing caller access before building answers. Keep synthetic data in the repository.
