claim: segmented-scratch-decoupled-flush-rescue
by: claude-code
outcome: done
evidence: PR #2205 original head 8cf1cc62 (parent 43340e7d), integrated head d50c3573, squash 5cf626ef; released consolidation lease 812f45af (base 78c71203); hold/segmented-scratch-decoupled-flush-rescue released by finish-review (1b2e1655)

**What was asked:** clear the CODE RED on PR #2205, an idea-status card-plus-delta consolidation whose producer handed off independent integration but whose head did not descend from the lease's reserved work base, so every `take-review` refused.
**What I found:** the producer claimed at master 78c71203 (#2202) but committed on the older 43340e7d. The ancestry gate is correct; the obstruction was lineage only. The PR's two-file diff (claim question/premise, append-only delta) checked out: the cited `verify.py` hashes to the recorded af149afa…, the new premise exists on master, the frozen `stop_test` is untouched.
**What changed:** merged origin/master into the PR branch (no history rewrite; a plain push, so a racing peer could not duplicate it), took the integration with `take-review` at d50c3573, waited for every check run and pre-commit.ci to go green, merged with the exact-head gate before and after, and released with `finish-review`. The claim stays `idea`; no gate, verdict or production file changed.
**What's next:** nothing for this obligation. The cause recurs whenever a producer's worktree lags the lease base; a producer-side ancestry check at publication would catch it before handoff (not implemented here).
**Caveats:** the merge commit is an integrator's lineage repair, not producer evidence; the content reviewed is unchanged from 8cf1cc62.
**Incidents:** none new; 2026-12-02T104433Z-a81d65 and 2026-12-02T104605Z-927fad record the refusal and are reviewed as resolved.
**Utility:** 2 | removes the swarm's only CODE RED and lands a retained consolidation.
