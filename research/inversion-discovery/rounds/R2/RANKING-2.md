# RANKING-2 - skeptical independent ranker across R1 and R2

Status: IN PROGRESS (checkpoint 2: all inputs read; arithmetic checks running). Scripts/raw outputs:
rounds/R2/ranking-2/.

## Question
Rank every R1 and R2 mechanism by worst defensible whole-call saving (ms x1), paid construction cost and
uncertainty; choose at most 2 for the native lane only if the checked cost clears the budget with margin; state
closed routes with decisive bounds; list untested premises; give wave-3 seeds with changed premises.

## Inputs read
BRIEF, map/* (6 parts), principal notes P1-P10, holes-output.txt; R1: 13 candidates + 12 checks
(group-motion-lcp check still a skeleton); R2: 5 candidates + 5 checks. No R1 ranking files exist.

## Provisional findings (to be verified by ranking-2/checks.py)
- No R1/R2 mechanism clears its budget with margin at checked prices. Closest: cut-orbit-bands (checked central
  38.6 vs 39.79 pf; margin 1.2 ms = 0.15 bar), against a STALE stage-price budget.
- Skeptical repricing items: shipped elimination (elim_step_l2_v6) vs stale stage price; P9.3 realised AVX2 event
  price; P10 per-band realisation; literal-visit spell price 0.48-0.67 vs 1.121 split.
- Closure candidates: Links->Output and ThinQ+Bands->Output for 10 GB/s (floors + identifier floor vs caps);
  copy route in Open's frame (free oracle A_10 < 0); construction-only holes (replaced < 69.74).
