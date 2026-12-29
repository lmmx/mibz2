# The chase hidden under the previous block's spelling: question, rule and predictions

Written before any timing. Investigation `decoder-composition--chase-prefetch-under-spelling`.

**Mechanism.** The chase waits for caches; spelling mostly computes. One worker already holds block k's finished code
tape when it reaches block k+1's chase. Step L lanes of block k+1 by one hop each, prefetching every lane's next link,
then spell a group of L codes of block k while those lines arrive, and repeat. Lane state lives in memory, so L is not
bound by registers. Neither the hops nor the codes change. `big-leaps` L14 fused MTF into the chase inside one
out-of-order window and lost; here the waits are covered by explicit prefetches, and the partner is spelling.

**Ceiling, from the cost map.** The chase cost 152.3 ms of CPU on x4 at ten threads (`par_fused_stages`), less the 4.41%
of the 109.1 ms call that twelve lanes saved (`pf_r7b`): about 104 ms, 0.98 ns or 4.8 cycles a hop over 106.27 M hops.
A hop with its state in memory is about nine micro-ops, 2.25 cycles. If it hid every wait and interrupted spelling for
nothing it would save 55 ms of CPU, 5.5 ms of a 137.8 ms call: **4.0%**.

**Test.** Links, dictionaries and roots captured from the production decoder, 40 evenly spaced Open blocks of Wikidata x1
and 40 of the distinct chunk c00. Same page-free lane bookkeeping and the same spelling body in every arm.
Control: twelve register lanes (`run_out_u16_const_bits`' step), then spelling. Candidates: L = 12, 16, 24, 32.
Link placement: natural (L2 here), and spread one link a cache line (about 7 MB: every hop leaves L2).

**Rule.** All tapes and spelled bytes equal, or stop. Continue to a decoder build only if one L takes at most 0.90 of the
control's chase plus spelling when spread, and at most 1.02 at natural placement. The i9 sits between the two
placements. Otherwise STOP.

**Predictions.** Natural: 1.15 (1.02 to 1.35). Spread: 0.88 (0.70 to 1.05). Best L at spread 24.
