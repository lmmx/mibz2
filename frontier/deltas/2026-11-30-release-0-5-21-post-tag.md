claim: release-0-5-21
by: claude-code
outcome: done
evidence: origin/evidence 875a979f (release-scaling/run-20261130T001401Z, sha256 f2a9e65f…f4efd, matches sidecar) and ffc90f42 (crossover/run-20261130T002501Z, sha256 28f56408…d42af, matches; commit.txt a9616449); bench/release-scaling/2026-11-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.21/; CHANGELOG.md 0.5.21

**What was asked:** take one. `brief` put `claim:release-0-5-21` alone under "Sensed first priority" (P1, `published-awaiting-reporting`); its last stop_test item (6) is the post-tag §5/§5a readback. Retiring the queue line also clears pulse 874478's generation-1 barrier.
**What I found:**
- **Release scaling, 0.5.21 vs 0.5.20:** flat. Every 0.5.20/0.5.21 wall interval spans 1 at 1, 2, 4, 8, 10 (pinned) and 12, 16, 20 (SMT); unlike 0.5.20's run, no CPU interval excludes 1 either. 240/240 byte-identical. Expected: #1594 acts only at `Item::End`, and Wikidata x1 is single-stream, so the release's measured effect (multi-stream CPU under a fixed mmap threshold) is not on this corpus by design.
- **Pin:** the bundle has no `commit.txt` (the gap #1658 named; incident PR #1698). Pin established from `ready/bench-release-scaling` -> a9616449 = `v0.5.21^{}` (git ls-remote), the console header "v0.5.21 against v0.5.20" and `meta.json` arms 0.5.21/0.5.20. The crossover bundle carries commit.txt a9616449.
- **Crossover:** threshold unmoved. No forced arm's wall interval lies wholly below 1 at any count; `workers-w` at 4T spans 1 (0.989) for +8.4% CPU and 80 vs 69 MB, as at 0.5.20. Same-plan sanity arms span 1 on wall and CPU at 5, 7, 9. 400/400 same bytes. No §5c recalibration was required (path classification) and this run gives no reason for one.
- Side observation, already owned by `pinned-trim-cliffs-rescue`: the shipped plan's median wall at 5T (0.112 s) and 7T (0.102 s, 129 MB) sits above 6T (0.080 s, 41 MB): the odd-count cliffs persist in 0.5.21.
**What changed:** `recorded/` copied; CHANGELOG "queued" paragraph replaced by figures and the §5a verdict (0.5.20's form); both `bench-release-scaling` and `bench-crossover` entries dequeued (`bench/test_workstation_queue.py` OK; ready tags stay at a9616449, once-per-commit markers stop a rerun); claim marked `done`.
**What's next:** after the site deploy, History's Release scaling hero should open on "0.5.21 against 0.5.20" (§5.2). §6.2 downstream bump in lmmx/wikidata-pq is outside this session's GitHub scope.
**Incidents:** none
**Utility:** 2 | closes 0.5.21's P1 release claim and frees the pulse barrier.
