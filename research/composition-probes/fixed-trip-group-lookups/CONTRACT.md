# Frozen contract (written before any count or timing)

**Question.** Production takes up to three symbols a lookup, so how many lookups a 50-symbol group
needs is data, and every coalesced run ends in data-dependent loops. Can the schedule instead be
made fixed: 25 lookups of *exactly two* symbols for each group, chosen per table from its code
lengths? Then store offsets are constants, refills are fixed (five lookups each), there is no
symbol count and no tail, and the only loop count (groups in the run) is known before the run.

**Mechanism.** The production table built *without* its triple pass is already the exact-pair
table: an entry of count 2 is a whole pair. Nothing is added to the cache and one construction
pass is deleted for a table so chosen. A pair longer than 10 bits (an *overflow*) takes one branch
and a second lookup; long codes, `256`, the end and bad codes keep production's slow path.

**Not a repeat.** #3723's V1-V9 keep variable-count lookups; the rewind (#3971) overruns and
undoes; `selector-boundary-price` holds the two-table bridge and the causal price of a boundary;
`huff-stride-table` widens the stride; `symbol-counted-jumps` computes positions with vectors.
Here the boundary is made to coincide with a lookup boundary on every group.

**Step 1, counts.** On all captured blocks (Wikidata 431, `ab gen` text): production's exact
lookups and slow entries, by simulating `decode_run`; the fixed schedule's lookups and overflows
at exactly 1, 2 and 3 symbols and roots of 10, 11 and 12 bits; the runs and groups concerned.
Price a lookup at the chain's 7 cycles. Charge an overflow 7 cycles for its lookup and 15 for its
misprediction. The production price a run is `7 * lookups + X`, X fitted so the total equals arm
A's measured time on this VM: the most any run-end mechanism could remove.
STOP without building if, with the choice of schedule made by an oracle per table, the fixed
schedule's price is above 0.970 of production's on Wikidata.

**Step 2, only if step 1 passes.** One kernel F and at most three variants of the selection rule
or the overflow step, in the copied-kernel screen of #3971. Selection must use only code lengths
and is charged. Even-numbered Wikidata blocks choose; odd-numbered decide. Symbols, `256`
positions, result and bit position must equal production's on every block, truncation and
corruption tested. Fifteen interleaved rotated rounds, default and JCC-32B builds. Construction is
timed with the decode for both arms. KEEP (port to `src/`) only if held-out Wikidata <= 0.970 and
text <= 1.000 in both builds. Otherwise STOP.

**Scale.** Huffman is 139 of 994 core-ms in the i9 per-block profile of the 0.5.35 cost map (14%),
so 0.970 of it is 0.4% of a decode. VM cycles are not i9 cycles.

## Addendum (after step 1 and the first timings)

- *Scale, corrected.* The cost map's 0.5.35 stages sum to 1,093 core-ms, not 994, so Huffman is
  12.7% and the bar is 0.38% of a decode.
- *Step 1's fitted X was inflated.* It used one screen reading (67.4 ms for Wikidata) from a slow
  spell of a noisy VM; the sum of per-block minima is 43.0 ms. The rule passes on either (0.633 and
  0.946 with a 10-bit root), so step 2 went ahead. Both tables are kept.
- *Variants used: two of three.* F handles an overflow out of line, G inline. Thresholds of the
  selection rule were swept on the even blocks. The third was not spent: the per-group fit shows no
  wider root could pass.
