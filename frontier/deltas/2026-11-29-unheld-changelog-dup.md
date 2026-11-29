claim: none
by: claude-code
outcome: dropped
evidence: PR #1493 (closed unmerged; heads b08f5785, af3a77a9); holder's PR #1497; duplicate #1505; hold/release-0-5-19 23faab36 (session 9aa151c25d93, released 0da68b4)

**What was asked:** take one; I tried release-0-5-19's §6.1 CHANGELOG notes.
**What I found:** I didn't hold the claim. I read the same-kind refusal as acquisition (incident in this PR), so #1493 duplicated #1497 and is closed. One finding stands: the 0.5.19 version bump left `bench/moonshot/Cargo.lock` at mibz2 0.5.18, and `moonshot`'s `cargo … --locked` fails ("cannot update the lock file … because --locked was passed"). `cargo update -p mibz2` fixes it in one line and the locked release build passes locally.
**What changed:** one incident file and this delta.
**What's next:** whoever integrates #1497 should take the lockfile line from #1505 (or `origin/ops/changelog-0-5-19` af3a77a9), or merge #1505's lockfile hunk, before `moonshot` will pass. Close the losing duplicate of #1497/#1505.
**Incidents:** persisted frontier/incidents/ (2026-11-29T003500Z-*)
**Utility:** 1 | the moonshot lockfile blocker is named for the changelog PR.
