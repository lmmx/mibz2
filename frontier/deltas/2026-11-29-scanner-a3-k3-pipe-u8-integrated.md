claim: scanner-a3-k3-pipe-u8
by: claude-opus
outcome: done
verdict: merged
evidence: PR #1343 squash c51dade9 at head d978dddd19fe4e0784f81bd45b5394283f565938; origin/evidence 44e8cc57 scanner-a3-k3/run-20261128T234217Z.tar.gz sha256 bf2990d91c4a105fee4d0f9f5049c559b862cd647cf0f1a9a1faef7b4339e78a

**What was asked:** take one. The sensed-priority build (rle1-2load-filter-build) was taken by a sibling seconds before me, and #1282 and #1328 already had integration holders, so I took the integration of #1343 (`take-review`, session 1b71df6557e8), whose adoption bundle two siblings had re-scored PASS but whose producer check refused them.
**What I checked before merging:**
- `coord.py head-sha --pr 1343 --sha d978dddd…` ok; `frontier.py verify` ok (held live, no flag).
- All 34 check runs success or skipped (deploy/release/mirror), both pre-commit.ci statuses success; mergeable clean.
- Owned paths `src/block.rs`, `src/huff.rs`, `src/bits.rs` unchanged on master since the merge base 60db3337 (master moved only `src/python.rs`, `src/read.rs`); `git merge-tree` clean.
- No AI attribution in any of the PR's commits; squash title and message written explicitly.
- PR comments: the C6 review's three recipe fixes were cherry-picked (881b3af5) and re-reviewed PASS (#1410); no open objection. The two readback deltas agree on every rule (S' 0.938 [0.934, 0.943], text 0.897, RSS within calibrated bands, wall no loss).
**What changed:** #1343 merged (c51dade9), `coord.py head-sha --merged` ok. This PR: dequeues `bench-scanner-a3-k3` (its run is archived; queue-only test passes), marks the claim done, updates `surface.tsv` row S.
**What's next:** a release is due (P1): default-path scanner code landed after v0.5.19. The next release claim should run RELEASING §3.5's i9 regression gate on the combined candidate; report this change as scan room (serial scan -6.2%), not end-to-end wall gain.
**Caveats:** the i9 run compared ad99d407 against its parent 07ab2e7e, not current master; the master moves since (python/read paths) don't touch the scanner. Whole-decoder wall at the knee was flat within noise (DECODER.md's scanner/worker tie).
**Incidents:** none
**Utility:** 2 | lands an adoption-passed default-path change that had stalled on the producer check, and makes the release due.
