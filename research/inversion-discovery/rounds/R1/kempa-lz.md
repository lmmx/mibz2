# R1 kempa-lz: sublinear BWT -> LZ77 / SA-sample machinery, priced on Wikidata parameters

Status: SKELETON (started 2026-12-24 ~16:05Z). Build-free. Owner of this file: kempa-lz inventor.

## Question
Kempa (SODA 2019, arXiv:1712.04886) converts the RLBWT to LZ77 in O(n/log_sigma n + r polylog n);
Kempa-Kociumaka give further results (BWT runs, string synchronising sets, compressed SA construction).
Extract the core subroutine(s) that would produce what a copy decoder needs (SA samples at run
boundaries / phrase ends, with ranks), count their exact operations on our parameters
(n ~ 9e5, r ~ 6.5e4 per block; data-dependent quantities measured on captured blocks), price them with
the price sheet, compare with #4007's 0.35 probes/row. Deliver a scoped price bound or a simplified
variant that clears the budget (central obstruction: phrase-end ranks without the chase < 85.7 ms).

## Plan
1. Read map/literature.md (done), map/prices.md, stops-ledger (#4007 entry), lf-text-anchors README/THEORY.
2. Extract Kempa 2019 s5.1 (SA sampling by LF^tau from the sentinel), s7 (RLBWT -> LZ77), and the
   synchronising-set subroutine; write each as an exact operation list.
3. Measure the data-dependent quantities on 6-12 captured blocks (numpy).
4. Price with cost-map / hole pricer / measured primitives only.
5. Verdict + most informative next step.

## Mechanism (exact)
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
