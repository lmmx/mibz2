# Where Open's refusals are in the dump: predictions and rules

Investigation `decoder-composition--difficult-block-fallback`, 24 December 2026, source `8cc3954e`.

## Seen before this file was written

Round 0: 24 windows of 4 MB at `(2i + 1)/48` of `latest-all.json.bz2` (104,581,008,988 bytes, 23 December
2026, ETag `6b2c00bb-1859838e5c`). 1,975 full blocks, 1.78 GB decoded: **Open takes all 1,975.** The largest
retained-row ratio is under 0.25 n. The refused blocks of #3932 and #3935 (32 of about 2,680 full blocks) all
come from the first bytes of a dump.

## Round 1, frozen here before its download

72 new windows of 3 MB at `(2j + 1)/144` of the same file for j = 0..71, keeping only bytes no round 0 window
holds; and the first 60 MiB of the file, as the earlier records used. Every whole block, exact counts.

| | quantity | prediction | interval |
|---|---|---|---|
| P1 | full blocks refused in the 72 windows | 0 | 0 to 6 |
| P2 | full blocks refused in the first 60 MiB | 25 | 15 to 40 |
| P3 | refused blocks' share of one-core block time over rounds 0 and 1 | 0 | 0 to 0.4% |
| P4 | mean retained rows / n, windows (round 0 not computed yet) | 0.13 | 0.11 to 0.16 |

Other real dumps, four windows of 3 MB each (`enwiki` articles XML, `truthy` N-Triples, lexemes JSON), to say
where the fallback does carry weight. No prediction; described, not judged.

## Rule

- **Budget.** Take the exact one-sided 95% upper bound on the refused share of full blocks over both rounds'
  windows, times the measured cost ratio of a refused block to an Open block. Under 1% of block time: no
  mechanism that acts only on refused blocks has a Wikidata budget, whatever its speed. **STOP** that family on
  Wikidata, and say what the prefix corpora cannot be used for.
- At 1% or more: build the cheapest fallback and carry on.
- **Blocks that barely pass** (0.20 n and up): price every cost that only they pay (scan, capped first pass,
  replay). Under 1% of the windows' block time: STOP that too. Otherwise prototype its removal.

## Round 2, added after round 1 was read and before its download

Round 1 read 0 blocks over the cap in 72 windows (P1 to P4 all inside their intervals). The frozen bound counts
blocks as independent, and neighbouring blocks are not. So: 192 more windows of 1 MB at `(2k + 1)/384`, shifted
past any earlier window they touch. Prediction: 0 windows with a block over the cap (0 to 2). Read as a bound on
the share of *windows* that hold one. It changes no verdict by itself: if 3 or more windows hold one, the
independence reading fails and the STOP is withdrawn.
