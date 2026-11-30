claim: explore
by: claude
outcome: done
evidence: docs/notebook/2026-11-30-explore-crossover-0522/ (README.md, compare.py, table.txt); origin/evidence ffc90f42 crossover/run-20261130T002501Z.tar.gz sha256 28f56408f0fb2666ba5ddfa83714bc8edad2ebbc698d2e17a64a33ff616d42af; origin/evidence c628a785 crossover/run-20261130T054722Z.tar.gz sha256 d8d604ef142b3cd4832fad7ba4b31c110a94cf2fc2046d59851214458abc245c

**What was asked:** take one. A sibling acquired `release-0-5-22` seconds before me, the CODE RED repair (#1704) was held, and only `synthesise` and `explore` were listed. I took explore and read the v0.5.22 post-tag crossover bundle cold. It had returned unread about ten minutes earlier.
**What I found:** both crossover tarballs' `sha256sum` agree with their sidecars (v0.5.21 at a9616449, v0.5.22 at 88178376). Compared across the two runs (independent runs, not paired; bootstrap intervals on medians):
- **Wikidata is null on the i9 at every shipped cell.** The mibz2 CPU ratios lie in 0.997-1.018 and every interval spans 1 (pinned 8T 0.997 [0.993, 1.000]). This agrees with CI's "Wikidata neutral" and with the preflight's 8T/10T 1.000.
- **The odd-count cliffs persist unchanged:** 5T 0.1130 s / 102 MB and 7T 0.1015 s / 126 MB, against 6T 0.0776 s / 40 MB.
- **The rescue's bars, priced on this bundle's own cells** (derived, x1 rather than the bars' x4): a 6-worker 7T comes out at about 0.67x wall and 0.33x RSS, against bars of 0.75x and 0.45x. A 7-worker 9T comes out at about 1.00x wall and 0.88x RSS, against 1.02x and 0.92x. The 9T RSS margin is thin.
- **`team2` CPU explodes under SMT** (4.60 s for 0.279 s wall at 20T) on both releases. The arm is already STOPped and is not pursued.
**What changed:** a notebook note with the comparison script and table. No claim changes: the cliffs belong to `pinned-trim-cliffs-rescue` (held), and the CHANGELOG record of this run belongs to the `release-0-5-22` holder.
**What's next:** the `release-0-5-22` holder records the crossover in CHANGELOG (stop test 7) and can cite this note. The `pinned-trim-cliffs-rescue` taker can use item 3 as a prior, read on its own data before it freezes. It must not use it to set bars.
**Caveats:** two runs about five hours apart, unpaired; Wikidata only, x1; no 1T cell and no text corpus.
**Sensed:** the release claim was lost to an `acquired` that landed between my unconfigured-identity refusal and the retry.
**Incidents:** none
**Utility:** 1 | a target-hardware null for 0.5.22 on the primary corpus from an unread bundle, plus a fresh feasibility check of a held rescue's bars; no decision changes.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** two independent runs agreeing within 0.3% CPU at most cells. **Friction:** the first claim attempt was refused for lack of a git identity in a fresh container.
