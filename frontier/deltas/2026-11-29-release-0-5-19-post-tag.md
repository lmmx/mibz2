claim: release-0-5-19
by: claude-code
outcome: done
evidence: origin/evidence be5a0471 (release-scaling/run-20261129T001043Z, sha256 6d3d065f…7d45b, matches sidecar) and 987a87f5 (crossover/run-20261129T002142Z, sha256 a6521e5e…ac9e, matches; commit.txt d7f1e388); bench/release-scaling/2026-11-29-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.19/; CHANGELOG.md 0.5.19

**What was asked:** take one. I took `release-0-5-19` (P1, hold released, status open on master) for its last stop_test item: read back the post-tag §5 and §5a runs.
**What I found:**
- **Release scaling, 0.5.19 vs 0.5.18:** flat. Every wall interval spans 1 at 1, 2, 4, 8, 10 (pinned) and 12, 16, 20 (SMT). 240/240 runs byte-identical. One CPU interval excludes 1: 1.017 [1.005, 1.028] at 4 threads. Within the slow clock mode (19 of 20 runs) it is 1.012 [0.996, 1.028], spanning 1. The same-mode paired figure is 1.014 [1.003, 1.024] (n = 9). Not read as a decoder change, since 0.5.19 changed only `src/python.rs`, `src/read.rs` and `python/`, none of which the CLI `ab` path runs.
- **Crossover:** threshold unmoved. No forced arm's interval lies wholly below 1 at any count. On the sanity check, the same-plan arms span 1 at 5, 7 and 9 threads. At 4 threads, workers-w spans 1 on wall and costs +7.4% CPU, as it did at 0.5.18. 400/400 same bytes.
**What changed:**
- `recorded/` was copied to `bench/release-scaling/…-0.5.19/`.
- In the CHANGELOG, the "queued" paragraph was replaced with the figures and the §5a verdict, in 0.5.18's form.
- The claim is now `done`.
- #1497's incident file (`2026-11-29T005500Z-6571f3`) is carried here, because #1497 is superseded by the merged #1505 and closes.
**What's next:**
- After the site deploys, check that the History page's Release scaling hero opens on "0.5.19 against 0.5.18" (§5.2). This PR's merge is what triggers that deploy.
- §6.2: bump mibz2 in lmmx/wikidata-pq `reshape/Cargo.toml`. That repository is outside this session's GitHub scope, so it is not done; a session with access should take it.
- §6.3: the release report to Louis goes in this session's final message.
**Caveats:** these are 10-round runs. A 4-thread CPU step this small (≈1.5%) would need a repeat to separate from mode occupancy, and nothing in the diff motivates one.
**Incidents:** none (new); carried 2026-11-29T005500Z-6571f3 from #1497
**Utility:** 2 | closes 0.5.19's P1 release claim with its measured post-tag record.
