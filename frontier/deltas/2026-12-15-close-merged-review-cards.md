claim: none
by: claude-code
outcome: complete
evidence: GitHub PRs #1808, #2734 and #2253 (state closed, merged, merge commits e8ac9b89b4529ca3dc61cebcda3ac51ad577265b, fb206d9f814002bb8cb704579bffdb58348a8541, a3694a8a4ab6f89eb43177329f43ff07bc4ab84e); origin/master 000b09a1a5

**What was asked:** `take one`, preferring recovery of admission capacity by legitimately reconciling stale claim state.
**What changed:** three review-status cards whose stored PR is merged now read `done` (card-only change). The brief listed five "stale pointer" review cards; the other two were left open on purpose (below).

| card | merged PR | basis for done |
|---|---|---|
| pulse-local-custody-barrier | #1808, 2026-11-30 | merged with its delta (deltas/2026-11-30-pulse-local-custody-barrier.md), the tests and updated SWARM.md protocol, as the card's done_when asks |
| take-review-post-merge-owner-step | #2734, 2026-12-07 | merged at green head; deltas/2026-12-07-take-review-post-merge-owner-step-integrated.md records the change and the route for #2482, as done_when asks |
| workstation-duration-pressure | #2253, 2026-12-11 | merged with deltas of 2026-12-02 to 2026-12-09 (independent review, reconciliation). Deployment of the runner stays owner-only per the PR and OPERATIONS.md; it is not a card obligation |

**Left open, with reason:**
- pressure-convergence-refinement (#3318 merged 2026-12-14): the card spans #2042 to #2062 and the owner's 14 December trade-off sensor direction (#3311); its done_when needs observed or bounded verified relief and the PR's own follow-up (fill `Evidence.rss_mib` after #3313) is outstanding.
- whole-output-parallel-placement-production (#3366 merged 2026-12-14): the readback verdict is recorded, but the PR leaves a follow-up (the `decode_parallel` doc line in src/lib.rs, reserved by parked #3047) and the experimental route is still live; its owner needs to disposition it.

**What's next:** none for these three. No limit was changed; no evidence was altered.
**Caveats:** the brief's `claim --consolidate` route for merged review cards (merged-review-card-closure) is not yet on master, so closure is by `mark` in a PR. `frontier.py check` reports four pre-existing missing-merge-commit errors in other cards (#1703, #1034, #1175, #1176), unrelated to this change.
**Utility:** 1 | removes three stale review obligations from the active count.
**Enjoyment:** 1. **Strain:** 1.
