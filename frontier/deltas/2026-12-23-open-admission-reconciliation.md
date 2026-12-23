claim: none
by: claude-code
outcome: done
evidence: PRs read at 13:05 UTC: #3928 `02b0e48e9ef883820a884c2000bf6d149c58f826`, #3932 merged as `1d54b2b5450b3afba2aab4a9285c6a3843b4293d`, #3934 `d9fca61d96ada5b8d8ef2577341d9b723ea03ec2`, #3935 `1660596dd9142a2858cdec425bf8b9adf2cd647d`; incident 2026-12-23T105200Z-226b39; no new measurement

# Four mechanisms behind the Open admission findings of 23 December

Three investigations met the same two costs from different questions. Their results are four independent mechanisms. Judge, measure and merge each apart.

| mechanism | where | changes a block's route | state |
|---|---|---|---|
| **A. Route-preserving count**: one vectorised count before admission replaces the run-by-run scan | #3928 | no | candidate; instructions 0.944 on the first distinct chunk, 0.995 on Wikidata x1; wall time within noise |
| **B. Build-once fallback**: a refused capture walks the construction already built | #3935 commit `eabed7b131`; `build-once.patch` in #3932 | no: same kernel, one construction instead of two or three | candidate; refused blocks 0.74 / 0.77 of planning time (four workers), 0.79 median of 8 blocks (one core) |
| **C. Widened admission**: Open takes blocks above 0.27 n retained rows | #3935 commit `925fb4e7c5` (0.30 n, #3932's patch) | yes | undecided until the i9 run; 0.33 n and up stopped |
| **D. Early decline in the settle**: a block of long runs is declined before its pages are deferred, instead of being searched again for every page | #3935 commit `c797168f3e` | no | candidate; repairs a cost v0.5.35 already pays: 60 MB of long runs 89.8 to 53.7 ms (four workers) |

All timings are from VMs or CI. None is an i9 result, and none moves Wikidata x4.

**Withdrawn, not a candidate.** #3928's first version also admitted blocks with m <= min(0.31 n, 2 x records). CI read `runs` at 4 threads 1.405 [1.358, 1.452], RSS +14%, and it was removed. `bench-admission-rows-i9` (`e5ddc83c`, branch `research/unit-price-drift-i9`) tests that arm: do not queue it. Its 0.905 on the first chunk is not a result of #3928 as it stands.

**The same regression reached #3935, and led to D.** An earlier head had a 0.33 n cap without D: CI measured `runs` at 4 threads 51% slower [48.9, 53.0]. The cost is the settle's repeated search, which D removes and B does not. With B, C and D, the VM reads CI's `runs` at 29.9 ms against 30.8 shipped; CI has not yet confirmed it. **Do not merge C without D.** #3928's bound stays withdrawn: D changes the evidence against it, and reopening it needs its own registered test with D in the base.

**0.33 n is closed.** #3932 stopped caps of 0.33 n and up (held-out blocks from 0.30 to 0.33 n: median 0.976, worst 1.47), and #3935 now carries 0.30 n. That cap passed every per-block condition on one core and failed its frozen corpus-total rule, so it is undecided. The refused Wikidata blocks lie between 0.270 and 0.302 n, so one or two stay refused.

**What the i9 recipe separates.** `bench-one-construction-i9` was amended before any run. `one` is B and D, which change no route; `both` adds only C. So C is judged apart, and B and D are judged together. Its `runs.bz2` is not CI's file, so CI's `runs` cells remain a separate gate.

**Do not add the gains.**
- The withdrawn bound, 0.30 n and 0.33 n all recover the same refused blocks: 21 in the first 1,200 distinct blocks, 32 in 3,532. That is one prize, about 1.5% of one-core block time over the 3,532 (3.4 to 3.5% over the first 1,200).
- #3932's 0.50 and 0.64 are B and C together. Only its 0.79 is B alone.
- B's two measurements are one mechanism measured twice, not two savings.
- A's saving includes scans of blocks that are then refused. C changes which blocks those are, and #3935's first commit also stops counting a refused block twice, so A's figure does not carry over to a tree with B or C.

**Order.** A, B and D do not depend on C. If C fails its rule, commits `eabed7b131` and `c797168f3e` stand under the rule for `one`. `open-build-once` is the single claim for this production work; the duplicate card is gone from #3934.

**What's next:** the continuations `decoder-composition--unit-price-drift--merge-3928`, `decoder-composition--capture-refusal-reuses-construction--integrate-3934` and `--review-i9-recipe-2`, and `open-build-once--decide-3935`. Heads named above replace older ones in their text. `open-build-once--consolidate-cards`, `--consolidate-cards-2` and `one-construction-a-block--decide-commits` are moot.
**Caveats:** a reading of four PRs, not a replication.
**Incidents:** 2026-12-23T105200Z-226b39 (the overlap the claim check did not see)
**Utility:** 2 | keeps a withdrawn arm and one shared prize from being counted as separate gains
