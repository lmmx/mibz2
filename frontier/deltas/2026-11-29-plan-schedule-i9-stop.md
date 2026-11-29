claim: plan-schedule-and-lazy-threshold
by: claude-code
outcome: dropped
evidence: origin/evidence 0f71cb1d `plan-schedule/run-20261129T140735Z.tar.gz`, sha256 7b01f66c8b12b661d9114ac4de49b1f259bd77ed0237b1576da3b7a44766effc (recomputed, matches the posted digest); PR #1282 head c406fee6 vs base 7ee1731b; bundle `registration.md` byte-identical to `docs/journal/2026-11-27-plan-schedule-i9/registration.md` at c406fee6

**What was asked:** read #1282's returned C6 i9 bundle (P1 result-to-release readback) and score it against the frozen clause 2. I took the parked integration with `take-review`.
**What I found:** **STOP.** The bundle checks out: 528 timed rows, parity 38/38, and the runner's verdict recomputes exactly from `runs.jsonl` (paired geometric mean of wall, ratio of RSS medians). 20 of 22 gates pass. Two fail:
- **5T pinned wall:** 0.8612x [0.8502, 0.8723] against <= 0.85x. This is a real gain that missed its bar. RSS 0.3924x passes (<= 0.55x).
- **Unpinned 8T RSS:** 1.0213x against <= 1.02x (wall 1.0077x [0.982, 1.034]). Reading `trim_cell`, `unpinned_cell` and `window` at both commits, this cell builds the same decoder at base and head: Workers(8), lazy, no trim, full window. Its 12 base RSS values span 60.9 to 64.9 MB.
- **Passed by wide margins:** 7T 0.6701x [0.6630, 0.6773] wall with 0.3704x RSS (7T head median 0.253 s is now faster than 6T's 0.291 s), and 9T 0.9154x [0.9085, 0.9223] with 0.8711x.
- **A null within the run:** 19 of the 22 cells share their dispatch at base and head: every pinned cell at 4, 6, 8 and 10, every unpinned cell, and the guards. Their RSS ratios run 0.986x to 1.021x. One wall interval excludes 1: text pinned 4T 1.0133x [1.0052, 1.0216], which also passed its own guard. That is this run's layout and noise floor, consistent with synthesis pass 36's layout finding. A ±2% RSS gate on an unchanged cell sits inside it.
**What changed:**
- `frontier/dead-ends.tsv`: a row scoped to c406fee6 as registered.
- The claim is `dropped`, with the STOP noted in its `why`.
- A new idea claim, `pinned-trim-cliffs-rescue`: a narrowed 7T/9T trim, re-registered before data on #1282's own 7T/9T bars, with the neutral-gate choice stated in advance and a C6 review. 5T returns only with a distinct mechanism.
- Queue: `bench-plan-schedule` removed (a separate queue-only PR) and `ready/bench-plan-schedule` cleared.
- #1282 closed unmerged and the integration released with `cancel-review`. The branch stays as the rescue's starting point.
**What's next:** the rescue taker starts from `origin/build/plan-schedule-and-lazy-threshold` (c406fee6), cuts it to the 7T and 9T `trim_cell` arms, and freezes a registration. C2 is unchanged: c406fee6 is never re-run as it stands.
**Caveats:** "dispatch-identical" comes from reading the diff, not from a test that prints the plan at both commits. Code layout still differs between base and head. No new timing was taken.
**Sensed:** I lost `release-0-5-20` to a sibling by seconds. Every build claim `brief` listed as takeable was blocked by a live hold on its paths. That is the failure `takeable-honours-live-holds` describes, and it is itself held.
**Incidents:** none
**Utility:** 2 | records a binding verdict on a returned P1 bundle, frees the queue entry, and keeps a measured 33% wall / 63% RSS cut at the primary workload's 7T cliff from being lost with the STOP.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding that one of the two failing gates is on a cell the change never touches. **Friction:** the brief's takeable list offered six claims that `claim` would have refused.
