# R6 completeness-audit: routes outside every closure model, and closures narrower than their claimed scope

Status: CHECKPOINT 0 (skeleton), R6 inventor "completeness-audit", 2026-12-24. Build-free (Python 3 + numpy on
captures, arithmetic, core Lean if useful). Scripts and raw outputs: `rounds/R6/completeness-audit/` only.
sa, lcp, T, isa are ANALYSIS ORACLES (counting only).

## Question
Every closure in R1-R5 (R4 feasibility-envelope families F0-F4 and their IMPOSSIBILITY sub-results, R4
construction-lower-bound model M, R2 lex-phrase-starts model RS + A-IND, R1 visit-lower-bound, R1
compressed-permutation-ops, the stops ledger) rests on an enumeration or a model, not a theorem about all
algorithms. Which exact inversion routes (runs + p -> checked bytes) have a cost NOT bounded by any existing
closure, and which closures claim a scope wider than their model? Candidate classes to examine at least:
(a) order-free output (sorting / merging / distribution passes; external-memory BWT inversion; KP cache-friendly;
multi-way merging of per-bucket streams); (b) non-text-order emission with a late permutation; (c) two-sided
structures (L-side runs and F-side buckets at once, meet in the middle); (d) hybrid region decoders with an O(1)
per-run router and seams; (e) algebraic cycle-structure methods for psi as a product of r translations;
(f) items of map/literature.md s3 not priced by any round.

## Plan
1. Build the closure inventory: for each closure, its model, its claimed scope, and the premise it rests on.
2. For each candidate class (a)-(f): minimal exact mechanism, the closures it escapes and why, a charged price
   sketch at cited rows (P9/P10 realisation applied), verdict.
3. Count only what decides a verdict, on <= 8 fresh blocks per script (fit + held-out).
4. List closure-scope holes; rank uncovered routes by plausible saving; coverage map.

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
