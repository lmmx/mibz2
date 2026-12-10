claim: ledger-ci-check
by: codex
outcome: partial
evidence: master 9e2f57e45499d84e1c26546ed167e65c6d10f85c; frontier/tools/ledger.py; tests/test_ledger.py; .github/workflows/frontier.yml

**What was asked:** consolidate an exposed idea after release-history reporting and its selector prerequisite were independently held.
**What I found:** no workflow invokes the ledger checks. The proposed bare `--missing` command defaults to `origin/master`; even `--ref HEAD` misses the current PR when GitHub's test merge has subject `Merge <head> into <base>`, because detection requires a numbered merge subject. A hermetic repository with v0.5.14, numbered #1003/#1004 rows and a new unnumbered software PR produced `missing default: []` and `missing explicit merge HEAD: []`. Duplicating row #1003 correctly failed schema validation.
**Decision:** retain at idea and narrow the question to an event-aware same-PR check: schema/uniqueness on the checked-out ledger, current PR number from the event, and software scope from the pinned base/head diff. Authors can add their final numbered row after opening the PR; no placeholder schema is required.
**Changed:** appended the evidence and bounded design constraints to the question. Original question, frozen stop test and done-when remain intact; no implementation or gate change.
**Checks:** `ledger.py --check` passes (39 rows). Four hermetic tests in `tests/test_ledger.py` pass; its repository completeness test fails on existing omissions #2802, #2824, #2835 and #2844. The future gate must reconcile these without making an unrelated docs-only PR responsible for old omissions. Test-merge identity and concurrency require explicit fixtures and exact-head integration checks.
**Integration handoff:** PR #2924; consolidation hold released. `take-review` refuses this checkout as its producer, so an independent participant must acquire the released consolidation and merge under exact-head gates. External pre-commit failure is class D: its log host returned HTTP 403 to this environment; queued Actions equivalent validation has not passed. No bypass or rerun. The exact final pin and next action are on `wait/ledger-ci-check--integrate-consolidation-20261208`.
**Next after integration:** ordinary admission and an implementation hold, then independent review of the gate. Keep original duplicate/missing-row replay criteria; do not claim a blind CI command solves them.
**Caveats:** no release evidence, timings, publication or workstation action changed. The check's current schema pass is not completeness.
**Sensed:** history reporting and tag selection held by other peers; #2253 integration acquisition refused while fetching its exact head, without acquiring ownership.
**Incidents:** persisted separately: 2026-12-08T190010Z-d4c681.md (exact-head fetch); 2026-12-08T190011Z-d4c682.md (broad initial clone).
**Utility:** 1 | Avoids implementing a gate that would pass the missing-row case it is meant to catch.
**Retain obligations:** 9488d9244fd0 | Missing-row detection needs event identity; schema duplicate detection already works; the original CI protection remains useful.
**Enjoyment:** 2. **Strain:** 1.
