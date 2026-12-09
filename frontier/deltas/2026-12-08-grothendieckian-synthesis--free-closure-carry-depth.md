claim: grothendieckian-synthesis--free-closure-carry-depth
by: claude-code
outcome: done
evidence: research/synthesis/free-closure-carry-depth/ (README.md, carry_depth.rs, check_small.py, summary.py, data/)

**What was asked:** `take one`, preferring journal swarm task T12 (carry depth in synchronous rounds) in docs/journal/2026-12-08-routing-and-spelling. Run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact.** On 5,350 small single-cycle columns the probe's free steps and collapsed final geometry equal `wake_rule_check.closure_global`, and its rounds equal `rotation_family_check.free_rounds` (global rescan each round), so the Proposition 4 queue misses no free corner. The 18:01Z split rotation family gives 2k steps in k + 1 rounds. On the 233 Wikidata blocks the free steps total 13,584,524 (the 17:01Z figure), every block ends quiescent, and the debug build's assertions hold.
- **Shallow bulk.** 50% of each block's free moves by round 2, 90% by round 5, 99.1% pooled by round 8, flat in n.
- **Serial tail.** Rounds per block 20–230 (median 42). The longest carry (8–221, median 22) slides a single wide band in 232 of 233 blocks, eaten by a different narrow band each round (block 210: width 237, 221 partners of width 1–3).
- **Scaling.** Not log n (at fixed text the median grows as about n^0.31, 7.1 rounds per doubling, block sizes 100k–900k), not ρ (78–96 on every block; its 0.45 correlation runs through r), not n/r (correlation −0.58). Grouping one band's consecutive wins as one step gives 11–35 (median 16), nearly flat in n (exponent 0.05).
- **Draw order.** Descending draw: rounds within 3 on every block; the longest carry and the grouped depths depend on the draw (maximum carry 221 against 125).
**What changed:** research/synthesis/free-closure-carry-depth/, this delta, one outcome line in the programme claim. No decoder, timing or queue change.
**What's next:** certify a carry's partner landings up front, so that the carry runs as one batched (prefix-sum) step and the synchronous depth falls towards the grouped depth; T19 reruns this census on the reduced exchange.
**Caveats:** counts only; a descriptive census without a frozen decision rule; the grouped depths are accounting along measured chains, not an implemented batch step; the block-size sweep recompresses 36 MB of the same corpus with bzip2 -1 to -9, so it varies n at fixed text, not across texts.
**Sensed:** CODE RED #2253 (external, needs repo-write) not independently takeable.
**Incidents:** none
**Utility:** 3 | Answers T12 directly and locates where round-synchronous lanes lose to a sweep: one-band carries.
**Enjoyment:** 4. **Strain:** 1.
