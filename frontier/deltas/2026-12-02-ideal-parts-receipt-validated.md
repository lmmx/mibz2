claim: ideal-parts-model-renewal
by: claude
outcome: done
evidence: origin/evidence 1a52aaaad9bb (ideal-screen/run-20261202T112413Z.tar.gz, sha256 1324112293d9a7ba); #2268 (232303e8); frontier/model/receipt.json; docs/journal/2026-11-24-algorithm-level/ideal-parts/reviews/2026-12-02-renewal-s5-raw-control-review.md

**What was asked:** CODE RED repair of #2268, then the renewal's remaining step: independent raw-control review of the returned five-factor i9 bundle and publication of a current model receipt.
**Recovery:** #2268's head was built on `6a545c18`, one commit before the producer's reserved base `4506ffb5`, so `take-review` refused it ("PR head does not descend from the reserved work base"). Merged master into the branch with no history rewrite. The diff against master stayed the same two record files. Then took exact-head take-review at `76f89c09`, ran verify and head-sha before and after the merge, squash-merged at `232303e8` and ran finish-review. `mirror` (master-only status job, run cancelled by concurrency) was not waited for.
**Review:** `score.py --require-i9` re-run at `232303e8` reproduces the archived report byte for byte. A separate audit script (no `score.py` or `model_pressure.py` imports) re-derives every frozen §4 rule from `raw_runs.jsonl` with 0 failures. It covers 204/204 runs and seeded order reproduction in all 12 rounds, output hash, plan invariance, S/M/R/D removed work, C coverage (932/932 four-lane) and route parity, lock-free replay, store invariance and perf scope. Clock spread across arms is 0.008%. `none/real-default` is 1.023 [1.009, 1.036], within ±5%. C handover (6.9%) and cold-store walk shift (+1.7 / +5.7 ms/w) understate C.
**Receipt:** `validated`, baseline `3d91c2f5`, fingerprint equal to master's, so `model_pressure.snapshot` returns `current`. The label now names corpus, machine, plan, workers and route.
**Finding:** On the current four-lane default the 8-worker Wikidata plan is still a scanner/worker tie. Freeing S or C alone buys 5–10%, both 36% (4q −0.31). S×M is also complementary, and C×M are substitutes. R's room is unresolved (masked by handover).
**Next:** Card returned to `idea`, dormant while the receipt is current. A future cell for text needs a `Segmented` construction oracle. E on the four-lane walk and S×C×M triple arms remain unobserved.
**Incidents:** none.
**Utility:** 3 | Clears a CODE RED and turns the stale decoder model current for the first time since 25 November, giving brief a measured direction map.
**Enjoyment:** 4. **Strain:** 2.
