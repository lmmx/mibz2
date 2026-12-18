claim: explore--projected-ideas
by: claude-code
outcome: done
evidence: docs/journal/2026-12-18-projected-ideas/README.md; research/explorations/projected-ideas/ (findings.tsv, results/*.tsv, xform/, bwtsearch/); frozen rule FROZEN.md at 867547ce before its one measured run; recordings at master 9a5bb2f5 on corpora/wikidata.bz2 (82f65ace)

**What was asked:** owner direction: ideate in three lanes (full decode, concurrency, a different deliverable), screen at least twenty ideas with the cache-distillate projectors before anyone builds them, and journal the table and the top three survivors.
**What I found:** 21 ideas, 18 killed with numbers. Three survive, and none is a faster kernel:
- **c1** consume each block on its worker; there is no fresh whole-output destination. At 10 workers the model's DRAM traffic falls from 3.36 to 0.89 bytes per output byte (47.2k → 12.5k lines a block), and the fresh destination's page faults go too.
- **b6** remove construction's fill of the output buffer under c1. The worker touches 1,260 KiB instead of 1,732, and at 10 workers traffic falls to 1.1k lines a block.
- **b1** admit at most k workers to the walk at once (provisional). The walk makes 14.7 L3 accesses per 1k instructions, construction 2.1.

The kills:
- **Walk-only ideas all stay under a few percent of a decode.** The best is two blocks walked in one thread, at −22.6% of the walk's memory time.
- **Program tape as the deliverable.** It has 0.127 entries per output byte, but CRC on the tape costs 1.87 ns/B against 0.075 measured for settlement.
- **Backward-search counting.** It costs 0.863 × decode_block, against a frozen bar of ≤ 0.5. The counts are exact.

Corrections:
- **Construction's stores are 38% of its accesses, not 61%.** Valgrind splits `rep stos` into bytes, and 1.34M of 2.25M recorded stores are two fills.
- **The walk's unpriced fixed cost per byte is about half settlement.** Settlement takes 36.5 µs a block on the VM, 23.6 µs of it CRC.

**What changed:** new research/explorations/projected-ideas/ (xform, a generic log-to-log transform tool with no mibz2 dependency, kept out of research/projectors because cache-distillate holds that path); the journal entry. No src/, gate or queue change.
**What's next:** the i9 experiments in the journal's last section. c1's counter run comes first, and fits beside the queued bench-reuse-output-slab-pool-i9 after the #3653 API decision. b1 needs the L3 latency-against-active-cores probe before any pool change.
**Caveats:** projections, not measurements, except c4, c5, c6, the tape census and the settlement price (VM). Fresh-output traffic is an upper bound, because the model charges a read for ownership where Linux zeroes the page. Dropping a load also cuts its dependence chain, so such bounds were checked against variants that keep the load. Projector cores share no lines.
**Incidents:** none
**Utility:** 2 | a numbered map of what cannot reach 10 GB/s, two corrections to the design facts, and one direction (where the output goes) with frozen figures for the i9
