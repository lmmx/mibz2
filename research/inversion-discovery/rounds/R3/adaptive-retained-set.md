# R3 adaptive-retained-set: fewer paid visits by a local, run-decidable retained-set rule at P8 prices

State: CHECKPOINT 2 (2026-12-24): simulator + marginal formula validated (180/180 runs exact; Open bands/long/strips
exact on 47, 359). 8 fresh blocks (fit 13,75,136,202; held 240,297,351,413; m = 769,743 = 2.90% of x1):
- single-run marginals: 2.3% of thin runs individually profitable (9,256 runs, 13.3% of visits; w>=13: 72%).
- exact ORACLE greedy (iterated single-run moves, independent per round, recomputed exactly; joint.py):
  step 1.433, no pass1 charge: -266.7K ns = **-9.21 ms x1** (24.0% of visits removed, 0.21 steps/saved visit);
  step 1.15: -9.68 ms; WITH pass1 thick-strip residual (+11.24 ns/converted run): -3.04 ms.
- global LIMIT at P8 prices: LIMIT 14 -1.46 ms, LIMIT 15 -0.72, best LIMIT per block (oracle) -1.78 ms.
Next: characterise the oracle set; local rules; acquisition cost of the selection.
Raw outputs: rounds/R3/adaptive-retained-set/.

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
