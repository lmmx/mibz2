# R5 inventor: parse-vs-ranks (an LZ-type parse chosen against forced phrase-end selects)

Status: SKELETON (checkpoint 0). Build-free. Scripts and raw outputs: `rounds/R5/parse-vs-ranks/`.

## Question
R1 phrase-end-ranks (IMPOSSIBILITY, scoped) priced chase-free arithmetic resume at >= 2.24 z forced selects
(13.07M x1, min(H_in, T_in) per copy on the greedy LZ77 parse) = 17.4 ms pf at the L2 MLP price, against the
10 GB/s Links->Output ceiling 11.07 ms. Its check (point 4) left untested: a parse optimised against
min(H_in, T_in) rather than z. Changed premise: choose the parse (source occurrence per phrase, phrase
boundaries moved within slack) to minimise forced selects. Does any rule move forced selects below 11.07 ms
(<= 8.3M x1 = 0.55 r at 1.33 ns), and is there any acquisition route within the oracle-price-list allowance
(8.83 ns/run pf break-even, 4.76 ns/run for 10 GB/s)?

## Plan
1. Re-derive the forced-crossing law (Lemma X) for a phrase as a function of (target interval, source side),
   and the exact per-phrase minimum over ALL source occurrences (not only the most recent / nearest-in-rank).
2. Count, on 8 blocks (fit + held-out), forced selects for: (a) greedy z-minimal LZ77 with R1's accounting;
   (b) per-phrase best source side (any occurrence); (c) boundary-moving parses: an exact DP minimising
   forced selects (+ stepped bytes) with phrase ends free to move; (d) greedy variants.
3. Lower bound: what fraction of run heads/tails are unavoidably inside some phrase for every parse with
   bounded literals; relation to r.
4. Price phrase-end cost at map/prices.md rows; charge parse acquisition from runs (no free parse).
5. Verdict with scope.

## Mechanism or bound (exact)
(pending)

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
