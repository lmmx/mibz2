claim: decoder-composition--shared-cache-residual
by: claude-code
outcome: done
evidence: research/composition-probes/shared-cache-residual/ (README.md, PREDICTIONS.md, results/), base 0164e72d; i9 bundles read: direct-prefault-128k-i9/run-20261222T203020Z, decode-into/run-20261223T021718Z

**What was asked:** find a cost the current model does not explain, and change what the decoder does about it.
**What I found:** the benchmark Wikidata corpus has no full block on the fallback walk; 3,532 distinct blocks have 32, refused at 0.270 to 0.302 n retained rows by a cap of 0.27 n from November. They cost 2 to 3 times Open. The decoder also builds Open up to three times for a block whose program capture is declined. Walking the construction it already has costs 0.79 of shipped on such blocks (median of 8). With the cap at 0.30 n, 11 held-out refused Wikidata blocks go from 53.2 to 26.5 ms.
**What changed:** the record and two patches; the claim `open-build-once`; one dead-ends row (caps of 0.33 n and up). No `src/` or queue change.
**What's next:** `open-build-once`: production PR, then an i9 run with both arms. Separately, the chase takes 4.4 times the L2 read misses a block on distinct data in a cache model, and the cost map prices every hop alike; per-stage counters on the distinct corpus would price it.
**Caveats:** one VM core and a cache model. No whole-call gain is shown: the four-worker A/A reads 0.951. The 0.30 cap failed its frozen round 5 rule on two corpus totals that instruction counts say are noise, so it is undecided. About 1.5% of one-core block time over all 3,532 blocks, 3.5% in the first 1,200.
**Incidents:** none
**Utility:** 3 | a routing miss on real Wikidata that the benchmark corpus hides, with an exact fix ready to test.
