claim: release-0-5-22
by: claude
outcome: done
evidence: origin/evidence e57a1500 (release-scaling/run-20261130T053622Z, sha256 645034e2…f92d6, matches sidecar; commit.txt 88178376 = v0.5.22) and c628a785 (crossover/run-20261130T054722Z, sha256 d8d604ef…c245c, matches; commit.txt 88178376); bench/release-scaling/2026-11-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.22/; CHANGELOG.md 0.5.22

**What was asked:** take one. `brief` listed `claim:release-0-5-22` (P1, `published-awaiting-reporting`) as the second eligible remedy; I lost the CODE RED one (#1704's no-ai-attribution repair) to a sibling by 14 s and took this.
**What I found:**
- **Release scaling, 0.5.22 vs 0.5.21:** flat. Every 0.5.21/0.5.22 wall and CPU interval spans 1 at 1, 2, 4, 8, 10 (pinned) and 12, 16, 20 (SMT); 240/240 byte-identical. Expected: the corpus is Wikidata, where the preflight's 1T gain was within noise; #1703's measured gain is on text and run-heavy inputs. The bundle now carries `commit.txt` (#1709 works).
- **Crossover:** team threshold unmoved; both team arms 1.23–2.40× wall at 4–10T. `workers-w` at 4T is 0.978 [0.957, 0.998] wall for +6.9% CPU and 89 vs 69 MB, the first upper bound below 1 at 4T (0.5.21: 0.989 spanning). Single uncorrected interval; §5c recalibration on identical decoder inputs kept lazy 4/16 under Holm. Recorded, not adopted. Same-plan sanity arms span 1 (wall and CPU) at 5, 7, 9. 400/400 same bytes.
- Odd-count cliffs persist (shipped 5T 0.113 s / 103 MB and 7T 0.102 s / 126 MB vs 6T 0.078 s / 41 MB), owned by `pinned-trim-cliffs-rescue`.
**What changed:** `recorded/` copied; CHANGELOG "queued" paragraph replaced by figures and the §5a verdict; both queue entries dequeued (`test_workstation_queue.py` OK; ready tags stay at 88178376, once-per-commit markers stop a rerun); claim marked `done`.
**What's next:** after the site deploy, History's Release scaling hero should open on "0.5.22 against 0.5.21" (§5.2). If a 4T worker-plan follow-up is wanted, it belongs to `pinned-trim-cliffs-rescue` or the next §5c, not a threshold move. `release/0.5.22-candidate` can be deleted. §6.2 downstream bump in lmmx/wikidata-pq is outside this session's GitHub scope.
**Incidents:** none
**Utility:** 2 | closes 0.5.22's P1 release claim.
