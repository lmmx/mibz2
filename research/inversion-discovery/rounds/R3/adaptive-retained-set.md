# R3 adaptive-retained-set: fewer paid visits by a local, run-decidable retained-set rule at P8 prices

State: CHECKPOINT 2 (2026-12-24): simulator + marginal formula validated (180/180 runs exact; Open bands/long/strips
exact on 47, 359). 8 fresh blocks (fit 13,75,136,202; held 240,297,351,413; m = 769,743 = 2.90% of x1):
- single-run marginals: 2.3% of thin runs individually profitable (9,256 runs, 13.3% of visits; w>=13: 72%).
- exact ORACLE greedy (iterated single-run moves, independent per round, recomputed exactly; joint.py):
  step 1.433, no pass1 charge: -266.7K ns = **-9.21 ms x1** (24.0% of visits removed, 0.21 steps/saved visit);
  step 1.15: -9.68 ms; WITH pass1 thick-strip residual (+11.24 ns/converted run): -3.04 ms.
- global LIMIT at P8 prices: LIMIT 14 -1.46 ms, LIMIT 15 -0.72, best LIMIT per block (oracle) -1.78 ms.
- oracle set: removes 79%/70%/35%/3.7%/0.3% of runs of width 13-16/9-12/5-8/2-4/1 (greedy_feats_s1433_p0.txt).
- LOCAL rules, exact joint recomputation (rules_r1.txt): best simple rule w>=9 & F-image touches a thin run:
  -1.45 ms x1 (s1.433), -2.19 (s1.15), +2.56 with pass1 charge; pure width rules (= LIMIT) lose or ~0.
  Fitted linear local score (fit 13,75,136,202 -> held 240,297,351,413; fit_rule_s1433_p0.txt): held-out
  -2.59..-2.95 ms x1 at theta 0.7-0.8 (10-15% of visits) = ~30% of the oracle. Far below the 8.05 ms bar.
- band-informed classes (restricted.py, exact): aligned tunnels iterated -0.53 ms (0.77% of visits; no chains form);
  non-splitting moves only -2.51 ms; the oracle's moves by d_bands: -1: -3.96 ms, 0: -2.58, +1: -2.26, >=2: -0.38.
- richer oracle (ceiling2.py, blocks 13,75,240,413): whole-component removals add ~0; ADDING ~70 thick runs
  (w 17-32) per block adds 19-42% (P8 re-simulates shared suffixes): bidirectional ceiling -13.1 ms x1 on those 4
  blocks (removal-only on the same 4: -10.1).
Next: model (ii) post-P8 band contraction (selection from P8's band table, no second simulation).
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
