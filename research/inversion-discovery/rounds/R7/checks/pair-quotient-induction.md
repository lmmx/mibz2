# Check: R7 pair-quotient-induction (STOP / IMPOSSIBILITY)

Status: FINAL (2026-12-24, R7 independent checker). Build-free. Scripts/outputs in
`rounds/R7/checks/pair-quotient-induction/` (`t2synth.py`, `t2synth.out`, `replay.jsonl`).

**Verdict: STOP CONFIRMED.** Decisive counts reproduce, including on two blocks outside the candidate's sample;
T1 (general) and T2 survive an independent synthetic counterexample search with my own map-level
implementation; price arithmetic matches map/prices.md. Two scope nits, neither touches the verdict.

## 1. Proofs, read adversarially

- **T1 general (cycle-invariant reweighting).** Sound for right-end elimination: every decision compares two
  nested intervals with a common right end (top-last domain vs bottom-last image), so every strictly positive
  measure orders them identically, including the equality case; updates are additive; created boundaries
  preimage under g keep weight because weight is g-invariant. No merges can arise either: two top-adjacent
  nodes have equal weighted translation iff their images are bottom-adjacent, independent of the (positive)
  measure, so an exact quotient never coarsens Open's nodes. This is the core reason the idea fails.
- **T2 (refinement monotonicity).** Checked step by step. Key facts hold: next position = largest top-or-bottom
  boundary below R, boundaries below R are never removed, so F visits every C position; the created-boundary
  argument (botWins/equal cases for F, the first-return identity g_{M''}(z0) = M') is correct; topWins case for
  F at the arrival step is excluded because M' is a top boundary of F (forces equal). Rigorous in its scope.
- **T4 certificate.** Constraint phi_u xor phi_v = (b_u xor a_v)&1 is the right alignment condition; odd cycle of
  width >= 3 constraints proves interruption for every one-bit-per-piece phase. Irrelevant to the verdict
  anyway (any exact quotient saves 0 by T1).
- **T5 cap.** floor(k/2) per junction of multiplicity k is the right cap for an involution. Removable
  0.5915 x 837,753 (R4's x1 duplicates) = 495,567; x 4.50/5.33/11.00 ns = 2.23/2.64/5.45 ms < 8.05 bar. (Using
  the fresh-8 dup share instead gives ~477k; no change.) Note: full dedup (k-1, all 837,753) at pf would be
  9.2 ms > bar, but that is the R4 dedup-by-order lever, not pairing, and the candidate names it as open.

## 2. Independent synthetic check (`t2synth.py`, seeds 7 and 11)

Own implementation: nodes (top start, width, translation), first-return right-end step derived from the
definition, map validity (domains and images tile [0,R)) asserted after every step. Random IETs k = 2-9 pieces,
widths 1-12, random target m, random refinements (cut prob 0.05/0.2/0.5), and random weights in {1,2,3}
constant on g-cycles.

| seed | trials | F fewer steps than C | equal | more | position-superset failures (above m) | weighted trace/positions mismatch |
|---|---:|---:|---:|---:|---:|---:|
| 7 | 4,000 | 0 | 1,072 | 2,928 | 0 | 0 |
| 11 | 4,000 | 0 | 1,094 | 2,906 | 0 | 0 |

## 3. Count replay (`replay.jsonl`, candidate's pq.py, read-only)

| block | split | Open steps | costmap_ok | dSS | Q1 steps | ratio | Q1' steps | ratio |
|---|---|---:|---|---:|---:|---:|---:|---:|
| 13 | fit (candidate's) | 13,083 | True | 4,547 | 29,299 | 2.239 | 26,686 | 2.040 |
| 97 | fit (fresh) | 13,623 | True | 5,837 | 30,523 | 2.241 | 27,993 | 2.055 |
| 401 | held-out (fresh) | 11,575 | True | 3,728 | 25,759 | 2.225 | 23,638 | 2.042 |

Block 13 equals fresh8.jsonl exactly; the fresh blocks sit inside the candidate's range.

## 4. Prices

11.00 / 5.33 / 4.50 ns/step (prices.md s3 row "elimination", i9f:162, s4 v6), seal 11.68/5.92, wire 3.76/8.65,
bar 8.05 and hole 47.84 (s2) all match. Steps alone: +3,333,162 x1 x 4.50-11.00 ns = +15.0 to +36.7 ms (cost, not
saving). The phase term is labelled CONDITIONAL and the P9.3 2.85 ns realised event price is applied; the sign
does not depend on it, nor on the per-node allocation (an assumption, labelled).

## 5. Scope nits / escapes

1. Verdict item 1 says "for every comparison-based order"; the Lean proof covers that only for uniform scaling
   (homogeneous comparisons). For a non-uniform commuting T the general proof covers right-end (nested)
   comparisons only. A non-right-end order on a reweighted arena is just a different order on Open's identical
   nodes, i.e. not a pairing effect. Harmless, but the wording should be scoped.
2. Headline "2.04-2.27x" is Q1; Q1' spans 1.88-2.08x (block 270: 1.879). Both > 1.
3. T2 bounds right-end elimination only. A different induction order on the refined arena is unbounded by
   T2, but pairing contributes no coarsening (section 1), so any gain would belong to the order, which is the
   already-open R4 "deduplicating order" lever, not this premise.
4. Q2 (drop exceptions, half widths) is inexact and already takes 2.2x steps before any repair, so the
   "inexact plus repair" escape is closed by count.
5. "steps + exceptions + lift = 3.52x" charges exception runs and merges at unit step cost; arbitrary but not
   load-bearing (steps alone already exceed Open).

No changed premise found that escapes: an exact pairing never merges nodes (positive-measure invariance of
adjacency), and every exception-keeping form is a refinement.
