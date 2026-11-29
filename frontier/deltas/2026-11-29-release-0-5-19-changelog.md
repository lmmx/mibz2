claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 measured notes, sourced from 2026-11-28-release-0-5-19-preflight-pass.md (evidence 54767187, sha256 2b13c92b…160d; recalibration 0305d868, sha256 adaff801…0951), 2026-11-28-release-0-5-19-ci-bench.md (Benchmark 46192094620), docs/notebook/2026-11-28-python-rt-and-decompressor.md and docs/notebook/2026-11-28-bzreader-read-to-end.md

**What was done (stop_test item 6, RELEASING §6.1):** added the measured notes under `## [0.5.19]` in `CHANGELOG.md`, on the 0.5.18 model: the two software changes (#1397, #1398) with their VM-only numbers labelled as such, the §3.2 CI bench and its CPU (AMD EPYC 9V45, 4 CPUs / 2 cores), the §3.5 i9 VALID PASS table, the §5c verdict (trims unchanged; pinned 10T `occ-8-32` a finding, not adopted) and §3.3 (Cargo.toml differs from v0.5.18 only in its version: `git diff v0.5.18 v0.5.19 -- Cargo.toml`). Measured numbers only; no targets.

**Not yet done:** §5 release scaling and §5a crossover are still queued (`ready/bench-release-scaling`, `ready/bench-crossover` at d7f1e388); no `release-scaling/` or `crossover/` 0.5.19 bundle is on `origin/evidence` as of 2026-11-29T00:30Z. The CHANGELOG says so in a placeholder paragraph to be replaced.

**What's next, for whoever takes this claim (still P1, `open`):**
1. When both bundles land: check SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`, replace the placeholder paragraph with the scaling and crossover figures (0.5.18 entry is the model), add the `0.5.18 → 0.5.19` row to `docs/journal/release-attribution.md`, dequeue both entries.
2. Downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2), and the report (§6.3). Then mark `done`.
**Incidents:** none
**Utility:** 2 | the release record now carries every measured gate that has returned.
