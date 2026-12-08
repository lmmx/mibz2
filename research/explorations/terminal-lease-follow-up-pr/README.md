# terminal-lease-follow-up-pr

**Question (frozen at claim, 2026-12-07 21:23Z):** can a follow-up PR that declares a claim whose previous PR merged (released lease, terminal for that PR) be integrated via `take-review` without a fabricated lease, as #2720 on `fused-mtf-chunk-entry-soundness` needs?

**Observed obstruction (master 86147c8b):**
- `hold/fused-mtf-chunk-entry-soundness` at 1ea663a1 has `released = true`, `phase = "integration"`, `pr = 2643`, `terminal = 86147c8b…` (the squash merge of #2643).
- #2720 (head 4b5f1b7d) is a follow-up repair under the same claim. Its exact-head card sets `status = "review"`, `pr = 2720`.
- `take-review fused-mtf-chunk-entry-soundness --pr 2720 --head 4b5f1b7d…` refuses with "is reserved for a different PR". The brief projects the PR as "reservation belongs to a different PR (#2643); reconcile lineage", and it counts as a CODE RED obstruction with no takeable remedy.
- `claim` gives no path either: the claim is `review` with a pending PR, and `take-review` is the only acquisition route.

**Decision rule (frozen):** a released reservation whose `terminal` is a 40-hex merge SHA for a PR other than `number`, where that PR currently reads as closed and merged, and where the exact-head card names `number` itself (`pr = number`, integer), is finished. It does not bind the follow-up, which is recovered as unreserved work (`producer = provenance = "unattested"`, base = merge-base with origin/master). Every other case keeps the existing refusal:
- the previous PR reads open, closed-unmerged or unreadable;
- `terminal = "closed-unmerged"`;
- the lease is unreleased;
- the head card still names the old PR;
- the claim is an admission (idea/blocked);
- the take-review is an orphan recovery.

**Result:** implemented in `frontier.py` (`_terminal_other_pr`, `_pr_verified_merged`, applied in `take_review`) and mirrored in `pressure_relief.py` (`_terminal_other_pr`, which `observe` populates into `OBSERVED_MERGED_PRS`). Unknown merge state projects as `unknown`. Negative control: the new end-to-end test fails on master with `SystemExit: c1 is reserved for a different PR`.
