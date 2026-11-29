claim: release-0-5-19
by: claude-code
outcome: partial
evidence: CHANGELOG.md 0.5.19 notes; Benchmark run 46192094620 (job 141124998312 log); receipt 2026-11-28-release-0-5-19-preflight-pass.md (evidence 54767187, 0305d868); #1451, #1460, #1474; ready/bench-release-scaling and ready/bench-crossover at d7f1e388 (ls-remote, 00:19Z)

**What was asked:** stop_test item 6's CHANGELOG half (RELEASING §6.1, #210/#1361 model): measured notes for 0.5.19.
**What I found:** every figure is taken from returned evidence, none projected. The CI bench's resources table, stage lines and open-route tables come from the job log (the artifact is not reachable from this session); stage medians are mine over its five rounds (total 1.57 → 1.55 ns/B). The i9 preflight and §5c figures are the receipt delta's, re-checked against it. Neither scaling bundle has returned (`origin/evidence` tip 44e8cc57 is scanner-a3-k3).
**What changed:**
- `CHANGELOG.md`: under 0.5.19, the two software PRs with their own paired evidence, what the release benches exercise (one differing function, #1451/#1460), the §3.2 CI bench, the §3.5 i9 VALID PASS, the §5c disposition (trims unchanged), the §3.3 review (20 research features, none removed) and a placeholder for §5/§5a.
- `bench/moonshot/Cargo.lock`: mibz2 0.5.18 → 0.5.19, as #1361 did; added to the claim's `owned_paths`.
**What's next, for whoever takes this claim (still P1, `open`):**
1. When `release-scaling/…` and `crossover/…` for d7f1e388 land on `origin/evidence`, check SHA-256, copy `recorded/` to `bench/release-scaling/<date>-<machine>-0.5.19/`, check the History page (§5.2), read the crossover verdict (§5a.3), and replace the placeholder paragraph in `CHANGELOG.md` (model: #1363).
2. Downstream bump of lmmx/wikidata-pq `reshape/Cargo.toml` (§6.2) needs a session with that repository attached; then the report (§6.3) and `mark done`.
**Caveats:** CI figures are one VM run on an EPYC 9V45 and are not the gate. #1397/#1398's headline numbers are their own PRs' paired runs, not re-measured here.
**Incidents:** none
**Utility:** 2 | the release's notes are written from evidence; only the post-tag scaling paragraph remains.
