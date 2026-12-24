# Check R2 cut-orbit-bands (independent adversarial check)

Status: IN PROGRESS (checkpoint 2, 2026-12-24). Scripts/raw: rounds/R2/checks/cut-orbit-bands/.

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

## Checkpoint 2 results
- Exhaustive (exh.py, my own tower from runs + p): every L over {a,b} n<=12 (LIMIT 0-4), {a,b,c} n<=8 (LIMIT 0-3),
  {a,b,c,d} n<=6 (LIMIT 0-2), every p: 838,662 cases (95,048 single-cycle, 567,907 with strips, 13,332 with run gcd > 1).
  ALL pass: every band is a constant-translation, constant-word piece of Psi_R (direct first-return oracle); emission is in
  I order; decode with Q1 closure semantics == bzip2's n-step walk (malformed multi-cycle L included); the band
  partition equals Open's sealed bands (dsl.py arena + my right-end elimination replay + seal) in EVERY case, including
  multi-cycle L; Q1-reduced decode exact on all g > 1 cases. Unguarded nested-chain precompute would not terminate on
  262,515 cases (all multi-cycle; 0 single-cycle).
- Recount (recount.py, my own setup + DFS with uniform A4 records, 15 blocks: 47,120,194,359,367,387,5,85,41,305,321,
  399,268,54,377): 22 fields x 15 blocks = 0 mismatches vs the candidate's per-block jsonl; words vs T (sa oracle) and a
  full decode (links from bands + thin queues, tour from the mark) == T on all 15; candidate totals re-add exactly.
- Lane drain (8 contiguous equal-count root ranges): max/mean lane load 1.36-2.32; interleaved schedule at sheet prices
  (round = max(3.91, k x 1.33) ns) 1.02-1.21x the ideal event time; one root subtree holds up to 16.3% of a block's
  events (block 54), so even an oracle-balanced contiguous split reaches 1.86.
- Working set (16 B packed records + cut keys + chain strings + 8 word stacks + stacks + 8 KB hash): 105-236 KB on the
  15 blocks (377: 236 KB, 54: 222 KB, 268: 201 KB), before ~60-110 KB/block of streaming band/word output.
