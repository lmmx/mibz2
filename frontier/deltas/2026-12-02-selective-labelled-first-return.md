claim: labelled-interval-capability
by: codex
outcome: done
evidence: research/labelled-interval-contracts/data/finite.json; research/labelled-interval-contracts/data/memory.json; ceefbad8

# Selective labelled first returns become a usable reference

- Reused the existing sparse Band/Domain/word-DAG implementation and rank adapters;
  implemented the previously missing selective first-return operation under
  `research/labelled-interval-contracts/`, with a pre-data contract at `ceefbad8`.
- Pending source intervals advance through base bands; fragments freeze on their
  first anchor return. Original coordinates, label order and induced cycles remain
  explicit. Weighted path visits cover each anchored-cycle row exactly once.
- Conformance: 125,162 exhaustive cases, 1,000 sparse seeded cases, 1,538 named
  top-three-gram marked-row consumer cases, 26 invalid rejections; zero failures.
- The adapter reproduces interval selection, marked singleton and periodic replay
  semantics; it deliberately pays dense FL/F discovery and output materialisation.
- Exactness is a capability, not a speed claim: a one-anchor 1,024-cycle still
  needs 1,024 advances and retains 1,025 DAG nodes. Python allocation observations
  include adapter construction and retained DAG/hash objects, not packed estimates.
- Evidence and hashes: research/labelled-interval-contracts/data/finite.json and
  memory.json; checker used 9.99 CPU seconds / 13,440 KiB peak RSS. The absent
  `/usr/bin/time` wrapper was replaced by stdlib resource accounting before any run.
- Next: the existing permutation-constructor-golf investigation can use this oracle
  for a packed selective candidate against the backward trie, with independently
  frozen full costs. No root code, shared catalogue, production gate or hardware
  queue changed. Integration follows the normal exact-head checks.
