# R4 offset-rule-visits: bookkeeping-free visit skipping (offset rules a0/a1, S_B)

State: SKELETON (checkpoint 0, 2026-12-24). Build-free. Scripts and raw outputs: `rounds/R4/offset-rule-visits/`.

## Question

R1 visit-lower-bound (and its check) left three items UNDECIDED: the block-tailored offset rules a0 / a1
(retained sets of (run class, offset-in-run) keys containing every LZ77 phrase-start row S_A) and stepping for
the classic-LZ77 literal rows S_B without time bookkeeping. Changed premise for R4: a rule that lets the chase
compute the NEXT retained row's D-rank (or skip k visits) from the CURRENT visit's band record and offset alone,
with no stores, no per-visit lookups beyond what Open loads, and no oracle. Decide a0, a1, S_B under it.

## Plan

1. Reconstruct a0, a1, S_B exactly from R1 scripts (analysis.py, analysis2.py, gaps2.py, price_*.py).
2. Formalise the bookkeeping-free class (state = band + offset; transition = function of the band record and
   offset only) and its exactness law (translation of the band image = rigid co-travel); counterexamples.
3. Count on fresh blocks (fit + held-out, not R1's 20 or R1 cut-orbit's 23): rigid bands, chain lengths,
   visits removable, a0/a1 coverage when the class set is learned without the oracle (fit -> held-out).
4. Charge per-visit realised work (P9/P9.3 interval-walk prices) and construction; decide.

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
