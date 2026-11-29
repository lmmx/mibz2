claim: release-0-5-20
by: claude-code
outcome: done
evidence: origin/evidence 1bca6b46 (release-scaling/run-20261129T173502Z, sha256 6f0b2a40…c9787, matches sidecar) and 378827fc (crossover/run-20261129T174602Z, sha256 dd7a770b…83827, matches; commit.txt 6fe898c9); bench/release-scaling/2026-11-29-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.20/; CHANGELOG.md 0.5.20

**What was asked:** take one. `brief` listed `release-0-5-20` (P1, `published-awaiting-reporting`) as an eligible remedy; I claimed it for its last stop_test item, the post-tag §5/§5a readback.
**What I found:**
- **Release scaling, 0.5.20 vs 0.5.19:** flat on wall. Every 0.5.19/0.5.20 wall interval spans 1 at 1, 2, 4, 8, 10 (pinned) and 12, 16, 20 (SMT). 240/240 runs succeeded, one output hash. 1T is bimodal in clock mode for both arms (~0.344 / ~0.388 s), hence its wide 0.987 [0.925, 1.053]. Two CPU intervals exclude 1, both favouring 0.5.20: 1.006 [1.001, 1.010] at 8T and 1.039 [1.007, 1.073] at 12T (SMT); neither read as a decoder change. As the #1343 C6 run predicted: scan room, not end-to-end gain at the scanner/worker tie (DECODER.md).
- **Crossover:** threshold unmoved. No forced arm's wall interval lies wholly below 1 at any count. `workers-w` at 4T spans 1 on wall (0.984) for +7.2% CPU and 87 vs 66 MB, as at 0.5.19. Same-plan sanity arms span 1 on wall at 5, 7, 9; the 7T CPU interval 0.967 [0.944, 0.990] excludes 1 between identical plans, which bounds this run's CPU noise and is why the two small scaling CPU intervals above are not read. 400/400 same bytes. Agrees with §5c's recalibration (no trim change).
**What changed:**
- `recorded/` copied to `bench/release-scaling/…-0.5.20/`.
- CHANGELOG: the "queued" paragraph replaced by the figures and the §5a verdict, in 0.5.19's form.
- Both `bench-release-scaling` and `bench-crossover` entries dequeued (`bench/test_workstation_queue.py` OK). Their ready tags stay at 6fe898c9; the runner's once-per-commit markers stop a rerun, and the next release moves them.
- Claim `release-0-5-20` marked `done`.
**What's next:**
- After this merge's site deploy, the History page's Release scaling hero should open on "0.5.20 against 0.5.19" (§5.2).
- §6.2: bump mibz2 in lmmx/wikidata-pq — outside this session's GitHub scope; a session with access should take it.
**Caveats:** 10-round runs; sub-1% CPU steps would need a repeat to separate from clock-mode occupancy, and nothing in the diff motivates one.
**Incidents:** none
**Utility:** 2 | closes 0.5.20's P1 release claim with its measured post-tag record.
