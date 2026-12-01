claim: release-0-5-23
by: claude
outcome: done
evidence: origin/evidence 395151e930 (release-scaling/run-20261201T101756Z.tar.gz, sha256 2205be53c6896081f97118a5b26848c2128c1c27dc63d5e361443703dddd4509); origin/evidence 716821bef9 (crossover/run-20261201T102859Z.tar.gz, sha256 c83f3fe58c169f3c457414c526b9949f552aaa517e247b31adf973411ab99d52); both at commit 76f3a3ae
verdict: done

**What was asked:** finish 0.5.23 through the post-release benchmarks (stop_test 7 and 8).

**Release scaling (§5):** the digest matches the sidecar and the evidence commit. `commit.txt` reads `76f3a3ae`, and all 240 rows are byte-identical and error-free. `recorded/` is copied to `bench/release-scaling/2026-12-01-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.23/`. On Wikidata, 0.5.23 is 11–13% faster in wall time at 8 and 10 threads and 8–10% faster at 12 and 16; 1, 4 and 20 threads are flat. The `clock_modes.py` reading:
- **2 threads:** the step is within the fast-mode noise.
- **12 and 16 threads:** the same-mode gains are confirmed.
- **8 and 10 threads:** the wall-only classifier separates the two builds by mode, so CPU time and the pre-release gate carry the attribution.

**Crossover (§5a): threshold unmoved.** The digest matches, and all 400 rows are byte-identical. No team arm beats the shipped decoder at any count. The 5-thread sanity cell spans 1. At pinned 7 and 9 threads, the decoder runs #1783's trims (6 and 7 lazy workers, confirmed from `observed_threads`), which beat one block a thread.

**What changed:** CHANGELOG 0.5.23 records both runs. Both queue lines are retired (`test_workstation_queue.py` OK). `release-0-5-23` is marked `done`.

**Still open after this PR:** check that the live History page opens on 0.5.23 against 0.5.22 once the site deploys (§5.2).
**Incidents:** none
**Utility:** 3 | closes the 0.5.23 release with measured post-release scaling and the team threshold.
