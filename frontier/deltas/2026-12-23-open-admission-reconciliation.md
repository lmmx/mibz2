claim: none
by: claude-code
outcome: done
evidence: PR heads #3928 `02b0e48e9ef883820a884c2000bf6d149c58f826`, #3932 `927dcdae81b03f4adbe44a92ccd5991773376573`, #3934 `fa545db690a8cf9617fb0bcb7204b742a79a90dd`, #3935 `65707c1702daf2af36382a5262d8631096837882`; incident 2026-12-23T105200Z-226b39; no new measurement

# Three mechanisms behind the Open admission findings of 23 December

Three investigations met the same two costs from different questions. Their results are three independent mechanisms. Judge, measure and merge each apart.

| mechanism | where | changes a block's route | state |
|---|---|---|---|
| **A. Route-preserving count**: one vectorised count before admission replaces the run-by-run scan | #3928 | no | candidate; instructions 0.944 on the first distinct chunk, 0.995 on Wikidata x1; wall time within noise |
| **B. Build-once fallback**: a refused capture walks the construction already built | #3935 commit `eabed7b131`; `build-once.patch` in #3932 | no: same kernel, one construction instead of two or three | candidate; refused blocks 0.74 / 0.77 of planning time (four workers), 0.79 median of 8 blocks (one core) |
| **C. Widened admission**: Open takes blocks above 0.27 n retained rows | #3935 commit `65707c1702` (0.33 n); `cap-030.patch` in #3932 (0.30 n) | yes | undecided at 0.30 n; contested at 0.33 n |

All timings are from VMs. None is an i9 result, and none moves Wikidata x4.

**Withdrawn, not a candidate.** #3928's first version also admitted blocks with m <= min(0.31 n, 2 x records). CI read `runs` at 4 threads 1.405 [1.358, 1.452], RSS +14%, and it was removed. `bench-admission-rows-i9` (`e5ddc83c`, branch `research/unit-price-drift-i9`) tests that arm: do not queue it. Its 0.905 on the first chunk is not a result of #3928 as it stands.

**What that regression says about C.** The withdrawn bound admitted the `runs` block, which 0.27 n refuses. So that block has 0.27 n < m <= 0.31 n, and at 1.57 rows a record its r/n is at most 0.198, under the 0.21 gate. **#3935's 0.33 n cap therefore admits it too.** This follows from the bounds; it has not been run. At 0.30 n it depends on the block's exact m/n, which no record gives. The cost was in Open's fused settle searching for RLE1 runs, which B does not remove. `bench-one-construction-i9` has `runs` as a guard with a 1.5% limit and predicts 1.000 for it; expect that prediction to fail for the arm `both`. The frozen prediction and rule stay as written.

**0.33 n is also contested by #3932**, which stopped caps of 0.33 n and up with build-once on one core (held-out blocks from 0.30 to 0.33 n: median 0.976, worst 1.47). #3934 found Open faster on all 21 refused blocks of the first 1,200, and #3932's census puts the refused Wikidata blocks between 0.270 and 0.302 n. The two agree there; #3932's losses are in other data above 0.30 n. 0.30 n passed every per-block condition and failed its frozen corpus-total rule, so it is undecided.

**Do not add the gains.**
- The withdrawn bound, 0.30 n and 0.33 n all recover the same refused blocks: 21 in the first 1,200 distinct blocks, 32 in 3,532. That is one prize, about 1.5% of one-core block time over the 3,532 (3.4 to 3.5% over the first 1,200).
- #3932's 0.50 and 0.64 are B and C together. Only its 0.79 is B alone.
- B's two measurements are one mechanism measured twice, not two savings.
- A's saving includes scans of blocks that are then refused. C changes which blocks those are, and #3935's first commit also stops counting a refused block twice, so A's figure does not carry over to a tree with B or C.

**Order.** #3932 and #3934 each append a row to `frontier/dead-ends.tsv` and conflict there: whichever merges second takes both rows, gets a new head and needs its checks on that head. A and B do not depend on C. If C fails its rule, `eabed7b131` stands alone under its own. `open-build-once` (#3932) and `one-construction-a-block` (#3934) are cards for the same production work on the same paths: consolidate them once both are on master, before either is claimed.

**What's next:** the continuations `decoder-composition--unit-price-drift--merge-3928`, `decoder-composition--shared-cache-residual--merge-3932`, `decoder-composition--capture-refusal-reuses-construction--merge-3934` and `--review-i9-recipe`, `open-build-once--consolidate-cards`, `one-construction-a-block--decide-commits`.
**Caveats:** a reading of four PRs, not a replication.
**Incidents:** 2026-12-23T105200Z-226b39 (the overlap the claim check did not see)
**Utility:** 2 | keeps a withdrawn arm and one shared prize from being counted as three gains
