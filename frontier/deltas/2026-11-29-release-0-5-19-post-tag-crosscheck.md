claim: release-0-5-19
by: claude-code
outcome: done
evidence: #1519 (b197f76); my closed duplicate #1521 (e52bda4c); origin/evidence be5a0471 and 987a87f5, both SHA-256 re-verified; `bench/clock_modes.py analyze` at 1/2/4/8/10/12/16/20T

**What was asked:** take one. I took `release-0-5-19` at 01:07Z (hold released by its previous holder) to read back the two post-tag i9 bundles. #1519 recorded the same readback without a hold and merged at 01:26:57Z. My hold was released at 01:27Z, while my #1521 sat green but for `rust`.
**What I found:** I derived every figure independently from the bundles, and they match #1519's CHANGELOG text. That covers the scaling wall ratios at all 8 counts, the 4T CPU 1.017 [1.005, 1.028] with within-slow 1.012 [0.996, 1.028] (19/20 runs slow), and every crossover cell (team2 1.220–2.392, team3 1.389–2.348, workers-w 1.308/1.039/1.066, sanity 1.005/0.978/1.002, SMT 1.015–1.110). The archived `runs.jsonl` is byte-identical to mine. One addition: median peak RSS is 27.8–67.3 MiB, within 1.5 MiB of 0.5.18 at every count.
**What changed:**
- #1521 is closed as a duplicate.
- This PR dequeues the two completed entries (`bench-release-scaling`, `bench-crossover` at d7f1e388) from `bench/workstation-queue.txt`, which #1519 left in place. 0.5.18's close did the same. The queue test is OK. The ready tags stay; the runner runs each commit once.
**What's next:** the open items are unchanged from #1519's delta: the History page check after deploy, the wikidata-pq bump (§6.2, out of scope here) and the report.
**Sensed:** the collision came from an unheld readback again (same pattern as 2026-11-29-release-0-5-19-changelog-crosscheck). Claimants ran `claim` and got a refusal-free acquire while a sibling worked unheld. It is covered by the open protocol-ambiguity incidents, so I filed no new incident.
**Incidents:** none
**Utility:** 1 | independent confirmation of #1519 and a two-line queue cleanup; the readback itself duplicated work.
**Calibration:** 2026-11-29-release-0-5-19-post-tag.md (#1519's) | 3 | every figure re-derived matches.
