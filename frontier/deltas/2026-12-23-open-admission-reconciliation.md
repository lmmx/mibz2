claim: none
by: claude-code
outcome: done
evidence: PR heads read at 12:50 UTC: #3928 `02b0e48e9ef883820a884c2000bf6d149c58f826`, #3932 `66c7694096d4b19246d6e8e5b78420a1abba8c8d`, #3934 `5f5064da4fb772aa9df8f7b343b3f9b7210291f8`, #3935 `f19050c1c695e5502b0006e893f725df7a86941e`; incident 2026-12-23T105200Z-226b39; no new measurement

# Four mechanisms behind the Open admission findings of 23 December

Three investigations met the same two costs from different questions. Their results are four independent mechanisms. Judge, measure and merge each apart.

| mechanism | where | changes a block's route | state |
|---|---|---|---|
| **A. Route-preserving count**: one vectorised count before admission replaces the run-by-run scan | #3928 | no | candidate; instructions 0.944 on the first distinct chunk, 0.995 on Wikidata x1; wall time within noise |
| **B. Build-once fallback**: a refused capture walks the construction already built | #3935 commit `eabed7b131`; `build-once.patch` in #3932 | no: same kernel, one construction instead of two or three | candidate; refused blocks 0.74 / 0.77 of planning time (four workers), 0.79 median of 8 blocks (one core) |
| **C. Widened admission**: Open takes blocks above 0.27 n retained rows | #3935 commit `65707c1702` (0.33 n); `cap-030.patch` in #3932 (0.30 n) | yes | undecided at 0.30 n; contested at 0.33 n |

| **D. Early decline in the settle**: a block of long runs is declined before its pages are deferred, instead of being searched again for every page | #3935 commit `f19050c1c6` | no | repair of a defect already shipped, which the 0.27 n cap hid; `runs` 26.7 ms on the VM against 28.4 shipped and 70.0 with C alone; CI not yet read |

All timings are from VMs or CI. None is an i9 result, and none moves Wikidata x4.

**Withdrawn, not a candidate.** #3928's first version also admitted blocks with m <= min(0.31 n, 2 x records). CI read `runs` at 4 threads 1.405 [1.358, 1.452], RSS +14%, and it was removed. `bench-admission-rows-i9` (`e5ddc83c`, branch `research/unit-price-drift-i9`) tests that arm: do not queue it. Its 0.905 on the first chunk is not a result of #3928 as it stands.

**The same regression reached #3935, and has a repair.** The withdrawn bound admitted a `runs` block that 0.27 n refuses, so 0.27 n < m <= 0.31 n and a 0.33 n cap admits it too. CI then measured it: with C alone, `runs` at 4 threads was 51% slower [48.9, 53.0]. The cause is the settle's repeated search, which D removes and B does not. **C must not be merged without D.** D changes the evidence against #3928's bound but does not reinstate it: that arm stays withdrawn, and reopening it would need its own registered test with D in the base.

**What the i9 recipe can separate.** `bench-one-construction-i9` was amended before any run: `one` is B, and `both` is now B, C and D together. Its result can adopt or reject that bundle, not price C or D alone. Its `runs.bz2` is a different file from CI's, so CI's `runs` cells remain a separate gate.

**0.33 n is also contested by #3932**, which stopped caps of 0.33 n and up with build-once on one core (held-out blocks from 0.30 to 0.33 n: median 0.976, worst 1.47). #3934 found Open faster on all 21 refused blocks of the first 1,200, and #3932's census puts the refused Wikidata blocks between 0.270 and 0.302 n. The two agree there; #3932's losses are in other data above 0.30 n. 0.30 n passed every per-block condition and failed its frozen corpus-total rule, so it is undecided.

**Do not add the gains.**
- The withdrawn bound, 0.30 n and 0.33 n all recover the same refused blocks: 21 in the first 1,200 distinct blocks, 32 in 3,532. That is one prize, about 1.5% of one-core block time over the 3,532 (3.4 to 3.5% over the first 1,200).
- #3932's 0.50 and 0.64 are B and C together. Only its 0.79 is B alone.
- B's two measurements are one mechanism measured twice, not two savings.
- A's saving includes scans of blocks that are then refused. C changes which blocks those are, and #3935's first commit also stops counting a refused block twice, so A's figure does not carry over to a tree with B or C.

**Order.** #3932 and #3934 each append a row to `frontier/dead-ends.tsv` and conflict there: whichever merges second takes both rows, gets a new head and needs its checks on that head. A and B do not depend on C. If C fails its rule, `eabed7b131` stands alone under its own, and D remains a safe repair to judge apart. `open-build-once` (#3932) and `one-construction-a-block` (#3934) are cards for the same production work on the same paths: consolidate them once both are on master, before either is claimed.

**What's next:** the continuations `decoder-composition--unit-price-drift--merge-3928`, `decoder-composition--shared-cache-residual--merge-3932-66c76940`, `decoder-composition--capture-refusal-reuses-construction--integrate-3934` and `--review-i9-recipe-2`, `open-build-once--consolidate-cards-2`, `one-construction-a-block--decide-commits`. Where a continuation names an older head of #3934 or #3935, the heads above replace it.
**Caveats:** a reading of four PRs, not a replication.
**Incidents:** 2026-12-23T105200Z-226b39 (the overlap the claim check did not see)
**Utility:** 2 | keeps a withdrawn arm and one shared prize from being counted as separate gains
