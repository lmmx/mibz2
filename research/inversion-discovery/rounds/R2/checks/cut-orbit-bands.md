# Check R2 cut-orbit-bands (independent adversarial check)

Status: IN PROGRESS (skeleton, 2026-12-24).

## Question

Is the R2 candidate "cut-orbit-bands" (Strips->Bands by a backward Kakutani-Rokhlin tower from image gaps,
nested-chain jumps, 16-ary image search; claimed CONDITIONAL, Tier B 33.86 ms x1 pf vs 39.79) exact, and is it
fully charged from runs + primary row?

## Plan

1. Exactness: re-derive Law 1/Law 2; small exhaustive blocks (all origPtr), periodic blocks, RLE1 seams,
   p inside thick runs; compare tower bands/words with an independent reference (blocks.plain_inverse / dsl.py).
2. Charging: list operations the candidate did not charge (ranks of J / I-starts, D-starts, the Q_a / exit
   queues, roots' prefix counts, chain building, cut lists, word stacks, memory traffic, mispredicts, LONG
   dedup), recompute decisive counts independently on >= 3 captured blocks, re-price against the right hole.
3. Verdict.

Scripts and raw outputs: rounds/R2/checks/cut-orbit-bands/.
