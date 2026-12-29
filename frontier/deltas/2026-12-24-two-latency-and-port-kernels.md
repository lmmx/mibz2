claim: decoder-composition--crc-sparse-frobenius-fold
by: claude-code
outcome: done
evidence: research/composition-probes/crc-sparse-frobenius-fold/ and research/composition-probes/chase-prefetch-under-spelling/ (PREDICTIONS.md frozen before each timing, results/), two rows in frontier/dead-ends.tsv

**What was asked:** a new, materially faster mechanism for fresh `decode_parallel`, distinct from the live work, priced and measured kernel first. Two were taken, the second under `decoder-composition--chase-prefetch-under-spelling`.
**What I found:** both stop. The block CRC can be folded with XORs alone, exactly, but costs 1.06 to 1.09 of the shipped fold on freshly written tiles, and the i9 could gain at most 1.4% of a call. Spelling one block while the next one's chase waits is exact, but costs 1.14 to 1.20 of doing them in turn unless every hop leaves L2 (0.77 to 0.79).
**What changed:** two research directories and two STOP rows. No `src/`, queue or release change.
**What's next:** nothing here is worth an i9 run. After twelve lanes the i9's chase is about 0.98 ns a hop, so latency hiding there has little left to take.
**Caveats:** a VM with a 2 MiB L2 and no hardware counters. Both i9 statements are derived from held prices, not measured.
**Incidents:** both probes first rotated their arms in a fixed order, and two copies of one control differed by up to 20%. Random order fixed it. Other probes that rotate arms without an A/A copy may carry the same bias.
**Utility:** 1 | closes two untried mechanisms and prices what is left in the chase's waits.
