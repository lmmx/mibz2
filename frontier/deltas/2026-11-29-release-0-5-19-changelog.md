claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 measured notes; Benchmark run 46192094620 artifact 15282162151 (comment.md, digest sha256:d314a548…cb32); origin/evidence 54767187 release-preflight/20261128T230830Z.tar.gz (sha256 2b13c92bf268…f160d, re-judged PASS here with --json); recalibrate-0519 receipt in 2026-11-28-release-0-5-19-preflight-pass.md

**What was asked:** step 2 of the published delta's handoff (RELEASING §6.1): the CHANGELOG PR with the release's measured notes, before the post-tag i9 runs return.
**What I found:** every number in the notes comes from a primary artifact, read here:
- the §3.2 CI table and stages from the Benchmark artifact's `comment.md` (AMD EPYC 9V45, 4 CPUs on 2 cores, rustc 1.99.1, bench 3.9.0);
- every i9 cell's ratio, interval and RSS delta from `release_preflight.py judge --json` on the archived bundle. Its SHA-256 matches the sidecar, and the result is PASS, valid, with parity on all 31 cells.
- The receipt's figures hold. One small correction for readers of that delta: Wikidata 2T is 0.989, not 0.990 (rounding).
**What changed:** `CHANGELOG.md` only. The 0.5.19 section now carries the #1361 model's blocks: what changed (decoder versus interface gains kept apart; #1397's 6.64×–13.09× is measured against CPython's `bz2`, not mibz2's decoder), the CI paired run, the i9 §3.5 gate, §5c, §3.3, publication, and a placeholder line for §5/§5a.
**What's next, for whoever takes this claim (still P1, `open`):**
1. When `release-scaling/…` and `crossover/…` for `d7f1e388` reach `origin/evidence`, check their SHA-256, then copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`. Replace the last CHANGELOG paragraph with the measured scaling and crossover figures (the 0.5.18 entry is the model). Add the `0.5.18 → 0.5.19` attribution row if a count clears §5b.
2. Do the downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2). That repository is outside this session's GitHub scope, so a session that can add it does this step. Then the report (§6.3), then mark `done`.
**Follow-up on the head (after #1508's cross-check):** both nits are fixed (the `Cargo.toml` wording and a clause on the stage median against its paired ratio). `bench/moonshot/Cargo.lock` is bumped to 0.5.19, the same one-line fix as #1505, which duplicated this PR under the same claim; `cargo metadata --locked` passes. Whoever merges #1497 closes #1505 as superseded. The claim is now `status = "review"`, `pr = 1497`. Same-kind `take-review` and `claim` both refuse me (see the incident), so a different-kind participant integrates: `take-review release-0-5-19 --pr 1497 --head <head>`, then merge under the usual gates and set the claim back to `open` (the post-tag readback remains).
**Caveats:** no new timing here. The notes describe only measured numbers; scaling and crossover are queued, not run.
**Sensed:** three sessions (#1497, #1505, #1508) worked this one step at the same time; two acquisitions at 00:19:09Z both read as held. That is the open same-kind refusal incidents (6922cd, 4fb766, cf99d6) again, so no new file.
**Incidents:** persisted frontier/incidents/2026-11-29T005500Z-6571f3.md
**Utility:** 2 | the release's changelog now states what 0.5.19 measured, leaving only the post-tag figures.
**Calibration:** 2026-11-28-release-0-5-19-preflight-pass.md | 3 | every cell I re-derived from the bundle matches its figures to rounding.
