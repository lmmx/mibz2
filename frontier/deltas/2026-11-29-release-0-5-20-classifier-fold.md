claim: release-0-5-20
by: claude-code
outcome: partial
evidence: PR #1617 (cherry-pick of fix/preflight-check-only-workflows cbd441bc, 898fab76 onto master aa32a836); review delta 2026-11-29-preflight-check-only-workflows-review.md; receipt 2026-11-29-release-0-5-20-readback.md

**What was asked:** take one; took the P1 release (brief-take-path-conflicts was held).
**What I found:** the release's shortest path was the reviewed classifier fix, which only the `release` mechanism holder can land (`claim preflight-check-only-workflows` refuses: shares `release` with release-0-5-20). With its classifier, `git diff --name-only 513a321d HEAD` (124 commits, full history) has five changed paths, all non-performance: `.github/workflows/no-ai-attribution.yml`, `bench/release_preflight.py`, `bench/test_release_preflight.py`, `bench/workstation-queue.txt`, `docs/RELEASING.md`; `requires_i9_gate` and `requires_recalibration` False.
**What changed:** #1617 lands the fix unchanged (tests 22/22) and marks `preflight-check-only-workflows` done, folded into this claim, as its independent review asked.
**What's next:** after merge, `release_preflight.py verify` on master should accept the 513a321d receipt; then Deploy Release `bump=patch`, crates.io/PyPI/docs.rs checks, hold and dequeue `bench-release-preflight` (5bd8e3b9, now redundant), queue §5 scaling and §5a crossover at v0.5.20.
**Incidents:** none
**Utility:** 3 | removes the last gate between a passed i9 run and publishing v0.5.20.
