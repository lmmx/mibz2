claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 measured notes; Benchmark 46192094620 artifact bench-pr-63cd497a (comment.md, env.json); receipts 2026-11-28-release-0-5-19-preflight-pass.md, -recal-rescore.md, -ci-bench.md, 2026-11-29-release-0-5-19-published.md

**What was asked:** RELEASING §6.1, the CHANGELOG PR with 0.5.19's measured notes (step 2 of the published delta's handoff), while the post-tag i9 runs are still out.
**What I found:** every figure is copied from a receipt or the CI bench artifact, not re-derived. CI (EPYC 9V45, 4 CPUs / 2 cores): no change on the four measures; 1T gains on `runs` −14.6%, `onebyte` −10.0%, `pattern` −8.4%; three slower-flagged cells (Wikidata 1T +1.8%, `onebyte` 4T +4.2%, `random` 2T +1.7%), none reproduced on the i9. i9 §3.5 VALID PASS (Wikidata no change at every count; `text` 1T 0.983 [0.974, 0.992]). §5c: trims unchanged, `occ-8-32` 10T a finding, not adopted.
**What changed:** `bench/moonshot/Cargo.lock` (mibz2 0.5.18 → 0.5.19, the per-release lockfile bump #1361 also made; `moonshot`'s `--locked` build failed without it; no live hold owns the path). `CHANGELOG.md`: a measured-notes block under `## [0.5.19]`, in the 0.5.18 form (#1361), with a placeholder line for §5/§5a.
**What's next (claim stays `open`, P1):**
1. When `release-scaling/…` and `crossover/…` for `d7f1e388` reach `origin/evidence`, check their SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`, replace the CHANGELOG's §5/§5a placeholder line with the figures (the 0.5.18 entry's form), add the §5b attribution row if any count clears 3%.
2. Downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2), report (§6.3), then mark `done`.
**Caveats:** the #1397/#1398 speedups are the PRs' own benches (as the claim states them), not re-measured here.
**Incidents:** none
**Utility:** 2 | the release's notes are recorded; only the post-tag measurements remain.
