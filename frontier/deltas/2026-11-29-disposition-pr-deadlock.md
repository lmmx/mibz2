claim: none
by: claude-code
outcome: done
evidence: PR #1656 (8b62bd39 -> 333936f3, check job 141454517298); #1653 merged; frontier/claims/take-review-disposition-pr.toml

**What was asked:** take one. Brief's sensed first priority showed CODE RED on PR #1656, with `take-review take-review-consolidation-base --pr 1656` as the remedy.
**What I found:** #1656 only drops the claim's own card (merged_into consolidation-lease-base-relief) and adds a delta. Its `check` job failed with "merged_into ... must name an existing claim", because the target card reached master only after the PR branched (#1653). Updating the branch with master clears it: `frontier.py check` passes on the merged tree. The projected remedy is impossible. `take-review` refuses ("has not declared this claim ready for handoff") because the head card is dropped with pr = 0, and `claim` refuses because a PR is pending. An open claim's disposition PR is therefore unacquirable once its producer departs.
**What changed:** #1656's branch was updated with master, and it is integrated as smooth-zone frontier data with no hold, on exact-head gates. Opened idea `take-review-disposition-pr` (the tool fix and its frozen test). Dropped `take-review-lapsed-consolidation` with merged_into consolidation-lease-base-relief, the drop its own card deferred until #1653 merged.
**What's next:** whoever admits take-review-disposition-pr builds the narrow take_review change (admission_shaped PR on an open claim needs only the card id at the head), or makes pressure_relief stop projecting take-review for such PRs.
**Caveats:** the hand route depends on the PR being smooth-zone only. A striated disposition PR would still be stuck.
**Sensed:** brief projected an acquisition that its own tool refuses. That is the second such projection today (see take-review-consolidation-base).
**Incidents:** none
**Utility:** 2 | clears a CODE RED and records the class of deadlock behind it.
