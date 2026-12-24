# R1 independent ranking 2 of 2 (skeptical lens)

Status: CHECKPOINT 1 (2026-12-24). All 13 R1 candidates and 13 checks read. Recomputation in progress.
Own scripts/outputs: rounds/R1/RANKING-2/.

## Question
Rank all 13 R1 candidates by plausible whole-call saving, paid construction cost and uncertainty;
recompute the decisive arithmetic of at least the top three; choose at most TWO for the narrow native
lane (or none, with the evidence that would change it); list untested premises and wave-2 seeds.

## Early findings (to be verified by script, not final)
1. Composition-overlap haircut (research/cost-map/plan.py:51, alpha 0.1641; applied by plan.py when >= 2
   top-level stages improve) is NOT in holes.py budgets. Every R1 near-survivor changes >= 2 top-level
   stages, so the effective CPU bar is 8.05/0.8359 = 9.63 ms pf and 10.58/0.8359 = 12.66 ms direct.
2. lyndon C-thin check: the predictor budget "~4 ns per thin run" equals the WHOLE oracle net
   (0.429-0.470 ms per 8 blocks), not the margin over the bar. Margin-based budget is ~1.1-1.5 ns per
   thin group (8.05 bar) and ~0.5-0.9 ns (haircut bar): below one interval step.
3. kempa-lz check's "L2-resident Psi^4 would pass at ~158 ms": omits the K_tau label writes (~11.9 ms),
   uses CRC 10.09 instead of the fused settle 14.50, and prices discovery at the L2-MLP gather (1.33)
   instead of the candidate's own admissible streaming price (2.90). Corrected break-even walk price is
   below a bare L2-MLP hop even with free decoding.
4. orbit-ruling-sets lazy claim: the skipped-long share (10% of U, ~6.6 ms of value) is an assumption,
   not a count.

## Plan
Scripts for items 1-4, recompute top-3 decisive arithmetic (literal-streaks, orbit lazy-claim,
oracle-price-list row 1 / lyndon C-thin), then ranking table, lane choice, premises, seeds.
