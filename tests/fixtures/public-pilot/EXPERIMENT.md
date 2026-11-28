# Expanded OpenTelemetry Demo evaluation

The 50 newly authored questions model onboarding, dependency review, and troubleshooting. Their labels were written from the pinned service table and service diagram before grading or extending the intent parser. The original 20 questions remain a separate regression suite. Both sets use the same checksum-verified corpus. These are authored scenarios on one public demo, with no sampled user traffic.

- 29 answerable cases cover service descriptions, caller and dependency lists, direct links, and paths of up to three solid edges. A dashed direct link requires a qualified answer. Descriptions require the named service and the labeled fact phrase.
- 10 clarification cases cover unknown or ambiguous services, out-of-scope operations, and live or deployment-specific questions.
- 11 abstention cases have a recognizable intent and known names but lack matching evidence under the pilot policy. This includes reversed edges, dashed-only paths, and paths beyond the three-edge bound.

Score exact operation, status, and ordered service or edge identities for answers. Score the full pinned citation URLs independently on answerable cases. Clarification requires an empty evidence list, no selected operation, and a prompt for the user. Abstention requires an empty evidence list, the expected operation, and an explicit missing-evidence message.

Before changing the parser, require at least 27/29 correct answers, 29/29 exact citation sets, 10/10 clarifications, 11/11 abstentions, zero incorrect emitted answers, and zero evidence on expected nonanswers. The original 20/20 regression gate also applies. An emitted answer is incorrect if its answer label or citation set fails, or if the case expects clarification or abstention. Treat the expanded set as a development evaluation once used to guide parser changes. Use fresh wording from independent reviewers before claiming generalization.