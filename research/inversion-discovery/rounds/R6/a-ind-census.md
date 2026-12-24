# R6 a-ind-census: how much partial induction fixes the head order (pi_H, d)?

Status: SKELETON (2026-12-24, worker R6 "a-ind-census"). Build-free (Python 3 + numpy on captures; core Lean if useful).
Scripts and raw outputs: `rounds/R6/a-ind-census/` only. sa, lcp, T, isa are ANALYSIS ORACLES (counting only).

## Question
RANKING-1 W1 / RANKING-2 W3-2 / RANKING-1 U5: copy routes (R2 lex-phrase-starts route I and the window) need only
(pi_H, d) — next head in text order and Phi-stretch lengths — not a completed induction. A-IND assumes fixing
(pi_H, d) costs at least the full r-run induction at the floor order (1.2203 r steps). Changed premise: partial
induction stops per phrase once (pi_H, d) is fixed. Decision rule (rankers): > 0.827 r steps closes the copy window
in RS for pf, cap and direct; <= 0.488 r reopens pf; 0.488-0.70 r reopens only the cap.

## Plan
1. Define exactly what "(pi_H, d) is determined by the induction state at step s" means (information-theoretic,
   oracle-detected; a bound, so the most generous definition that a decoder could exploit).
2. Run right-end Rauzy and Zorich (accelerated) induction on the r-run exchange (LF / psi as an IET with r pieces)
   on >= 4 blocks (47, 41, 359, 387 + held-out ids), tracking head orbits; record the fixation step per head and
   the step at which all of (pi_H, d) is fixed.
3. Cheapest order: find the best order I can (greedy / oracle orders) and argue a lower bound in the style of R4
   construction-lower-bound (junction / distinct-bigram argument).
4. Price against 0.488 r / 0.70 r / 0.827 r and the budgets (57.67 pf, 85.07 cap, 82.87 direct).

## Mechanism or bound (exact)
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
