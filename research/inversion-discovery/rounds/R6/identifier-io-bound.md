# R6 identifier-io-bound: an I/O floor for the identifier core over any exact decoder and any visit order

Status: SKELETON (2026-12-24, R6 worker "identifier-io-bound"). Build-free (Python + numpy on captures, core Lean).

## Question
RANKING-2 seed W3-1. Lower-bound the cost of producing the 11,467,407 identifier visits (bytes inside GUID/SHA-1
streaks >= 32 B; census-tour 2.2) over ANY visit order consistent with ANY exact decoder, not Open's order. If the
bound holds at L2 cost, RANKING-2 closures 2 (Links->Output) and 3 (ThinQ+Bands->Output) close rigorously for 10 GB/s,
leaving only Runs->Output. Changed premise versus R2 identifier-core: the bound is about the permutation itself
(I/O complexity of permuting, Aggarwal-Vitter / ideal-cache), not a decomposition into classes.

## Plan
1. Measure the randomness of the identifier sub-permutation on <= 8 blocks (fit + held-out): fraction of identifier
   steps whose source and target rows share a 64-B line / 4-KiB page / 256-KiB partition of the smallest table any
   decoder must consult; per-step entropy.
2. State the lower bound (external memory / ideal cache) for producing identifier bytes in text order from
   row-ordered L-side data: Omega(min(N, (N/B) log_{M/B}(N/B))) transfers, instantiated at the i9 hierarchy.
   Argue necessity (information / adversary argument).
3. Convert to ms with cited price rows (random MLP vs distribution passes); take the cheaper.
4. Compare with Links->Output (28.92) and ThinQ+Bands->Output (37.91) caps (RANKING-2 closures 2-3).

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
