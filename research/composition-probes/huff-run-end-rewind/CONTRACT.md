# Frozen contract (written before any timing)

**Question.** Can `Huff::decode_run` run its whole four-lookup batches *past* a coalesced
selector run's end and then rewind the reader exactly, replacing the two data-dependent tail
loops, and so cut the 43-59 ns a run priced by `docs/journal/2026-12-19-hot-loop-chain-huffman.md`
without raising the per-symbol cost?

**Mechanism.** The batch loop's only exit is "the run's symbols are staged". The last batch may
stage up to 11 surplus symbols, read with the wrong table. A surplus symbol from a fast entry has
a code of at most 10 bits, so the surplus lengths fit one `u64` as nibbles: mask to the surplus
count, sum horizontally, subtract from the bit position, reload 8 bytes. No loop, no
data-dependent branch. A slow entry (end, `256`, long or bad code) met at or past the run's end
is not decoded: the batch stops there, so nothing outside the run can raise an error or end the
block. No table is added or changed. Tables of single-symbol entries keep production's loop
(50 divides by its 5 steps, so it has no tail).

**Difference from V5-V9 of that screen.** Those kept every lookup inside the run (a tail loop, or
a test a step or a batch). None overran.

**Input.** Every `decode_runs` call of `mibz2::decode` at a3dff72abe (`src/huff.rs`, `bits.rs`
and `block.rs` identical on master 14d53ecf) on Wikidata (431 blocks) and `ab gen` text, runs,
records and random. Odd-numbered Wikidata blocks are held out: variants are chosen on the even
ones, the verdict is read on the odd ones.

**Exactness (void otherwise).** Symbols, `256` positions, result, and reader bit position plus
the live bits both hold, equal to production's on every block, on every truncation tested and on
corrupted inputs.

**Predictions.** Per-run cost falls by 12 ns or more, per-symbol cost within 2%; Wikidata
arm/A 0.90-0.96; text (runs about one group long) at least as large a gain; records and random
unchanged. Callgrind branch mispredictions a run fall by at least 1.

**Decision.** Fifteen interleaved rotated rounds, default and JCC-32B builds. KEEP (port to
production) if in both builds held-out Wikidata <= 0.970, text <= 1.000, and runs, records and
random <= 1.020. Otherwise STOP for this mechanism. At most four variants of the rewind.

**Then, for a keeper.** The same kernel in `src/huff.rs`, its tests, and a whole-decode pair on
this VM; Huffman is about 12% of i9 one-thread time, so the ceiling is about 3% of a Wikidata
decode and the expected gain about 0.5-1%. The i9 decides production value.

## Addendum 1 (after W1/W2 were timed on the even blocks, before W3)

W1 and W2 are exact and not faster (even Wikidata 1.007 / 1.026 default). W1 does cut
mispredictions from 4.0 to 2.4 a run, but it pays them back: the exit still resolves only when
the bit-buffer chain reaches the run's end, the last batch wastes about two lookups, and the
rewind adds about 33 cycles of latency that nothing overlaps.

**W3 changes the mechanism, not the threshold.** The number of batches of a run is fixed *before*
the run from its symbol count and its table's expected symbols a lookup (mean of the table's entry
counts, a prefix code's own model), plus a margin of `a` standard deviations. The loop branch then
depends on a counter, not on the chain: a misprediction resolves while the chain is still
draining, so it is hidden, and the run's end becomes data (the rewind) instead of control. A
shortfall continues with W1's loop; a surplus over 15 symbols rewinds in a loop. Runs longer than
8 groups use W1's loop.
`a` is one of 0.5, 1.0, 1.5, chosen on the even blocks; the decision rule above is unchanged and
the table statistic's construction is charged.

Predictions: 25 ns or less a run (from 42), Wikidata 0.90-0.95, text 0.85-0.95.

## Addendum 2 (after W3's even-block timing: no arm at or below 1.000 on both corpora)

Callgrind shows why: on text the counted loop falls short in about 45% of runs and overshoots by
more than 15 symbols in about 28%, so lookups a group spread far wider than the table's own model.
Before trying a better predictor, bound every predictor with an oracle: arm **W3o** is W3 given
each run's exact batch count, free of charge. It is a ceiling, never a candidate. If W3o does not
reach 0.970 on even Wikidata in both builds, no batch-count predictor can, and the mechanism stops.

## Addendum 3 (after the oracle: W3o is 1.20-1.22 on both corpora, both builds)

A free, exact batch count makes W3 *slower*, so its rewind must be doing harm. Hypothesis: with the
exit no longer waiting for the chain, the surplus-length loads run early. Their address is the
run's end (known in advance), while the batch's symbol stores behind them have addresses that
depend on the chain. Each load that passes such a store and hits its bytes is a memory-ordering
violation and a pipeline clear. (No counters on this VM, so the test is the timing.)

**W4** (the fourth and last rewind) reads the 16 bytes that *end* at the chain's own write
position instead, so its loads cannot start before those stores' addresses are known, and sums
byte lanes. W4 is W1's loop, W4a/b/c the counted loop at a = 0.5/1.0/1.5, W4o the oracle.
Prediction: W4o at or below 0.92 on both corpora. The oracle rule of addendum 2 now reads on W4o.

## Correction (before the rerun)

Addendum 3's premise is void. W3o and W4o took a second oracle entry whenever a run's loop came
round again after a chunk flush, so their counts slid out of step with the runs (Callgrind: 45% of
"exact" runs fell short). The 1.17-1.22 readings are of that defect. Fixed; the oracle rule stands.
