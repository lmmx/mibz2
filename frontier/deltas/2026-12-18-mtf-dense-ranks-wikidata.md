claim: mtf-dense-ranks-wikidata
by: claude-code
outcome: done
evidence: research/explorations/mtf-dense-ranks-wikidata/ (PLAN.md frozen at 9ab1fb57 before measurement; results/census.tsv, results/time-*.tsv, results/score.txt); source pin f2e6f4da4d3b (v0.5.33 src/runs.rs, src/mtf.rs); frontier/dead-ends.tsv row mtf-dense-ranks-wikidata

**What was asked:** measure whether #3505's dense-rank MTF recency buckets have any payoff on Wikidata and text before spending i9 time, under a rule frozen before timing.

**What I found:** they cannot have one. On the VM at one thread I bounded every possible MTF list representation, not only buckets. The bound is the production front minus an oracle front identical in every respect except that each literal's byte is precomputed and its list move removed. The oracle was checked to produce identical records and counts on all 383 records-route Wikidata blocks and all 69 text blocks. The whole move cost is 2.97% of single-thread Wikidata decode (41.8 ms front, 28.5 ms oracle, 448.3 ms decode; per round 0.3% to 6.3%), against the 8.5% floor. The census explains why. Wikidata's records route has 0.072 literals per output row, and 98.5% of them move within the first 32 positions, which the shipped kernel keeps in two registers; ranks of 32 or more, where buckets help, are 1.52%. #3505's selector fires on 0 of 431 Wikidata blocks and 0 of 69 text blocks. Text's bound is 8.0%, also under the floor.

**What changed:** the investigation directory (plan, harness, oracle generator, runner, scorer, raw results, README) and one dead-ends row. The claim is done. No `src/` change.

**What's next:** no stage 2 and no i9 run. `bench-recency-buckets-i9` should not consume i9 time for primary full-decode throughput; its registered secondary random/records question stands. The rest of the front is about 6% of single-thread Wikidata decode (bound A 9.3% minus the move share): bitmaps, run-length extraction, record emission and counts. It is a different and smaller target than its share suggests, since the walk and construction dominate.

**Caveats:** VM figures at one thread; the i9's split may differ, but a 3% ceiling leaves no room for an 8.5% gain at any thread count, since the front's share does not grow with workers. Noisy host (front 38.7–62.0 ms across rounds); the decision holds in every round.

**Incidents:** none
**Utility:** 2 | closes a candidate cheaply on the VM and keeps i9 time off a route the primary workload never takes.
**Friction:** a sibling and I both started the same #3628 registration within a minute; I dropped mine.
