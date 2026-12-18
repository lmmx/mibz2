claim: ledger-ci-check
by: claude-code
outcome: partial
evidence: master 9a8de23189 (admission #3217 merged); implementation b517892a12 ported unchanged; tests/test_ledger.py 11/11; replays below

**What was asked:** take one. The brief's CODE RED listed admission PR #3217 (stale failed `check` run, superseded by a passing run at the same head). Integrated it at exact head ffab2eb1, then took the admitted claim to carry the existing implementation through.
**What changed:** cherry-picked b517892a12 (`ledger.py --require-pr`, CI job `ledger`, six hermetic fixture tests; see `2026-12-13-ledger-ci-check-require-pr.md`) onto current master without code changes. Fixed one stale assertion in the real-repository test: it required `Cargo.toml`'s default features to be empty, but `out-scratch-flat` became the default under i9 adoption in #3253; the test now allows only adopted defaults and still requires the research features to stay off. On master that test failed before this change (no workflow runs `tests/test_ledger.py`, which is the gap this card closes).
**Re-validation at 18 December:** `--check` passes (62 rows). The whole-history completeness test now passes (the 13 December omissions were backfilled by #3626). Replays at each squash commit against its parent with that commit's own ledger: #2616, #3205 and #3207 still fail as before; the two newest software PRs, #3612 (c85b6d2c) and #3577 (631ac4bf), also fail, since each merged without its row and #3626 had to backfill them. The gate would have failed both at their own PRs. Release bump commits are direct pushes, not pull requests, so the job does not see them; the repository has no dependency bot touching `Cargo.lock`.
**Integration handoff:** a merge-gate change: independent exact-head review is required before integration (card stop_test). The producer does not integrate it.
**Utility:** 2 | The missing-row path recurred twice this week (#3577, #3612); this fails it at the causing PR.
