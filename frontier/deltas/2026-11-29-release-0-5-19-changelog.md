claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 measured notes (this PR); sources: 2026-11-28-release-0-5-19-preflight-pass.md, 2026-11-28-release-0-5-19-ci-bench.md, 2026-11-28-release-0-5-19-recal-rescore.md, docs/notebook/2026-11-28-python-rt-and-decompressor.md, ledger rows #1399/#1402; `git diff --stat v0.5.18 v0.5.19 -- src Cargo.toml python` (only src/python.rs, src/read.rs, python/, version line)

**What was done (RELEASING §6.1, stop_test item 6's notes half):**
- Appended 0.5.19's measured notes to its CHANGELOG section, in #1361's form: the two software PRs (#1397, #1398) with their container measurements labelled as such; the §3.2 paired CI bench (EPYC 9V45, run 46192094620) with its three flags; the §3.5 i9 VALID PASS table (54767187); the §5c verdict (0305d868, trims unchanged; pinned 10T `occ-8-32` a finding); the §3.3 retention note; and the queued post-tag runs.
- Bumped `bench/moonshot/Cargo.lock` 0.5.18 → 0.5.19 (`cargo metadata --locked` passes), as #1361 did for 0.5.18.
- Every number is copied from a receipt or notebook already on master; none is new, projected or targeted.

**Not done, still on this claim (P1, `open`):**
1. When `release-scaling/…` and `crossover/…` for `d7f1e388` reach `origin/evidence`: verify SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`, and replace the CHANGELOG's "queued" paragraph with the figures and the §5a verdict (#1363's form).
2. §6.2 downstream bump in lmmx/wikidata-pq `reshape/Cargo.toml` — outside this session's GitHub scope; whoever has that repository takes it.
3. §6.3 report, then `mark done`.

**Incidents:** none
**Utility:** 2 | the release's notes are now on master; only the post-tag i9 figures and the downstream bump remain.
