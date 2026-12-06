claim: revert-segmented-scratch-arena
by: claude-code
outcome: partial
evidence: PR #2394; release-preflight/20261202T220240Z (origin/evidence 4550a447, sha256 43dbdf76f7d411acbf7bc2f2a36d5a9fabf3b2d7572dd3e68ced0b771fc1817c); v0.5.23 76f3a3ae8208501a0b73db6a90f485efc3deaea6
verdict: revert

**What was asked:** owner direction (Louis, 2 December 2026, after the v0.5.24 §3.5 VALID FAIL): revert, do not repair; undo the path to 0.5.24 and remove the change that caused the regression.
**What changed:** #2341's five source files (`src/bwt.rs`, `src/coop.rs`, `src/parallel.rs`, `src/runs.rs`, `src/trace.rs`) are restored byte-for-byte to v0.5.23. `git log 76f3a3ae..master` shows #2341 as their only commit. `src/` now differs from v0.5.23 only by #1943 (`cc2dfab6`, ledger state experimental: feature-gated replay, plus a behaviour-neutral default-path refactor).
- `release-0-5-24` and `segmented-arena-text-regression-repair`: dropped, `merged_into = "revert-segmented-scratch-arena"`.
- `segmented-scratch-rss-trim-rescue`: annotated as reverted.
- Ledger row 2394 added.
- Queue: both 0.5.24 lines were already removed (#2387, #2389), so no 0.5.24 work is queued.
- `release_due`: a separate PR proposes that an exact revert leaves no release due. Until it merges, `frontier.py check` keeps reporting this pair of commits as "release due" although nothing is releasable. Do not open a release claim for them.
**Kept, unchanged:** the evidence. That covers the §5c bundle and verdict (#2387), the preflight bundle and FAIL readback (#2389), the recalibration registration, the `bench/recalibrate-0524` recipe branch and #2341's admission notebook. Ready tags `ready/bench-recalibrate-0524` (910642c3) and `ready/bench-release-preflight` (4806dd53) name no queued line; the next release moves the preflight tag.
**Measured:** nothing new. The revert restores sources measured as part of 0.5.23 on the i9 (§3.5 PASS, evidence 3f8664f9; release scaling 395151e9).
**Next:** merge on green CI (full Test suite, Miri, pre-commit). Then mark this claim done. PERFORMANCE-POLICY §2c (#2390) governs any future arena attempt.
**Incidents:** none
**Utility:** 3 | returns master's default decoder to v0.5.23's physically validated sources and closes the failed 0.5.24 path.
