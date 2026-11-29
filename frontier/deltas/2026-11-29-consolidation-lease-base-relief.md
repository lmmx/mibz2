claim: consolidation-lease-base-relief
by: claude-code
outcome: partial
evidence: frontier/tools/frontier.py take_review; tests/test_frontier.py::test_take_review_recovers_finished_consolidation_lease (fails without the fix, passes with it; full file 112 passed)

**What was asked:** take one; release-0-5-20's readback was held, so I took the CODE RED remedy brief projected for PR #1540.
**What I found:** that remedy could not be acquired. `take-review pulsed-flux --pr 1540 --head de42ebd1…` refused with "PR head does not descend from the reserved work base", and `claim pulsed-flux` refused with "already has a pending PR; integrate it with take-review". The hold on `pulsed-flux` is the released `--consolidate` lease that admitted the claim: its `base` (aa32a836) is master at the admission decision, it owns no paths and reserves no work, and #1540's head, 68 commits older, cannot descend from it. Every PR admitted this way after it was opened hits the same deadlock.
**What changed:** `take_review` treats a released or expired consolidation lease, for an implementation (non-admission) PR, as no work reservation. The PR is recovered like never-reserved work: its merge base, unattested producer and provenance, and a CAS on the existing hold tip. A live consolidation lease still blocks, an ordinary released work lease keeps its base check, and the admission-shaped path is untouched. New claim card `consolidation-lease-base-relief` (P1).
**What's next:** this loosens an acquisition refusal, so it needs one independent review before merging (CLAUDE.md, acquisition enforcement); the claim is at `review` on its PR. After it merges, `take-review pulsed-flux --pr 1540 --head de42ebd1…` works, and the taker follows pulsed-flux's consolidation note (carry the pulse half into its own PR, then close #1540). #1540's own `check` failure (claim/review-pointer mismatch) is that note's business, not this fix's.
**Caveats:** not run against live origin for #1540; the hermetic sandbox reproduces the exact refusal.
**Incidents:** none
**Utility:** 3 | removes a deadlock that kept the swarm's only CODE RED remedy unacquirable.
