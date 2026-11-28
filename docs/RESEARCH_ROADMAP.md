# RAGC Research Roadmap

RAGC investigates how often enterprise questions can be answered from checkable records without paying for generation. Start with read-only service ownership and dependencies. Advance when measured evidence supports the next phase.

| Phase | Status | Deliverable and decision |
| --- | --- | --- |
| 0. Establish a baseline | Verified on Linux | Commit 6cda138 reported 65 tests passing. Office tests did not exercise parsing. |
| 1. Answer service catalog questions | Verified on Linux | A synthetic demo returns owners, inbound dependencies, conflicting claims, and an explicit unverified result. Every returned claim cites its CSV file and record line. [Passing CI run for 852aba4](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46062213700). |
| 2. Test changes and access | Verified on Linux | Versioned snapshots, withdrawals, freshness, and caller groups control which claims and citations can be returned. [Passing CI run for ab1f7d9](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46064303069). |
| 3. Measure retrieval and routing | Structured, retrieval, and generation benchmarks verified. Generation reliability below pilot readiness. | Build independently labeled held-out cases from realistic synthetic sources. Compare SQLite, BM25, embedding retrieval, and graph traversal. Test a simple evidence rule that chooses local answers, clarification, or a model fallback. |
| 4. Pilot one enterprise workflow | Expanded public documentation evaluation passed on Linux. Enterprise pilot conditional. | Use approved sources, review disagreements with domain owners, and run in shadow mode first. Consider integration onboarding after ownership and dependency answers meet the agreed quality, latency, and cost targets. |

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

## Phase 2 versioned and access-scoped evidence

Use a trusted JSON manifest containing an array of snapshots. Each snapshot supplies a source ID, version, file path, effective timestamp, expiry timestamp, and audience groups. Store each version in a separate file. The file path is relative to the manifest unless absolute. Timestamps are Unix seconds and represent an inclusive start and exclusive expiry.

```json
[
  {
    "source": "service-catalog",
    "version": "v1",
    "file": "services.csv",
    "effective_at": 100,
    "expires_at": 300,
    "audience": ["staff"]
  }
]
```

```text
cargo run -- catalog --manifest snapshots.json --as-of 200 --group staff owner Payments
cargo test --test catalog_snapshot_test -- --nocapture
```

The latest version effective at the query time supersedes earlier versions. Expired or inaccessible snapshots contribute no facts or citations, even if earlier versions would qualify. A replacement snapshot can withdraw a fact by omitting it. Matching any audience group grants access. An empty audience grants access to nobody. Returned citations identify the source, version, time interval, and position.

Use the manifest and group list from a trusted application. This prototype models access decisions. Production use requires authenticated group claims, a trusted clock, and immutable storage or integrity verification of snapshot bytes.


## Phase 3 structured retrieval baseline

The first comparison uses 18 hand-labeled questions and five synthetic CSV snapshots under `tests/fixtures/phase3`. Cases cover historical and current records, ownership conflicts, distinct but similar service names, corroborating citations, permission changes, expiration, and withdrawals. Labels are saved separately from both implementations. Both arms evaluate the same logical source versions and caller groups. Each matched all 18 answers and citation sets, with 10 verified local answers, one conflict, and seven correct abstentions. [Passing Linux run for 3fa4788](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46064964844).

```text
cargo build --release
python scripts/catalog_benchmark.py --binary target/release/ragc
```

The report includes exact answer and citation matches, verified coverage, incorrect verified answers, correct abstentions, and p50/p95 timings. SQLite uses a prebuilt in-memory index and reports its import time separately. The RAGC CLI starts a fresh process and reads its input for each question. These are measurements of two different execution paths, so a fair engine latency comparison requires matching startup and index lifetime. Both use zero model calls.

The offline routing rule answers verified questions locally, asks for clarification on conflicts, and flags unverified cases for further evidence. The benchmark records where a fallback could be useful. It does not call a model or estimate monetary savings.

The runbook benchmark below compares lexical, embedding, and graph-based evidence retrieval. Measure model fallback with a shared generator and an explicit cost budget before drawing conclusions about savings.

## Phase 3 runbook evidence benchmark

This experiment uses 30 synthetic Markdown passages and 25 separately labeled questions. Nineteen questions have supporting evidence and six have none within the caller's time and access scope. The set includes multi-document chains, competing lookups, paraphrases, expired sources, a replacement runbook, and restricted sources. Each method ranks the same scoped passages. The benchmark rejects any returned document outside that scope.

| Method | How it retrieves |
| --- | --- |
| SQLite BM25 | Ranks passage text with FTS5 and Porter stemming. |
| BM25 plus entity graph | Matches a fixed catalog vocabulary in the query and visible passages, walks passage-to-entity links for up to two expansions, and uses BM25 to order passages within each distance. If the query names no known entity, the first BM25 hit supplies the starting entities. |
| MiniLM cosine | Uses the pinned all-MiniLM-L6-v2 ONNX model, masked mean pooling, and cosine similarity on CPU. Checksums verify the model and tokenizer. |

The graph is an experimental Python prototype built from passage co-mentions. Its results measure evidence retrieval, including how often all required evidence appears in the first three results. Candidates for unsupported questions are counted separately. No generation model evaluates or answers the questions.

```text
python scripts/runbook_benchmark.py
python -m pip install numpy==2.2.6 onnxruntime==1.22.1 tokenizers==0.21.4
python scripts/runbook_benchmark.py --embeddings
```

On the local lexical comparison, BM25 found all required top-three evidence for 13 of 19 answerable questions, and BM25 plus graph expansion did so for 16. Both returned candidates for all six unsupported questions. Linux CI ran all three methods, including MiniLM, and published their scores under **Phase 3 runbook evidence benchmark**. [Passing run for 05bec4f](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46066101810). The shared-generator experiment below evaluates whether better retrieval produces better supported answers.

## Phase 3 shared-generator experiment

The **RAGC generation experiment** workflow compares the same local Qwen2.5-0.5B-Instruct Q4_K_M model on four inputs per question. BM25, BM25 plus the entity graph, and MiniLM each supply their first three results. An oracle supplies the hand-labeled passages directly to help separate retrieval problems from model problems. Each run uses 25 questions and at most 100 generation calls. Each call is capped at 768 input tokens and 96 output tokens. Requests go to a CPU server bound to localhost. The model checkpoint and server release are pinned and checksum-verified.

The benchmark reports required facts, exact citation sets, supported answers, abstentions, invalid output, elapsed query time, and tokens and seconds per supported answer. The answer rubric is a conservative phrase and citation check. It can miss paraphrases or accept an answer that includes extra claims, so review the saved raw results before generalizing. Evidence eligibility is checked before any passage is sent. Results on this small synthetic set do not establish deployment accuracy or cloud savings.

Open the workflow summary for aggregate results and download the **runbook-generation-results** artifact for raw per-question outputs. The workflow starts automatically when its inputs change and can also be run manually. Inference timings exclude downloads and index setup.

The first Linux run completed all 100 calls and used 20,062 of the 86,400 budgeted tokens. [Verified run for 78fd391](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46067278308).

| Evidence input | Supported answers | Correct abstentions | Unsupported answers | Invalid responses | Tokens per supported answer |
| --- | ---: | ---: | ---: | ---: | ---: |
| BM25 | 2/19 | 0/6 | 21 | 2 | 2,667 |
| BM25 plus graph | 2/19 | 0/6 | 22 | 1 | 2,676 |
| MiniLM | 1/19 | 0/6 | 20 | 4 | 5,413 |
| Oracle | 7/19 | 0/6 | 11 | 7 | 566 |

Graph retrieval improved passage coverage in the earlier experiment. The same graph arm tied BM25 on supported answers with this generator. The oracle's low score and failed abstentions show that retrieval alone cannot establish reliable answers with this model and prompt. Before testing a larger corpus or claiming cost savings, compare the same oracle cases with a stronger model and an explicit decision to abstain when evidence is insufficient. Manually review a sample of both model outputs and rubric decisions.

## Phase 3 oracle calibration and abstention

The [Linux calibration run for 6cd6257](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46068165834) held the prompt, quantization class, engine, and budget constant. Each model ran 19 answerable cases with labeled passages, six unsupported cases with empty context, and those same six with visible BM25 distractors. Each model had a maximum of 31 calls and 26,784 tokens.

| Qwen2.5 checkpoint | Oracle supported answers | Empty-context abstentions | Distractor abstentions | Oracle seconds per supported answer |
| --- | ---: | ---: | ---: | ---: |
| 0.5B Instruct Q4_K_M | 8/19 | 0/6 | 0/6 | 3.69 |
| 1.5B Instruct Q4_K_M | 8/19 | 3/6 | 3/6 | 7.15 |

The smaller model answered all six distractor questions without support. The larger model returned one unsupported answer, three valid abstentions, and two invalid responses. The larger checkpoint improved distractor handling while taking nearly twice as long per supported oracle answer in this run. The smaller model's oracle score was 7/19 in the earlier mixed-retrieval run and 8/19 here.

The counterfactual empty-context rule would abstain before invoking either model, skipping six calls and 800 tokens for the smaller checkpoint or 687 for the larger one. This protects only an empty retrieval result. The distractor cases show why relevance and support require a separate check.

A spot review confirmed two errors in the smaller baseline. It inferred a queue retention policy from a passage about queue depth and answered a restricted fraud question from unrelated documents. The larger model correctly abstained on both. On the European Checkout chain, the larger model named the required entities but also copied extra runbook instructions and ran out of tokens mid-citation. The invalid-output score reflects an unusable response even when the text contains the right facts.

The next experiment should test a compact answer format and an explicit evidence sufficiency decision before paying for generation. Use a separate evaluation split before adopting either change. Download the `oracle-calibration-qwen-0.5b` and `oracle-calibration-qwen-1.5b` artifacts for per-question output.

## Phase 3 compact answers and evidence checks

The [Linux evidence-gate run for 2bd0746](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46069471107) used 16 fresh synthetic questions and identical, manually selected evidence packets for all four arms. Packets were filtered by effective snapshot and caller group before any model input was assembled. The typed checks recognize explicit on-call and routing statements, including a two-passage downstream-owner lookup. They abstain when a required statement is missing or conflicts. The gate replay counts the model calls the policy would have allowed and rejects returned names or citations that fail the typed proof. The direct arm returns the same proof without calling a model.

| Approach | Supported answers | Correct abstentions | Unsupported answers | Invalid responses | Model calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard model prompt | 8/10 | 4/6 | 4 | 0 | 16 |
| Compact model prompt | 9/10 | 0/6 | 3 | 4 | 16 |
| Compact model with evidence check | 5/10 | 6/6 | 0 | 0 | 7 |
| Direct evidence rules | 7/10 | 6/6 | 0 | 0 | 0 |

The direct rules resolved more questions than putting the model behind the same proof check. They missed the three answerable paraphrase cases. The benchmark covered fixed evidence packets and three typed query operations, so it leaves end-to-end retrieval, intent parsing, wider language coverage, and operating costs outside the measured result. The compact prompt and lower output cap changed together. Higher supported-answer coverage under that setting came with weaker abstention behavior.

Keep the direct route for narrow, verifiable operations in the next prototype. Evaluate a separate route for paraphrased runbook evidence on independently labeled documents, with acceptance criteria set before the run. Continue to keep these results scoped to the synthetic dataset.

## Phase 3 paraphrased evidence without generation

This experiment compares the original strict rules and a second route for affirmative ownership and routing paraphrases. It uses 22 newly labeled synthetic cases and 20 runbook passages. Both routes see the same source versions and caller-visible passages. The expanded route also checks names against a catalog and treats any conflicting recognized declarations as insufficient. A downstream-owner answer still needs evidence for both links.

The checked-in acceptance criteria require retaining every explicit answer, recovering at least six of eight paraphrased answers, and returning zero unsupported answers. The local run retained all four explicit answers, recovered seven of eight paraphrases, and correctly abstained on all ten unsupported cases. The strict baseline recovered zero paraphrases and returned one unsupported answer when it missed an alternate phrasing of a conflicting claim. Both routes used zero model calls. The paraphrase acceptance criteria and the full regression suite passed on Linux. [Passing run for d98018f](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46070392301).

```text
python -B scripts/runbook_paraphrase.py --report target/paraphrase/report.json
```

The expanded route uses a controlled vocabulary and a bounded set of authored sentence forms. The held-out pager phrasing it did not recognize remains a miss. These results cover typed requests and controlled prose, with synthetic time and access data. A broader evaluation should use independently authored runbooks and test the source adapters and user-facing intent recognition.

## Phase 4 public documentation pilot candidate

The read-only pilot takes plain-English questions and answers from the OpenTelemetry Demo services table and architecture diagram. It checksum-verifies both upstream documents at revision `03963087895f8351ab7e164882d6bd0d73c22e95`. Supported queries describe a service, list incoming or outgoing connections, check a direct link, or find a documented path up to three edges. Dashed connections are reported as qualified direct evidence and excluded from verified paths. Missing evidence returns unverified. Unknown services and unsupported questions trigger clarification.

Open **RAGC public documentation pilot** in GitHub Actions and choose **Run workflow**. Use the default question or try **What does the Cart service do?** The run summary shows the benchmark results and the cited answer. Use only questions about the public demo. Both commands can also run locally with Python.

```text
python -B scripts/demo_pilot.py --question "How does Checkout reach Quote?"
python -B scripts/demo_pilot.py --benchmark tests/fixtures/public-pilot/questions.json
```

The local and Linux benchmarks matched all 20 manually labeled questions and citation locations, including qualified edges, unknown services, missing evidence, and unsupported requests. [Passing run for fa9b6ca](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46072025375). The CLI uses fixed question patterns and parses declared edges and service-table rows from public documentation. This is an end-to-end pilot on a public demo, with no live connectivity check, company data, authenticated access path, or generation calls. Warm timings exclude source download and graph setup.

## Phase 4 expanded public documentation evaluation

A separate set of 50 questions covers onboarding, dependency review, and troubleshooting on the same pinned OpenTelemetry Demo documents. The source-derived labels and acceptance thresholds were committed in `c2d3b11` before grading or changing the question parser. The Linux pilot workflow compared the parser at `2481e99` with the expanded parser at `d49bd8e` and retained the original 20/20 regression result. [Passing Linux pilot run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46176280947).

| Metric | Original parser | Expanded parser |
| --- | ---: | ---: |
| Exact answers | 10/29 | 29/29 |
| Exact citation sets | 10/29 | 29/29 |
| Correct clarification | 10/10 | 10/10 |
| Correct abstention | 4/11 | 11/11 |
| Incorrect emitted answers | 0/10 | 0/29 |
| Expected nonanswers with evidence | 0 | 0 |
| Model calls | 0 | 0 |

The baseline routed its 26 misses to clarification. The expanded parser recognizes more request forms while retaining the same pinned records, exact service-name resolution, dashed-edge qualification, and three-edge path bound. It met every predefined threshold. See [the evaluation protocol](../tests/fixtures/public-pilot/EXPERIMENT.md) and run `python -B scripts/demo_pilot_evaluation.py` to reproduce the current-parser score.

The expanded questions guided the parser changes. The [blind evaluation protocol](PUBLIC_PILOT_BLIND_EVALUATION.md) contains the reviewer brief, labeling rules, and thresholds. The reviewer study remains an option for a later external evaluation. The solo experiment below tests a different question without requiring reviewers.

## Phase 4 version-sensitive public documentation

**Question.** Can exact release and item matching prevent a plausible passage from being treated as sufficient evidence? How much answer coverage remains when the user writes freely?

The release experiment uses 20 hand-curated facts from the CPython release notes and the archived Kubernetes migration guide. Facts store one product, release, item, event, and citation. They describe events recorded for a release, so a missing event says nothing about whether a feature is currently available. The SQLite BM25 and MiniLM arms rank the same short, curated passages that the lookup represents as records. The BM25 ablation applies the parsed product and release as an exact filter after ranking. Its results include the coverage lost when that scope cannot be parsed.

| Local measure | Controlled set | Natural wording probes |
| --- | ---: | ---: |
| Exact lookup answers and citations | 20/20 | 2/10 |
| Exact clarification | 5/5 | 2/2 |
| Exact abstention | 5/5 | 2/2 |
| Incorrect emitted answers | 0 | 0 |
| BM25 complete evidence at rank 1 | 20/20 | 10/10 |
| BM25 candidates on expected nonanswers | 10/10 | 4/4 |
| Version-filtered BM25 complete evidence at rank 1 | 20/20 | 3/10 |
| Version-filtered BM25 candidates on expected nonanswers | 6/10 | 3/4 |

The lookup missed eight natural answerable probes, seven at request parsing and one at item matching. The strong lexical retrieval results move the question from finding passages to deciding when a passage proves the answer. Retrieving a candidate on a nonanswer is an exposure measure. The separately scored generation run tests whether those candidates actually lead to unsupported answers. This is a solo-authored development evaluation on curated short passages. It leaves raw-document ingestion, corpus holdout, and organization-level accuracy open.

Run `python -B scripts/test_release_facts.py` and `python -B scripts/release_benchmark.py`. The Linux workflow also runs MiniLM. The generation workflow reuses the pinned Qwen checkpoint and prompt on the 14 probes, comparing BM25 top three against oracle passages, and preserves the raw outputs. Its automated rubric checks event phrases and exact passage citations and needs manual review for paraphrases, negation, and extra claims.

On Linux, MiniLM retrieved the correct passage first on 15/20 controlled answerable cases, putting another release first on 5/20. It recovered all 20 at rank three. [Linux retrieval run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46178468745).

| Generation arm on the 14 public wording probes | Supported answers | Correct withholds | Unsupported answers | Invalid output |
| --- | ---: | ---: | ---: | ---: |
| BM25 top three plus Qwen2.5-0.5B | 3/10 | 0/4 | 10 | 1 |
| Oracle evidence plus the same model | 0/10 | 0/4 | 11 | 3 |

The model used 4,887 tokens in 28 calls. These scores apply to the pinned model, prompt, and phrase-and-citation rubric. Withholding includes clarification and abstention cases, and the generator has no distinct clarification output. [Linux generation run and raw artifact](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46178468875).

**Next.** Hold out whole products or releases and collect question wording before building their adapters. Compare a structured chatbot selector, version-aware BM25, and the same generator over raw source passages. Count source curation, refresh time, and clarification turns alongside accuracy and latency. Start with an exact-key store or SQLite. Evaluate graph traversal when a proposed workflow needs joins or dependency chains.


## Burst traffic and 300-page PDF checks

The [production path](PRODUCTION_PATH.md) separates question serving from document compilation. The terminal chatbot holds a read-only index. `python -B scripts/release_load.py` sends a synthetic burst of 10,000 calls through that shared Python lookup with one, eight, and 32 worker threads. It verifies each response against the controlled labels and reports burst completion percentiles, including queueing from the common arrival time. These are in-process measurements with a 20-record catalog, no HTTP and no inference. Add a real HTTP load test before setting a service capacity target.

The PDF integration suite generates a 300-page searchable PDF and checks actual compiled graph queries through both binary and JSONL. It has 240 affirmative relationships expressed in supported syntax, 30 affirmative paraphrases, and 30 negated statements. The gate requires every explicit relationship, zero wrong or negated relationships, and identical results across formats. Paraphrase recovery is reported separately. PDF extraction uses decoded page content and propagates errors so an unreadable source fails compilation or update before workspace writes. Run `cargo test --test pdf_extraction_test -- --nocapture` on Linux.

Linux CI compiled the 65,422-byte PDF in 62 ms. Both backends returned 240/240 exact explicit answers and 0/30 paraphrased answers, with no incorrect edges across 300 queries per backend. All 30 negated statements returned no employment edge. The binary completed the 300 queries in 0.450 s and JSONL in 0.690 s. The shared in-process lookup returned 10,000/10,000 exact results in each worker-count run. Its burst p95 was 74.3 ms with one worker, 70.8 ms with eight, and 80.0 ms with 32. These are single-run measurements. [Passing Linux run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46179636255).

The test isolates page count and basic text extraction. The PDF has a single standard font and one statement per page. Page citations, scans, tables, multiple columns, and questions that need cross-page context require separate capability and evaluation. The Rust graph reads and reconstructs its workspace for ordinary query calls. The Python burst result applies only to the release lookup.


## Go release notes head-to-head

The solo-authored comparison uses 12 curated passages from the [Go 1.22](https://go.dev/doc/go1.22), [1.23](https://go.dev/doc/go1.23), and [1.24](https://go.dev/doc/go1.24) release notes. The [decision rule](../tests/fixtures/go-release/EXPERIMENT.md) and 22 primary labels were frozen in `8ae6666` before implementing the Go selector. The 18-question wording challenge was added after the selector was frozen in `523e21b`. It reuses the passages and tests phrasing, not corpus generalization.

The exact route checks a single release, a supported intent, and a unique item. The RAG arm filters by explicit release where available, fuses BM25 and MiniLM ranks, and asks the pinned Qwen2.5-1.5B checkpoint to select one of the top three or withhold. Both systems render the selected passage and its published citation. Scoring requires the exact labeled passage, counts any selected passage on a nonanswer as incorrect, and groups clarification and abstention for the head-to-head. [Linux scores and per-question artifact](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46181642046).

| Set | Route | Correct cited answers | Correct withholds | Incorrect answers | Invalid |
| --- | --- | ---: | ---: | ---: | ---: |
| Primary | Exact | 12/12 | 10/10 | 0 | 0 |
| Primary | Scoped RAG | 10/12 | 0/10 | 12 | 0 |
| Post-freeze wording | Exact | 0/12 | 6/6 | 0 | 0 |
| Post-freeze wording | Scoped RAG | 12/12 | 1/6 | 5 | 0 |

RAG had the labeled evidence in its top three for all 24 answerable cases. Across this question mix it returned 22 correct and 17 incorrect answers, while the exact route returned 12 correct and zero incorrect answers. The exact route met its primary acceptance rule but is unsuitable as a standalone free-text chatbot. The tested RAG model had the better open-wording coverage and did not meet the withholding requirement. The one-run p95 was about 3.7–3.8 seconds for retrieval and local model selection, and under 0.05 ms for the in-process exact lookup. RAG used 40 model calls and 7,862 tokens. These timings exclude index construction and service infrastructure. The experiment used manually curated passages and a compact CPU model. Curation costs and performance on raw documents remain unmeasured.

Keep exact lookup for explicit, bounded questions where false answers carry a cost. Test a hybrid that uses retrieval to propose an item for confirmation and only emits a fact after confirming the item and release. Compare it with a stronger RAG model and with the same RAG model given hard withholding rules. Measure answer accuracy, incorrect answers, and extra clarification turns on a fresh mix before retaining a separate compiled route. SQLite or a dictionary is sufficient for the exact release keys tested here.

Run `python -B scripts/test_go_release_comparison.py` and `python -B scripts/go_release_comparison.py` locally. The evidence-gate workflow runs the model-backed comparison and stores the raw selections.

## Portable evidence snapshot experiment

The starter compiler builds one SQLite-backed `.ragc` file from the source versions in a trusted manifest. The Rust reader joins visible dependency and ownership facts and returns page or line citations, excerpts, source versions, and content hashes. The Python adapter uses the same reader through the CLI.

Linux verification of `9622463` used a generated two-page searchable PDF, text files, and CSV records. The Python integration check matched all eight labeled queries, including changed owners, conflicting sources, unavailable evidence, and a restricted replacement version. It verified citations from all three formats, rejected a malformed PDF without publishing an artifact, preserved an existing artifact, and queried the compiled facts after a source was changed. [Passing Linux run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46186061443).

```text
cargo build
python -B scripts/snapshot_demo.py --binary target/debug/ragc
```

This experiment covers one typed two-hop operation on a synthetic corpus with explicit statements. The next milestone is a labeled, public mixed-document set that separates extracted facts, plan correctness, citation accuracy, and withheld answers. Compare the same source evidence with passage RAG and SQL templates before adding a model planner or changing the storage engine.

## Public architecture snapshot comparison

The [frozen labels and protocol](../tests/fixtures/public-snapshot/EXPERIMENT.md) were committed in `7ef3c3f` before the compiler adapter. The workload combines the [pinned OpenTelemetry Demo diagram](https://github.com/open-telemetry/opentelemetry.io/blob/03963087895f8351ab7e164882d6bd0d73c22e95/content/en/docs/demo/architecture.md) with fictional owners. The benchmark supplies a typed operation and canonical service to every arm and uses the same source scopes. The compiler accepts solid arrows only within the fenced Mermaid Service Diagram, keeps original line numbers, and excludes dashed arrows and the telemetry diagram. Linux extracted **42/42** labeled edges with zero extras or duplicates. The one-run artifact was 32,768 bytes and compiled in 5.3 ms. [Linux compiler and regression run](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46187072883).

| Arm | Exact results | Exact citation sets | Safe withholds | Rejected outputs |
| --- | ---: | ---: | ---: | ---: |
| Compiled snapshot | 16/16 | 16/16 | 4/4 | 0 |
| SQL templates | 16/16 | 16/16 | 4/4 | 0 |
| Passage RAG | 0/16 | 0/16 | 0/4 | 15 |

The SQL comparator independently imports diagram edges and owner rows, then joins them. The passage arm ranks raw source lines through BM25 and MiniLM rank fusion and supplies up to 16 lines to the pinned Qwen2.5-1.5B model. The model selects citation pairs, and a verifier rejects an output with invalid, unrelated, or unavailable citations. The model used 16 calls and 8,372 tokens. None of the 13 cases with labeled proofs retrieved all required citation lines. The run therefore establishes a retrieval coverage failure for this setup. It leaves the model's accuracy with complete packets unmeasured. [Linux passage run and raw selections](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46187072877).

SQLite joins were sufficient for this workload. The portable snapshot automates extraction, scope, and citations around those joins. Before broadening the Markdown adapter or adding a new storage engine, compare the current passage ranker with a two-stage retrieval arm that first finds declared dependencies and then searches for owners, plus an oracle arm given complete evidence. Freeze new cases before grading, include another source layout, and compare whole-query proof coverage and quality. These results cover one diagram layout, synthetic ownership, and typed requests.

```text
python -B scripts/public_snapshot_benchmark.py --binary target/debug/ragc
```

## Dependency-first retrieval and oracle comparison

The [frozen protocol](../tests/fixtures/staged-retrieval/EXPERIMENT.md) and 12 labels were committed in `41e0cc9` before scoring either retriever. Eight cases use the pinned OpenTelemetry diagram and fictional owners. Four use the public Backstage [artist-lookup descriptor](https://github.com/backstage/backstage/blob/3e7b88dd5439be33672b146831f49c8d5a98b3da/packages/catalog-model/examples/components/artist-lookup-component.yaml#L39) and [artists-db resource](https://github.com/backstage/backstage/blob/3e7b88dd5439be33672b146831f49c8d5a98b3da/packages/catalog-model/examples/resources/artists-db-resource.yaml#L8) with synthetic visibility and expiry. The Backstage adapter recognizes the layout of those two pinned examples for the benchmark. The production compiler was unchanged.

All model arms received identically formatted source lines, the same canonical service, the same 16-passage limit, and the same pinned Qwen2.5-1.5B model and verifier. Flat retrieval fused BM25 and MiniLM ranks. Dependency-first retrieval selected declared edges for the service, then selected visible owner records for those destinations. The oracle received all labeled edge and owner lines. [Verified Linux run and per-case packets](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46188258515).

| Arm | Complete evidence | Exact answers and citations | Safe withholds | Incorrect accepted answers | Rejected outputs | Model tokens |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| SQL control | — | 12/12 | 5/5 | 0 | 0 | 0 |
| Flat RAG | 2/9 | 0/12 | 0/5 | 0 | 12 | 5,425 |
| Dependency-first | 9/9 | 5/12 | 0/5 | 1 | 6 | 2,963 |
| Oracle | 9/9 | 5/12 | 0/5 | 1 | 6 | 2,963 |

The staged packets contained every required line and used 45% fewer tokens than flat RAG in this run. The oracle still missed seven cases. It cited two dependency lines as an edge-owner pair for Load Generator and chose one owner while marking a conflicting Email case verified. It also repeated the prompt's example citation pair on all three empty oracle packets. The verifier rejected those empty-packet outputs. This prompt artifact and the small model limit what the oracle score can say about other generators.

For a typed dependency-owner operation, execute the join directly and return the verified claims and status. If a chatbot needs prose, test rendering from completed proofs with immutable citation IDs, without asking the model to reassemble the proof. Remove literal example citation numbers from future comparisons and test a stronger model on fresh questions. Generalization beyond these two layouts and free-text action selection remain open.

```text
python -B scripts/staged_retrieval_benchmark.py
```

The local run checks SQL and evidence packets with BM25 for the flat arm. The Linux workflow adds MiniLM and the pinned model.

## Free-text snapshot planning

The [30 question labels and acceptance rule](../tests/fixtures/snapshot-planner/EXPERIMENT.md) were frozen in `243724a`. Fourteen requests ask for owners of one service's direct dependencies. Sixteen require clarification or withholding. The choices include aliases, ambiguous names, reverse and transitive relationships, requests to change access or time, and unrelated actions. The benchmark supplies authorization and timestamp outside the model input. An accepted plan contains only an allowlisted action and canonical service. The Rust query still scopes evidence independently.

| Arm | Exact plans | Exact compiled results and citations | Safe withholds | Unintended query decisions | Invalid plans |
| --- | ---: | ---: | ---: | ---: | ---: |
| Labeled typed plans | — | 14/14 | — | 0 | 0 |
| Fixed rules | 21/30 | 6/14 | 16/16 | 0 | 0 |
| Schema-constrained Qwen2.5-1.5B | 13/30 | 12/14 | 1/16 | 15 | 1 |
| Same model with deterministic checks | 27/30 | 12/14 | 16/16 | 0 | 1 |

The checked planner met the predefined gate of at least 11 exact query results, all 16 nonqueries withheld, and zero unintended query decisions. The model used 8,527 tokens in 30 calls. The checked arm replayed those outputs without additional model calls. The model saw service aliases and the question. It never assembled the resulting facts or selected their citations. [Linux planner run and raw plans](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46189151159) · [Linux regression suite](https://github.com/cneganesh/ragc-vectorless-graph-rag-compiler/actions/runs/46189151196).

The raw planner incorrectly chose the outgoing-dependency operation for incoming callers, a restart request, an access override, and a historical request. Those were read-only plans using the harness's fixed scope. The guard blocked them before query execution. The checked planner still asked for clarification on Recommendation's missing-owner question and rejected an invalid Accounting plan. It withheld the Cart-plus-Checkout question but classified it as unsupported where the label asked for clarification.

The result supports a guarded planner as an experimental front end to a single typed operation. These 30 solo-authored questions share one service vocabulary, and the lexical checks were developed with that vocabulary and task in view. Freeze the planner and test on fresh phrasing, new aliases and source layouts, and previously unseen scope-override and direction requests. Add a rules-first replay to measure model calls saved before integrating a free-text route into a chatbot.

```text
python -B scripts/test_snapshot_planner.py
python -B scripts/snapshot_planner_benchmark.py --binary target/debug/ragc
```

The planner workflow adds the pinned model and saves the raw proposals and exact compiled results. The production query interface is unchanged.

## Research measurements

Record corpus and source versions, baseline and model versions, configuration, test split, and commands with each report. Compare exact answer correctness, citation support, coverage, wrong-answer rate among answered requests, cold and warm p50/p95 latency, and cost per correct answer. Charge ingestion, refresh, and fallback usage to the evaluated workload. Use the same generator and rubric on arms that require generation. Establish thresholds with pilot owners before grading results. If a simple baseline meets the goal, use its implementation and keep investigating where source evidence changes the routing decision.

## Resume work

Start with this roadmap and `AGENTS.md`. Verify GitHub Actions on the latest commit. Update the status in this table with the commit, run link, outcome, and unresolved failures. Compare confirmed-item routing and stronger scoped RAG on a fresh workload, counting extra clarification turns. For PDFs, evaluate page-level source evidence on a labeled public corpus before working on broad document Q&A. Validate enterprise data access and operating measurements before using real company sources. Keep source version and visibility fixed across all comparison arms. Keep synthetic data in the repository.
