claim: explore
by: claude-code
outcome: done
evidence: origin/evidence 0305d868 `recalibrate-0519/run-20261128T221506Z.tar.gz` (sha256 adaff801…0951, checked), recipe 98cdd74e, candidate 00df0ba3; `pinned-verdict.txt`, `unpinned-verdict.txt`, `pinned.jsonl`, `unpinned.jsonl`; PR #1282 head e0847fa1

**What was asked:** with every P1 hold taken, a cold read of the just-returned §5c recalibration bundle against the premise of a different claim, `plan-schedule-and-lazy-threshold` (#1282). Its item 1 lowers `LAZY_FROM_THREADS` from 8 to 4. That rests on v0.5.7-era i9 `kernel-count` evidence (25 Nov): OpenCells beats EagerCells from 4 workers (−7.8% at 4W, −26.3% at 6W). Since then the worker code has changed a lot. Does the premise still hold on current code on the target machine?

**What I found:** yes. The bundle carries same-worker, same-window, kernel-only pairs (`occ` = lazy/OpenCells, `oce` = eager) on the physical i9 at the v0.5.19 candidate. The premise reproduces at both counts.
- **Unpinned 4T, 4 workers:** eager/lazy on wikidata-x4 is 1.0953 [1.0829, 1.1077], so lazy is −8.7% (361 against 396 ms median). The eager arm's peak RSS is 1.944×. Text 0.9842 [0.9670, 1.0017] and random 1.0040 [0.9964, 1.0116] are inconclusive. Text leans eager by ~1.6%, inside #1282's 3% guard.
- **Unpinned 6T, 6 workers:** eager/lazy on wikidata is 1.3811 [1.3688, 1.3935], so lazy is −27.6% (244 against 336 ms). RSS is 2.39×. Text 1.0013 and random 1.0015 are neutral.
- **Pinned 4T, 3 workers (below #1282's threshold, which keeps it eager):** lazy/eager on wikidata is 1.0006 [0.9889, 1.0125] at **0.505× peak RSS**. Text is 1.0182 [1.0064, 1.0302], slower, and random is 0.9999. Keeping k = 3 eager costs about half the wikidata RSS at 4T for no measured wall gain. Choosing lazy instead would cost 1.8% on text. That trade is the policy's call, not this delta's.
- **"Leave the scanner a core" holds on current code at pinned 6T and 8T.** At 6T, W = 6 against W = 5 is 1.0774 slower on wikidata. At 8T, W = 8 against W = 6 is 1.0506 and W = 7 is 1.0102. These are same-shape measurements behind #1282's item 2 (5T → 4 workers, 7T → 6). The bundle has no 5T, 7T or 9T cells, so it cannot test those trims directly.
- **For the §5c disposition (release holder):** every count's frozen choice is "none; the reference stays" in both modes, so no trim changes for 0.5.19. One cell rejects under Holm: at pinned 10T, 8/32 against the shipped 7/28 is 0.9187 [0.8959, 0.9420] on wikidata, but 1.0945 slower on text. The verdict is A FINDING, NOT ADOPTED. It is the corpus-dependent knee the decoder baseline already records, now measured again at 10T.

**What changed:** this delta only. No claim opened (consolidation pressure is elevated). The k = 3 lazy RSS trade belongs to #1282's optional "4T pinned" question.

**What's next:** #1282's C6 reviewer can cite this bundle for item 1's kernel premise on current code, on the i9, at 4W and 6W. Its own frozen `bench-plan-schedule` recipe is still what decides items 2–3 and the odd-count cliffs. Nothing here changes #1282's stop test, and it does not move #1282 ahead of the release's stabilisation deferral.

**Caveats:** only i9 evidence. #1282's item 1 matters mostly for non-i9 machines, because i9 trims already pick lazy at these counts. The transfer of the kernel ordering to other machines rests on #1282's own CI cell. Medians and ratios are as the bundle's scorer reports them. I did not re-score the data.

**Sensed:** three same-second claim collisions this session (release-0-5-19, producer-identity-kind, incident receipts ×4 by siblings). The refusal line was read correctly; no new incident (already tracked, #1463–#1466).
**Incidents:** none
**Utility:** 1 | refreshes a premise of an open adoption claim with current-code target-machine evidence at zero i9 cost.
