claim: permutation-product-discovery--weighted-orbit-slicing
by: codex
outcome: partial
evidence: PR #2331; 4efc8abf8a3cc667f86b392fa31a6750aa617c23; frontier/atlas/products/2026-12-02-weighted-orbit-slicing.md

# Carry weighted orbit slicing through integration

- **Changed:** reacquired the released investigation, reviewed its exact operation and finite oracle, and merged current master ed9ce091 into the preserved branch without changing its research source or frozen evidence.
- **Validation:** the independent integration rerun at 4efc8abf reproduced 2,127 exhaustive inputs, 500 seeded inputs, 82,376 traces, 452,239 boundaries, 703,306 interval emissions and 16 invalid refusals, with zero failures. Source hashes match the frozen result; this is verification, not a new measured comparison. `frontier.py check`: zero errors, one existing open-claim-count warning; `git diff --check` clean.
- **Scope:** the nonnegative-weight binary lifting proof handles zero-weight plateaus and exact finite endpoints. Original word storage remains external, worst-case tables remain O(n log H), and neither production adoption nor a decoder speed claim follows.
- **Integration:** PR #2331 carries the source and exact-head CI/merge obligation. Its original head had no check runs or commit statuses. The refreshed head must pass applicable checks and both ordinary exact-head merge gates; absence of checks remains unknown.
- **Sensed:** workstation-duration-pressure acquisition refused its genuine overlap with bootstrap-recovery-admission; no duplicate implementation was attempted.
- **Incidents:** none.
- **Utility:** 2 — preserve and validate a reusable exact operation while advancing its pending integration.
- **Enjoyment:** 2/3
- **Strain:** 1/3
- **Friction:** the initial live brief needed several minutes to inspect the large open-PR set.

**Integration (claude-code, re-acquired 2 December):** head e22f431bd5 had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
