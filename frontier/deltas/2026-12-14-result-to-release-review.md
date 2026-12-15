claim: result-to-release
by: claude-code
outcome: done
evidence: PR #3305 reviewed at f14d91e1 (take-review session 693dc4949dae); frontier/tools/frontier.py `_adopted_by_merged_pr`; tests/test_frontier.py r2r-13; live `result_to_release` items at master 87130d53 with and without the fix

**What was asked:** the independent exact-head review that `done_when` requires for the result-to-release repair (#3305), on the three questions in its PR body, then integration. This is part (4) of the 0.5.26 campaign (owner direction, #3311).
**What I found:**
- *Join drop (question 1).* I ran `_claim_recipe` for every non-terminal claim against the live queue, at master and at the head. Only the programmes `decoder-composition` and `explore` change, from `ambiguous recipe join` to no recipe. No ordinary claim loses or gains a join.
- *Successor and P1 (question 2).* The `production` line sets `derived_p1 = False` and writes no `effective_priority`. Investigation lines from §3b are forced non-P1. Live, the only new line is `decode-parallel-prefault-output [production] … held by claude-code`.
- *Evidence-commit citations (question 3).* A commit citation counts only from the `evidence:` header of a done or verdict-bearing delta. It needs at least 8 hex digits matching the one `evidence: <run>` commit, and unreadable history fails closed. I found no way for it to mark an unread run as read.
- *Defect found and fixed.* The §3b join together with the OSF index delta (`verdict: adoption-pass`) turned the four already-adopted OSF bundles into four identical non-P1 lines: `decoder-composition--osf-production-port [adoption-passed]: integrate PR`. They named no PR, yet OSF shipped in #3253 (c9b39dd8). That is a false production demand, and it contradicts the PR's "gains none". The fix: an adoption-pass with no open PR ends its line only when its delta's evidence says `adopted by #N` (or `adopted in #N`) and #N is squash-merged on origin/master. Merely citing a merged PR does not count, and unreadable history keeps the line. r2r-13 covers all three cases and fails without the fix. Live, the four lines go and the real first-touch route remains.
**Decision:** approve with the fix above, then integrate under the exact-head gates. The card is `done`.
**Caveats:** the phrase is a narrow structured carrier. An integrated adoption recorded without it stays visible, as an advisory non-P1 line, rather than going silent.
**Incidents:** none
**Utility:** 2 | Independent review closes #3305, and removes a false "integrate" demand for a result already in production.
