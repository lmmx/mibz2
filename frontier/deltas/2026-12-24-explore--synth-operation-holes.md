claim: explore--synth-operation-holes
by: claude-code
outcome: done
evidence: research/explorations/synth-operation-holes/ (PLAN.md frozen before timing, holes.py, body/, results/), two rows in frontier/dead-ends.tsv

**What was asked:** use the enumerator, its semantics and the cost map to find new exact fused operations, judged by affordable decoder constructions and not by search efficiency.
**What I found:** one new exact operation, not affordable. Nested strip composition builds Open's bands and dictionary without elimination, exact on 233 of 233 Wikidata Open blocks with 48% of the nodes, but takes 1.97 times the shipped constructor on a VM (2.10 after its one rescue; 0.832 needed). It has 2.57 times the simulated branch mispredictions. A pricer for operations that do not exist yet now runs on the enumerator; it accepts #3940's signature and rejects #3993's bodies. Part 2, aimed at links -> output after fresh output, first touch and CRC: twin copies (copy from the strand on the adjacent rank while every step is twin) are exact and keep the tour's state, but leave 76% of link reads, and the frozen probe screen puts their bookkeeping at 3.21 times the plain chase (71.7 ms projected against 17.6 allowed).
**What changed:** a research directory and two STOP rows. No `src/`, queue or release change.
**What's next:** `Strips -> Bands` is still worth 39.8 ms of x1 CPU after the 3% bar. LZ77 copies (42.5 B a phrase against 7.89 B a visit) would be worth 96.2 ms as a free oracle, but need ranks at phrase ends; a constructor for those must cost under 85.7 ms. Price per-visit bookkeeping and mispredictions beside steps before writing another body.
**Caveats:** VM times only, default build. The body was built before the pricer's controls, against the plan's order. Part 2's frozen pricing scheme omitted per-visit bookkeeping and passed twin copies; the deviation is recorded in PLAN.md, and a screen frozen before timing decided. Budgets are forecasts from fitted prices, and holes were matched with the ledger by hand.
**Incidents:** none
**Utility:** 1 | closes one untried constructor and the decoder-followable copy route, and leaves a pricer that takes 3 seconds.
