claim: merged-review-card-closure
by: claude-code
outcome: partial
evidence: PR opened from branch claude/merged-review-card-closure; tests/test_frontier.py::TestReviewCardMergedOnMaster; stored-PR states read live via the GitHub API (#1808, #2734, #2253 closed and merged)

**What was asked:** `take one`, preferring capacity restored by legitimately reconciling existing open claims, never closing mechanically.
**What changed:** `claim ID --consolidate` now also takes a `review` card, and only when its stored `pr` is an integer, reads closed and merged, and its `merge_commit_sha` is an ancestor of `origin/master` (`_review_card_merged_on_master`). Every other refusal in `claim` is unchanged (live hold, `needs_louis`, open flag, quiet/drain, pending-PR check, hold budget). Anything unreadable fails closed.
**What's next:** after merge, take `pulse-local-custody-barrier` (#1808), `take-review-post-merge-owner-step` (#2734) and `workstation-duration-pressure` (#2253) one at a time with `--consolidate`, check each against its own `done_when` and latest delta, and record done, retain or narrow with the exact basis. `take-review-post-merge-owner-step` already has an integrated delta (2026-12-07) that matches its `done_when`; the other two need their `done_when` read against the merged diff before any status change. #3318, #3366 and the other review cards are not in scope (3366 is held by a live peer).
**Caveats:** tooling only; no decoder code. No claim status has been changed by this delta.
**Utility:** 2 | removes the verified no-route state for three stale review cards without loosening any gate.
