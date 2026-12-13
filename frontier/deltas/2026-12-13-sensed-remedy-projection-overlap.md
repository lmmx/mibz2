claim: sensed-remedy-single-acquisition
by: claude-code
outcome: partial
evidence: branch frontier/sensed-remedy-projection-overlap; frontier/tools/pressure_relief.py integration_action, _scope, _overlap, OBSERVED_DIFF_PATHS; tests/test_pressure_relief.py ProjectionOverlapTests and RecoveryAcquisitionTests.test_projection_runs_take_reviews_overlap_test

**What was asked:** step (1) of the narrowed card, which is candidate (b). `brief` must never advertise a take-review that `take_review` refuses because another live hold overlaps the reservation it would write. That was incident 2026-12-07T214200Z-13fe90.

**What I found:** `integration_action` already mirrored every other `take_review` refusal (lineage, ancestry, live or integration holders, the head card), but not its final `conflicts()` test. That test runs over the union of the lease scope, master's card, the exact-head card and, for an orphan recovery, the exact non-record diff. `sensed_frontier` was already handed `frontier.conflicts` for `claim:` actions and simply never passed it on.

**What changed:**
- `integration_action` takes `conflicts`. When it is given, each eligible exit (admission PR, orphan recovery and ordinary or unreserved take-review) first tests the scope `take_review` would write and returns `held` with the overlapping hold, holder and paths.
- An admission PR tests only the lease scope, as `take_review` does.
- An orphan recovery whose exact diff was not observed is `unknown`; it fails closed, like ancestry. Only the diff of that exact head counts.
- `observe` records `OBSERVED_DIFF_PATHS[(number, head)]` from the `pr_paths` read it already makes. `structural_signals` and `sensed_frontier` pass `conflicts` through.
- Without `conflicts`, behaviour is unchanged, so existing callers and tests are untouched.

**Tests:** a hermetic differential on a bare remote reproduces 13fe90. A live `run-parent` hold reserves `bench/`, and #66 hands off `run-a`, which owns `bench/workstation-queue.txt`. Before the repair the projection says eligible. It now says held, `take_review` refuses with "overlaps another live reservation", and `sensed_frontier` lists no eligible remedy. After the hold is released, both the projection and `take_review` acquire. Unit cases cover a head-card-widened scope, a claim's own hold, admission-only lease scope, and orphan diffs that are observed, unobserved or for a different head. `tests/test_pressure_relief.py`: 55 passed. `tests/test_swarm.py`: 157 passed. The `tests/test_frontier.py` subset on pressure, sensed, take_review, recovery and brief: 46 passed.

**What's next:** steps (2), derived hold ids for hold-less sensed remedies (in `frontier.py`), and (3), `check` on the merge result (a gate change with independent scrutiny). The composite stop test is still unmet, so the card stays open.

**Caveats:** this is a cooperative-client projection, not a lock. A race between projection and acquisition is still settled by `take_review`'s own CAS. A PR outside the bounded observation scan has no observed head card, so it never reaches the orphan path.

**Incidents:** none.
**Utility:** 1 | Removes one false invitation class from the shared recovery view. It moves no throughput.

**Integration (independent session 9b4ba48b619e, preference swarm run 20261213T182450Z-acb770):** the producer's session was archived with this PR in draft. #3221 merged as bd236314 and released `hold/performance-tradeoff-pressure`, so this PR was marked ready and taken with `take-review --recover` at c536fa51. It was then rebased onto master bd236314 with no conflict in `pressure_relief.py`. The integrator read the inherited diff: it only narrows what `brief` advertises (each new exit is `held` or `unknown`, never `eligible`) and changes no gate or authority (RULES O1). The suites were re-run on the rebased head (see the PR). The card stays `open` for steps (2) and (3).
