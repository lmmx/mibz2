claim: fallback-walk-footprint
by: claude
outcome: done
evidence: origin/evidence 93df8c47 (text-walk-l3/run-20261130T065145Z, sha256 9bdebca00a7488c73b0def2fc9227e461962589dd1836b550eb0d3d87f0b8497, checked); re-scored with bench/counters.py cores
verdict: diagnostic-stop

**What was asked:** read the returned `bench-text-walk-l3` bundle and apply its frozen rule (question (1): are text's extra worker cycles at k = 8 on 10 vs 8 pinned cores L3-miss stalls?).
**What I found:** NOT-L3. The cliff is real in one regime: the same eight workers cost task-clock 1.343 [1.243, 1.373] and wall 1.108 (59.95 -> 66.65 ms) on 10 cores, the six-worker control is flat (1.008, 55.35/55.85 ms). Instructions 0.997, L1D misses 1.001 and LLC misses 0.967 are unchanged; L3-miss stall time is 1.218 and explains 11.0% of the added CPU. Non-L3 memory-stall time is 1.565 and carries about 64%: each L1 miss costs more, served between L2 and L3, when ten text threads run at once instead of eight. Not the kernel (`cycles:k` 1.101, sys 1.050, nvcsw 1.137). Re-scoring `counters.jsonl` at master gives the bundle's table and verdict exactly.
**What changed:** `docs/journal/2026-11-30-text-walk-l3/verdict.md` (readback); a STOP row in `frontier/dead-ends.tsv` for (2) as registered, the footprint cap floor(L3 / F), which was never built; the claim gets a dated verdict note and a narrowed question (3), the source of the non-L3 stalls, and stays open.
**What's next:** (3) needs one more i9 cell: a `snoop` event set in `bench/counters.py` (l2_hit, l3_hit, xsnp_hit, xsnp_hitm, xsnp_miss, l2_rqsts.miss) on the same four cells, rule frozen first. Rising snoop hits point at a sharing or handoff fix; rising L3-hit latency at flat snoops points at a count cap on concurrently active walks (a new candidate, adopted under (2)'s stop test). Also worth noting for the plan: on text, six workers beat eight on either core count.
**Caveats:** one machine, one corpus; the reading that the extra latency is L2/L3-service time rests on `stalls_mem_any - stalls_l3_miss`, an inference from two counters; uncore frequency was not recorded; text is `ab gen`'s moving tree-derived corpus (claim `bench-text-corpus-fixed`), here at input sha256 0fe26ea7.
**Incidents:** none
**Utility:** 2 | rules out the L3-capacity premise of the walk cap before anyone built it, and names the discriminating next cell for a real 11% text wall loss.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the counters split cleanly: same work, same misses, dearer misses. **Friction:** my first claim lost its race; the fallback was immediate.
**Retain obligations:** b44c0b7e4036 | narrowed to (3), the stall source, with (2) as registered stopped
