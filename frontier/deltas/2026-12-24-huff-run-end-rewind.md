claim: decoder-composition--huff-run-end-rewind
by: claude-code
outcome: done
evidence: research/composition-probes/huff-run-end-rewind/README.md, CONTRACT.md and results/ there

**What was asked:** take one, preferring faster ways to turn the Huffman bitstream into symbols.
**What I found:** STOP. Whole lookup batches can run past a selector run's end and be rewound exactly without a branch or a new table, but it is no faster: the best arm is 0.9962 (default) and 1.0064 (JCC-32B) of production's kernel on 215 held-out Wikidata blocks, against a bar of 0.970. An oracle given each run's exact batch count for free reaches only 0.974 and 0.973, so no predictor of that count can pass. Single rounds range about 5-15% on this VM.
**What changed:** a new probe directory and one dead-ends row. No production code.
**What's next:** nothing on this mechanism. The 19 December per-run price (43-59 ns) should not be read as removable: perfect foreknowledge of run ends recovers about 2.6% of Wikidata Huffman time, about 0.3% of a one-thread decode. Lookups on the 7-cycle chain are about three quarters of the time.
**Caveats:** one Xeon VM, no hardware counters, no i9 run; the clock is estimated from a multiply chain.
**Sensed:** the first oracle readings were wrong (its counts slid out of step after a chunk flush) and led to a void hypothesis; both are kept in CONTRACT.md with the correction.
**Incidents:** none
**Utility:** 1 | closes the run-boundary lead left open by the 19 December Huffman screen
