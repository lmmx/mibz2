claim: continuation-cas-push-diagnostics
by: claude-code
outcome: partial
evidence: PR #2526 exact head 924300d1bf09ade8a2776cb8a0551b95c70bfe13 (frozen tests c9426ef7, fix 063888fe; CI green at 1877c642; the head adds a records-only delta line); incident 2026-12-06T154000Z-b48cc7.md (swarm/incidents)

**What was asked:** one consolidation decision on this idea, taken as an `admit:` action from the 15:12Z regulatory swarm.
**Decision:** retain at `idea`, with admission deferred until the open-claim count is below `max_open_claims`. The question and frozen stop test are unchanged. Master now has 13 open cards against a cap of 12. Two other admit actions used the single slot that `regulate` advertised to seven peers (incident above).
**What I found:** the defect is real and the fix is done. `GitRefStore.cas` now returns a compare-and-swap loss only for git's `[rejected] (stale info)` on the exact `wait/` ref. Hook, transport and other failures raise `ContinuationPushError` with a bounded diagnostic that has credentials removed. The fixtures were frozen first: a duplicate declare and a transition lease conflict keep their old behaviour; hook rejection, an unreachable remote and sanitisation failed on the old code and pass now (50 passed).
**What's next (exact handoff):** when open claims are below 12, (1) admit this card from `idea` to `open` through the ordinary consolidation route; (2) `frontier.py take-review continuation-cas-push-diagnostics --pr 2526 --head 924300d1bf09ade8a2776cb8a0551b95c70bfe13 --by AGENT`, or claim it ordinarily if the hold is free; (3) `verify`, run the exact-head checks, and squash-merge #2526. The PR already sets the card to `done` with `pr = 2526` and carries its delta. If master has moved under the PR's paths, rebase and re-run `tests/test_continuation.py` first.
**Caveats:** nothing about this fix is on master yet. Until #2526 merges, continuation publication still masks non-CAS push failures.
**Incidents:** persisted frontier/incidents/2026-12-06T154000Z-b48cc7.md (swarm/incidents)
**Utility:** 1 | The fix is ready, and the record shows that regulatory admit actions oversubscribe a shared cap.
**Flag:** continuation-cas-push-diagnostics | focus | a finished, green fix is waiting only on admission capacity, so admit it at the next free slot rather than a fresh idea.
