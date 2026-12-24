# R3 adaptive-retained-set: fewer paid visits by a local, run-decidable retained-set rule at P8 prices

State: SKELETON (started 2026-12-24). Raw outputs: rounds/R3/adaptive-retained-set/.

## Question
Under P8 (bands by forward simulation of band-start paths), a visit costs ~3.16-3.38 ns and construction is
sum_B (w_B - 1) dependent steps (~1.15-1.43 ns, conditional) + ~6 ns per band. A global LIMIT knee move loses
(2.7-4.4 extra steps per saved visit, break-even ~2.2). Is there a LOCAL, run-decidable rule selecting
which thin runs to make thick (remove from R) that saves many visits for few extra steps/bands, while keeping
identifier rows retained? Can P8 make the C-thin excision's ~1% predictor unnecessary?

## Plan
1. Read R1 visit-lower-bound, lyndon-cycle-splitting (+check), principal P8 screen.
2. Copy band_sim method; generalise to an arbitrary retained mask R (thick = complement, split at p).
3. Exact per-thin-run marginal: delta visits, delta steps, delta bands, delta long spells when one run is
   removed from R (or a class of runs is removed), at P8 prices.
4. Candidate local rules (F-image inside one F-piece, width>=2 inside long-word contexts, byte/width/neighbour
   classes); measure on >= 6 blocks (fresh + held-out ids).
5. Price at P8 prices with the step price as a labelled allowance; verdict.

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
