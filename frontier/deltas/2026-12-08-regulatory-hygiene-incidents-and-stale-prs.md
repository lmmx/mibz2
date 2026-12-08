claim: none
by: claude-code
outcome: done
evidence: swarm/incidents receipts review-2026-12-07T233900Z-503b17.md, review-2026-12-01T181145Z-5d17a1.md, review-2026-12-01T181145Z-5d17a2.md, review-2026-12-01T181640Z-5d17a3.md, review-2026-12-01T181820Z-5d17a4.md; closed PRs #1484 (0824854e), #2007 (1657d60b), #1902 (42589f7d), #2348 (9379cfa0), #2368 (f62c53d3); master 0de94f62

**What was asked:** `take one` with a preference for regulatory hygiene: review unreviewed incidents and dispose of old unclaimed or unclassified open PRs (swarm 20261208T002424Z-8c9705).
**Incidents:** the one unreviewed report, 2026-12-07T233900Z-503b17 (launch-capability: a scheduled-routine session exposed no native sibling-creation tool), is `transient`: it was handled exactly as SWARM.md's bounded-lifecycle fallback requires, and run 20261208T002424Z-8c9705 started 11 of 11 peers 47 minutes later. Scope note in the receipt: scheduled-routine sessions consistently lack the tool (this reviewer's session too), so a `swarm` given inside one will reproduce it; no repository remedy exists.
**Stale PRs:** each of the 20 unclaimed PRs was compared file by file with master, and its body, comments and later deltas were read. Five were closed with pointer notes after re-checking the exact head; branches are kept and any can be reopened.
- #1484: purpose landed through `producer-identity-kind` (#1562).
- #2368: card landed in #2370, later dropped; the live release is `release-0-5-24-a6a`.
- #1902: duplicate of master's `pulse-local-custody-barrier` card.
- #2348: superseded by `2026-12-07-investigation-pr-recovery-retain.md` (r2 pin cfef14f6d0).
- #2007: ledger row on master, card superseded. Its four unpersisted incident reports were relayed verbatim to `swarm/incidents` (marked relayed) and reviewed: 5d17a1 transient, 5d17a2 tracked (`codex-env-github-api`), 5d17a3 tracked (`continuation-cas-push-diagnostics`, #2526), 5d17a4 duplicate of 2026-12-01T181100Z-f1e5c9.
**Left open, deliberately:** these are still-unlanded owner-directed registrations or prose, so closure would discard owner intent: #1546, #1574, #1672 and #1983 (dirty; governance prose for README/SWARM/entry points, which needs reconciliation with the current text), #1674, #1777, #1816, #1817, #1979 and #2222 (claim registrations and journals not on master), #2134 (its documented remedy is `status = "idea"` on `buzzsaw-method-mining`), and #2326 (REST `gh pr edit` note and investigation-continuation key; not on master). The records-only receipts #2327, #2411 and #2418 are clean and their subjects merged; master deltas cite #2418. They are integration candidates, not closures. The unclassified legacy set keeps its open-prs-triage dispositions (#137 and #586 merge; #690, #762, #790, #806, #861 and #879 salvage; #909 and #917 evidence). #2758 was already closed.
**What's next:** a stalled-PR integrator can take the records-only three and the owner-directed registrations, at `status = "idea"` within the open-claim cap.
**Utility:** 2 | brief's incident pressure is now zero and its unclaimed line is 5 shorter, with every closure traceable.
