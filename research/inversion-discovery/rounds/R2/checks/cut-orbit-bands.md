# Check R2 cut-orbit-bands (independent adversarial check)

Status: IN PROGRESS (checkpoint 1, 2026-12-24). Scripts/raw: rounds/R2/checks/cut-orbit-bands/.

## Question
Is the R2 candidate "cut-orbit-bands" (Strips->Bands by a backward Kakutani-Rokhlin tower from the image gaps J = LF(R),
nested-chain jumps, 16-ary image search; claimed CONDITIONAL, Tier B 33.86 ms x1 pf vs Strips->Bands 39.79) exact,
and is every operation from runs + primary charged?

## Plan
1. Exactness: re-derive Law 1 / Law 2; exhaustive small L (every string L, every p, LIMIT 0-4 so strips exist;
   valid, periodic and malformed multi-cycle L), my own tower from runs + p vs a direct first-return oracle, vs the
   n-step reference walk (Q1 closure semantics), and vs Open's sealed bands (dsl.py arena + elimination replay).
2. Charging: per-event body work (priced as a bare 8-lane MLP gather), lane drain on contiguous root ranges, L2
   residency per block, mispredicts beyond A4, setup guards; independent recount (my own DFS with real chain jumps
   and 16-ary searches) on >= 3 captured blocks; re-price against Strips->Bands pf 39.79 / direct 42.67.
3. Verdict.

## Early observations (to be confirmed)
- Law 1 is the standard first-return (Kakutani-Rokhlin) tower; Law 2 (bands = R-blocks + landed cut traces) has a
  sound bijection argument (a strip-interior pair maps under LF to a 'cont' F-boundary, so traces are disjoint).
- The tower always terminates for ANY L (each root row y = LF(x), x in R, returns to x), but the nested-chain
  precompute does NOT: a nested-strip cycle (possible on malformed multi-cycle L) loops forever (cob_cost.py's
  chain loop has no bound). Needs a guard; candidate's guard (floor widths > n-m) is vacuous.
- P9 (principal, after the candidate was written): P8's native forward simulation measured >= ~8 ns (17 cycles)
  per dependent F-piece step on the VM; mispredict-bound, more lanes slower. The tower's events are the same
  kernel class but priced at the bare 8-lane gather 1.33 ns.
