# R6 a-ind-census: how much partial induction fixes the head order (pi_H, d)?

Status: CHECKPOINT 1 (2026-12-24, worker R6 "a-ind-census"). Build-free (Python 3 + numpy on captures).
Scripts and raw outputs: `rounds/R6/a-ind-census/` only. sa, lcp, T, isa are ANALYSIS ORACLES (counting only).

## Question
RANKING-1 W1 / U5, RANKING-2 W3-2: copy routes need only (pi_H, d) — next head in text order and Phi-stretch
lengths — not a completed induction. A-IND (lex-phrase-starts) assumes fixing (pi_H, d) costs the full r-run
induction at the floor order (1.2203 r steps x 4.91 ns + route-I rest 21.39 = 112.11 ms). Changed premise:
partial induction stops once (pi_H, d) is fixed. Rankers' rule: > 0.827 r closes the copy window in RS for pf,
cap and direct; <= 0.488 r reopens pf; 0.488-0.70 r reopens only the cap.

## Mechanism or bound (exact) — derivation so far
- (pi_H, d) is the first-return map of psi onto the head set H with return times; its orbit segments are
  exactly the r Phi-stretches (the "connections" of the IET psi: beta_i -> ... -> alpha_k -> beta_k).
- Fixation criterion (any schedule of induction steps, any residual set X_s): the stretch of head h is
  readable from the step-s state (h and pi_H(h) on one excursion, or pi_H(h) its return point) iff NO interior
  row psi^1(h)..psi^{d-1}(h) is residual. Proof sketch: interior rows at offsets >= 1 of an excursion are
  non-residual; conversely, if none is residual the stretch lies in one excursion, and (rigidity lemma) only
  the LEFTMOST point of an induced piece can meet heads at offsets >= 1, so the marks are on that excursion.
- Consequence for every interval order (right end, left end, two-sided, Zorich): all of (pi_H, d) is fixed
  only when the residual interval holds no non-head row, i.e. width <= the longest block of consecutive heads
  (83-161 rows on the 8 blocks), so steps >= P0 - P_K >= r - maxblk (Cost.lean:350): essentially the full
  induction. A-IND HOLDS for interval orders.
- Junction bound for the (pi_H, d) output (R4 JunctionProgram.program_bound over F-piece atoms): every
  composition construction needs >= N2 = #overlay cells (run x F-piece) that hold a non-head row
  = |H u A| - #(one-row cells whose row is a head). Head-boundary digrams are not needed.

## Counts (so far; census.py, 8 blocks: fit 41 47 95 134, held-out 263 341 359 387)
| quantity / r (pooled, r = 584,619) | value |
|---|---:|
| d = 1 stretches (= |H & A|, free unit paths) | 0.7817 |
| width-1 runs | 0.7306 |
| overlay cells |H u A| (full-induction floor r2) | 1.2183 |
| one-row head cells (not needed for (pi_H, d)) | 0.7979 |
| **N2 junction bound for (pi_H, d)** | **0.4204** |
Raw: `a-ind-census/census8.jsonl`.

Next: port the MONODROMY geo cell-step simulator (schedules_geo.rs.txt) to Python; measure right-end /
Zorich / free-first fixation curves and a head-aware order; then price (incl. the list ranking of pi_H that
turns (pi_H, d) into head SA samples, Lemma P).

## Exactness
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
`cd rounds/R6/a-ind-census && python3 census.py 41 47 95 134 263 341 359 387 > census8.jsonl`
