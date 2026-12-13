claim: take-review-terminal-successor-pr
by: claude-code
outcome: partial
evidence: PR #3220; bd8834871ab18963e846a2318231092d188a659d (pinned implementation, cherry-picked unchanged onto master 7171cff1); tests/test_frontier.py, tests/test_pressure_relief.py, tests/test_swarm.py

**What was asked:** finish the frozen stop test's remaining cases (2) closed-unmerged terminal and (4) a recorded merge SHA not on origin/master, in `take-review` and the pressure-relief projection.
**What I found:** the admission blocker named in the card has gone: `hold/bootstrap-recovery-admission` is released, and `regulate` listed this card as an eligible admission. The pinned commit bd883487 cherry-picks cleanly onto master 7171cff1 (no conflict in frontier.py, pressure_relief.py or either test file), and no other caller of the replaced `_pr_verified_merged` exists. 468 tests and 32 subtests pass across test_frontier, test_pressure_relief and test_swarm.
**What changed:** `frontier.py` `_terminal_other_pr` now returns `(pr, terminal)` and accepts `closed-unmerged`; `_terminal_verified` replaces `_pr_verified_merged`, requiring closed-unmerged to read unmerged, and a merge to read merged with its recorded SHA an ancestor of origin/master (unreadable fails closed). `pressure_relief.py` mirrors this with `pr_terminal` and `OBSERVED_TERMINAL_PRS`: True, False when contradicted, None (unknown, never advertised) when history is shallow or the SHA is missing. Claim marked `review`.
**What's next:** this is a gate change: an independent exact-head review of the PR before merge, then an ordinary integration. The `done_when` clause about #2720 is discharged (the card's 8 December consolidation): no live victim, so the merge with that review completes the card.
**Caveats:** cases (2) and (4) have no observed live victim; the evidence is the hermetic fixtures only. Live leases, parked leases and non-terminal releases keep their existing refusals.
**Incidents:** none
**Utility:** 1 | closes a fail-open-by-omission gap in follow-up PR recovery; no current CODE RED row depends on it.
