# Frozen comparison contract (written before the 15-round timed runs)

- Question: does any of V1..V6 shorten `Huff::decode_run`'s time against the verbatim copy A
  enough to justify a production port?
- Input: every `decode_runs` call of a single-threaded `mibz2::decode` at a3dff72abe on
  `corpora/wikidata.bz2` (SHA-256 82f65ace…, 431 blocks, 24,978,868 symbols; a superset of
  the 233 Open blocks, since every block is Huffman-decoded) and `ab gen` `text.bz2`
  (SHA-256 2329ab0e…, 52 blocks, 18,443,704 symbols), captured by `capture.patch`.
- Exactness (void otherwise): symbols, symbol-`256` positions, end reader state (`pos`, `buf`,
  `live`) and result equal to A on every block of both corpora, before timing.
- Timing: 15 interleaved, rotated rounds after one warm-up round; a round runs each arm once
  over every block of the corpus; the statistic is the median over rounds of arm/A.
  Builds: default release, and `-C llvm-args=-x86-branches-within-32B-boundaries`.
- KEEP if, in BOTH builds: Wikidata paired median <= 0.970, text paired median <= 1.000,
  and the arm's multi-batch loop has no more stack references than A's. Otherwise KILL.
  (0.970: the 5-round pilots showed per-round arm/A ranges of about +-3-5%.)
- Whole-decode translation for a keeper: Huffman is 12% of i9 single-thread decode
  (17 December profile); a step gain g translates to about 0.12 g at 1T.

## Addendum (written after the V1-V6 15-round runs, before V7-V9's)

V7-V9 were written after the cost model (`cost-model-wikidata.txt`) priced each coalesced run
at about 43-59 ns on Wikidata. They are judged by the same rule as V1-V6 (15 rounds, both
builds, KEEP iff Wikidata <= 0.970 and text <= 1.000 in both), with one exactness change:
their refill schedule differs from A's, so the end reader state is compared as bit position
plus the live bits both hold (`same_bits`), not `pos`/`live`; symbols, `256` positions and
result are compared exactly as before. Their batch stack references are reported from the
dynamic audit; the spill clause applies to their fast batch.
