# R3 check: post-p8-residual (independent adversarial check)

Status: RUNNING (checkpoint 0, skeleton). Checker scripts and raw outputs:
`research/inversion-discovery/rounds/R3/checks/post-p8-residual/`.

## Question
Is the candidate's mechanism "row-order prefix reuse (one-band path cache)" exact, and does its charged cost
(own steps 4.12M x1 + reused entries + per-band mispredict + finish + F-piece table = 20.13-20.55 ms pf) and the
claimed saving (5.6-6.3 ms vs P8; 8.5-10.4 ms with chain precomposition) survive full charging against the right
hole budget? Also: is the post-P8 ledger (166.8-168.0 ms, literal 91.6 ms) correctly charged?

## Plan
1. Read candidate scripts (prefix_reuse.py, verify_prefix.py, combo.py, ledger*.py) for what is counted.
2. Exactness: re-derive the rigid-shift lemma (psi direction, margins, primary cap, the thin end); small
   exhaustive blocks (all primary rows, periodic texts) via an independent Python replay of P8 + prefix reuse,
   compared with plain_inverse / Open bands.
3. Recount decisive quantities (P8 steps, own steps after reuse, reused entries, bands reusing) on >= 3 fresh
   captured blocks not used by the candidate (incl. held-out ids), with my own code.
4. Charging: what the candidate did not charge (cache writes per own step, the cache read per reused entry,
   lane boundaries, mispredict count vs bands that reuse, interaction with P9 measured kernel prices, the
   baseline the saving is measured against (P8 body is VM-STOPPED)).
5. Verdict with scope.

## Progress
- checkpoint 1 (read): candidate scripts read. Reuse rule = shift previous band's path by g while every cached
  L-run margin >= g (p-capped). Counts in prefix24/verify24 are oracle-based (sa/isa). Combined "chain" number uses
  the candidate's own fine-fragment model (0.2991), vs forward-band-sim 0.4495 and the principal's native 0.696.
  Native P8 lanes take R-components round-robin (lane.rs mv kernel), not row segments; a native single-lane
  prefix-reuse mode (`simulate_pr`, includes terminal-lookup reuse) already exists in the principal's lane (read only).
- next: independent runs-only replay (no sa/isa), exhaustive small blocks x every p, fresh-block recount.
