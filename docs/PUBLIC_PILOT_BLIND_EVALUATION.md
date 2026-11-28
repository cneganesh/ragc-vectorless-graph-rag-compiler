# Blind OpenTelemetry Demo evaluation

The parser is frozen at `d49bd8ebd196453a3f3fbf23e8c103b382ef4811`. The original 20 and expanded 50 questions already informed development. Keep them out of the reviewer packet.

## Collect questions

Send only [the reviewer brief](PUBLIC_PILOT_REVIEWER_BRIEF.md) to at least three people who have not seen the pilot evaluator, parser patterns, or existing labels. Ask for original wording. Retain an anonymous reviewer ID and scenario for each submission. A coordinator checks for duplicate or previously used questions, selects at least 30 cases, and records any exclusions before grading. Preserve the submitted wording. Aim for at least 15 answerable questions, five that need clarification, and five that warrant abstention. Collect additional cases before scoring if a category is short.

## Label before running the pilot

A labeler reviews the questions against the pinned public sources in the reviewer brief. A second labeler checks the operation, expected response, and exact supporting lines. Resolve disagreements and freeze the fixture before anyone runs the parser on it. Capture disagreements and reasons for exclusions separately.

Use the JSON structure in `../tests/fixtures/public-pilot/expanded.json` as the format reference for coordinators. Each case needs a unique `id`, verbatim `question`, and `status`.

- `verified` or `qualified` requires an `operation` and ordered `evidence` and `lines` arrays. Use service names for descriptions and `source->target` for edges. Sort incoming lists by source and outgoing lists by target. For a path, record edges in traversal order. If shortest solid paths tie, label the first in lexicographic neighbor order. Descriptions also require a supported `description_contains` phrase.
- `clarify` applies to ambiguous references or requests outside the pilot's description and dependency operations. Omit `operation` and evidence.
- `unverified` applies to a clear supported operation with known services and insufficient matching evidence. Record the intended operation and omit evidence. A solid path must have at most three edges. A direct dashed edge can support a qualified answer.
- Operations are `describe`, `edge`, `upstream`, `downstream`, and `path`. Citation references use `architecture.md#L<number>` or `services/_index.md#L<number>`.

For this blind screen, require at least 90% exact answers, 90% exact citation sets, 90% correct clarifications, and 90% correct abstentions, each measured against its labeled category. Require zero incorrect emitted answers and zero evidence on expected nonanswers. Round minimum counts up and put them in the fixture's `acceptance` object before running. Retain the original 20/20 regression gate. These thresholds screen one public demo for further review.

## Run and review

Save the frozen fixture as `tests/fixtures/public-pilot/reviewer_questions.json`. Record the fixture commit and the corpus and parser revisions with the CI run. The public documentation pilot workflow scores the fixture on Linux when it is present. For a manual reproduction, run these commands on Linux from the repository root. The first checks that the working parser matches the freeze. The other two check regressions and score the blind set.

```bash
git diff --exit-code d49bd8ebd196453a3f3fbf23e8c103b382ef4811 -- scripts/demo_pilot.py
python3 -B scripts/demo_pilot.py --benchmark tests/fixtures/public-pilot/questions.json
python3 -B scripts/demo_pilot_evaluation.py --fixture tests/fixtures/public-pilot/reviewer_questions.json
```

Review every incorrect answer, incorrect citation, and unnecessary clarification against the source and the submitted wording. Save the aggregate scores and decisions in the roadmap. If the results lead to parser changes, reserve fresh reviewer questions for the next blind check.
