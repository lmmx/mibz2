claim: decoder-composition--deferred-lf-origin
by: codex
outcome: partial
evidence: [candidate 942c8ac8](https://github.com/lmmx/mibz2/tree/942c8ac8fea3a48472d4c6d92b5467798ee5cfc4/research/composition-probes/deferred-lf-origin), [derivation, builds and raw rows](../../research/composition-probes/deferred-lf-origin/README.md), [review](../../research/composition-probes/deferred-lf-origin/SAFETY.md), [transfer rule](../../research/composition-probes/deferred-lf-origin/TRANSFER.md)

Move-to-front now carries each letter's next two-byte LF code. Advancing it
also counts that occurrence. A single correction per page applies C and
the alphabet map when known. No byte column or second histogram lookup.
Deferring origins alone missed. Putting the counter in the list still
lost time on group upkeep. Restrict a loop to one 64-move group and tile,
maintain the SIMD endpoints in registers and rotate only at boundaries.

71 held-out blocks, all 63,200,162 links and raw bytes matched. Full
locked BzReader, 0.5.30 at a206616f, Xeon 8573C VM, eight implementations,
24 paired rounds. At 1T random and records wall ratios to stock .636
[.619,.654] and .603 [.584,.624], CPU .632 and .609, RSS .758 and .747.
Against #3510 plus #3513, wall .904 [.874,.935] and .817 [.756,.883].
At 4T wall .782 [.705,.867] and .781 [.739,.824] against stock. No
resolved 4T wall advantage over the closest two-byte control. No resolved
Wikidata or text effect. The simpler grouping controls missed their test.

64 SHA-256 preflights, 1,536 timed runs, 2,274 complete error/output
comparisons per arm in the five-build check, 58,866 fuzz cases on fused,
targeted Miri, ten negative controls and release library checks. External
four-arm wiring exercised. The registered i9 comparison needs independent
B5 and queue-fitness review. No ready signal, adoption or primary claim.
