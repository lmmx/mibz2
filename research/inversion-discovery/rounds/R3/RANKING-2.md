# R3 RANKING-2: independent skeptical ranker across R1, R2, R3 (in progress)

Status: SKELETON (checkpoint 1). Author: R3 ranker 2 (skeptical). Scripts/raw outputs: rounds/R3/ranking-2/.

## Question
Rank every mechanism tested in R1-R3 (and the principal's P8-P10 lane results) by worst defensible whole-call
saving, paid construction cost and uncertainty; pick at most 2 for the native lane (P8 already implemented by the
principal: is that justified and what must its harness measure); state which routes the evidence closes by a
decisive bound; list untested premises; give wave-4 seeds with changed premises that reduce paid row acquisitions or
remove construction.

## Plan
1. Read R1/R2/R3 candidate files + checks + existing rankings (R1 RANKING-1/2, R2 RANKING-1/2).
2. Re-derive each candidate's worst defensible cost using map/prices.md rows only; treat unbuilt-kernel prices
   (A-ev, "one MLP hop per event") as unconfirmed; use VM-measured realisation factors (P9, P9.3, P10, P10.2) as
   reject evidence.
3. Spot-check the load-bearing counts on fresh blocks (<= 8 blocks/script, < 2 min).
4. Rank; native-lane decision; closures; untested premises; wave-4 seeds.
