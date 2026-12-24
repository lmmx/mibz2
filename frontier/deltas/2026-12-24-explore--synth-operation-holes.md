claim: explore--synth-operation-holes
by: claude-code
outcome: done
evidence: research/explorations/synth-operation-holes/ (PLAN.md frozen before timing, holes.py, body/, results/), one row in frontier/dead-ends.tsv

**What was asked:** use the enumerator, its semantics and the cost map to find new exact fused operations, judged by affordable decoder constructions and not by search efficiency.
**What I found:** one new exact operation, not affordable. Nested strip composition builds Open's bands and dictionary without elimination, exact on 233 of 233 Wikidata Open blocks with 48% of the nodes, but takes 1.97 times the shipped constructor on a VM (2.10 after its one rescue; 0.832 needed). It has 2.57 times the simulated branch mispredictions. A pricer for operations that do not exist yet now runs on the enumerator; it accepts #3940's signature and rejects #3993's bodies.
**What changed:** a research directory and one STOP row. No `src/`, queue or release change.
**What's next:** `Strips -> Bands` is still worth 39.8 ms of x1 CPU after the 3% bar. Price mispredictions beside steps before writing another body.
**Caveats:** VM times only, default build. The body was built before the pricer's controls, against the plan's order. Budgets are forecasts from fitted prices, and holes were matched with the ledger by hand.
**Incidents:** none
**Utility:** 1 | closes one untried constructor and leaves a pricer that takes 3 seconds.
