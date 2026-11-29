claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 measured notes (sources: 2026-11-28-release-0-5-19-ci-bench.md, 2026-11-28-release-0-5-19-preflight-pass.md, 2026-11-28-release-0-5-19-prep.md, claim question); bench/moonshot/Cargo.lock 0.5.18 -> 0.5.19; #1361 as the model

**What was done (RELEASING §6.1):** the 0.5.19 measured notes, modelled on 0.5.18's (#1361): what changed (#1397, #1398, and that the decoding path is byte-identical to 0.5.18 but for one function), the §3.2 CI paired run and its CPU (AMD EPYC 9V45, run 46192094620), the §3.5 i9 preflight PASS table (evidence 54767187), the §5c recalibration (evidence 0305d868, trims unchanged) and the §3.3 review. Every number is copied from the receipt deltas, none projected. The moonshot lockfile follows the version, as in #1361.

**Not yet:** stages are omitted. The ci-bench delta does not record them, and the run's artifact was not re-read here. Release-scaling and crossover figures wait on the i9; `ready/bench-release-scaling` and `ready/bench-crossover` are at d7f1e388 (ls-remote), with no bundle on `origin/evidence` yet (latest 44e8cc5, scanner-a3-k3).

**What's next, for whoever takes this claim (still P1, `open`):**
1. When `release-scaling/…` and `crossover/…` reach `origin/evidence`, check SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`, read the §5a verdict, and replace the "queued" paragraph in the 0.5.19 notes with the figures.
2. Downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2; needs that repository added to the session), and the report (§6.3). Then mark `done`.
**Incidents:** none
**Utility:** 2 | the release notes now carry the measured record; the remaining work is evidence-bound.
