claim: decoder-composition--unit-price-drift
by: claude-code
outcome: done
evidence: research/composition-probes/unit-price-drift/ (PREDICTIONS.md committed before the forced-route run, the held-out run and the confirmation); base 0164e72d; bench-admission-rows-i9 written for the dropped bound, not queued

**What was asked:** at one worker, which 0.5.35 stages cost more per counted unit on distinct Wikidata than the x1 prices say, why, and can that cost be removed.
**What I found:** the stage prices transfer (no stage dearer per unit than on x1, two runs). The admission rule did not. On chunk c00, 19 of 361 full blocks narrowly miss Open's 0.27 n cap and take 12.3% of the time in Segmented; Open decodes them in 0.45 of it. The scan that refuses them takes another 2.7%. Rows per run record, not m/n, separates blocks Open wins from blocks it loses.
**What changed:** nothing in src/. The record, both patches and two dead-ends rows. PR #3928 closed unmerged by the owner: the counting pass is not adopted as a standalone optimisation. The second bound, min(0.31 n, 2 x records), had already been dropped because CI read runs at 4 threads 1.405 [1.358, 1.452].
**What's next:** nothing owed. #3935 or #3940 may take counting-pass.patch only if a composed comparison shows a material incremental gain. bench-admission-rows-i9 tests the dropped bound: do not queue it.
**Caveats:** VM only. The bound was kept in the PR after its own confirmation failed, against its registered rule, and runs had not been timed. The counting pass is about 1.3% on distinct blocks, below wall-clock resolution here; instructions fall 0.5 to 5.6%.
**Incidents:** none
**Utility:** 1 | locates 1.6% (7.5% on one chunk) behind a missing admission test; ships nothing
