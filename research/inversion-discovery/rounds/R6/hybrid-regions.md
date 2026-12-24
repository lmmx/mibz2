# R6 hybrid-regions: run-level routing of BWT regions to the cheapest exact decoder

Status: CHECKPOINT 0 (skeleton), R6 inventor "hybrid-regions", 2026-12-24. Build-free (Python 3 + numpy on
captures; core Lean for the seam-composition law). Scripts and raw outputs: `rounds/R6/hybrid-regions/`.

## Question
Every decoder so far applies one mechanism to the whole block. Changed premise: a router computable in O(1)
per run from runs alone (byte class of the run and its neighbours, width, MTF rank if available) assigns
each BWT region to one of the already-priced exact decoders (Open bands+tour, plain move-structure walk,
P8/P10 simulation, literal skip-walk, direct thin-row tour without bands), paying explicitly for seams
(where a region's tour enters/leaves another region). Does the best assignment save >= 8.05 ms x1 pf after
seams, and is it more than identifier-core / literal-streaks re-labelled?

## Plan
1. Read prior STOPs (identifier-core, literal-streaks, R4 envelope, construction bound, P9/P10) and the
   census maps; list per-decoder per-unit prices with citations.
2. Define 2-4 run-level classes (byte class of run + neighbours, width).
3. On <= 8 fresh blocks (fit + held-out) count per class: rows, visits, bands, steps, seams.
4. Cost table class x decoder at cited prices (P9/P10 realisation applied), solve the assignment, add seams.
5. Exactness: seam composition law (first-return maps compose across a class boundary).
6. Verdict against the 8.05 ms bar and the reduction test (identifier-core / literal-streaks).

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
