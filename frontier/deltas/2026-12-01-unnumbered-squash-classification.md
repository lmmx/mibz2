claim: unnumbered-squash-classification
by: claude
outcome: done
evidence: master cc2dfab6 (PR #1943); frontier/tools/frontier.py `_claim_prs_of_commit`; tests/test_frontier.py `test_r2r_09b_unnumbered_squash_takes_its_claims_pr` (fails on master's frontier.py, passes with the fix); `frontier.py brief` Release due: `- nothing`

**What was asked:** `brief` reported `release-due-unclaimed` (P1) for one commit since v0.5.23, cc2dfab6, the squash of PR #1943. Was a release actually due?
**What I found:** No. #1943 is research-only: the replay and its timers are under `feature = "ideal-construction"` (a research feature that `Cargo.toml` says is never on a production path), and the default `Kernel::walk` only changes an early `return` into `if/else` with identical behaviour. RELEASING §1 doesn't count that as worth releasing. The false positive arose because `_commits_since_tag` classifies a commit as experimental only through a `(#N)` in its subject matching a non-default `frontier/ledger.tsv` row; the squash was merged with an explicit `commit_title` that dropped `(#1943)`, and #1943 had no ledger row anyway.
**What changed:** When a release-path commit's subject names no PR, `_commits_since_tag` now takes the PRs from the `pr` field of the claim files that commit touched (read at that commit). A commit with no PR anywhere, or with any default PR, still counts as default-path (fails toward releasing). Added #1943's ledger row as `experimental`, and a regression test covering both directions.
**What's next:** Nothing for v0.5.24 until a default-path change merges. Merging agents can still help the classifier by keeping `(#N)` in explicit squash titles.
**Caveats:** The fallback trusts the claim's `pr` field at the merge commit; a squash touching an unrelated claim whose PR is default resolves to default, which is the safe direction.
**Sensed:** A claim id beginning `release-` is read as a release claim by `brief` (I first named this claim `release-due-claim-pr`, which made `brief` report a release in progress; renamed before any PR).
**Incidents:** none
**Utility:** 2 | Removes a false P1 release that would have pulled arrivals into the release gate for a research-only change, and closes the recurring gap.
**Enjoyment:** 4. **Strain:** 1.
