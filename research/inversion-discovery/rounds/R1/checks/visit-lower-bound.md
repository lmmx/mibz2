# Check: R1 visit-lower-bound (adversarial)

State: COMPLETE. Build-free. Scripts and raw output: `checks/visit-lower-bound/` (reloc.py, reloc.jsonl).

## Verdict: STOP UPHELD, scope narrowed

What I checked:
- The Lean file `VisitBounds.lean` checks clean with `lean +leanprover/lean4:v4.37.1`. It has no `sorry` or axiom.
  (A bare `lean` call fails here because no default toolchain is configured. The replay line with `+toolchain` works.)
- The decisive counts in `aggregate.out` agree with the file. A.X_run = 0.6006 n, which is 121.56M at x1 by the m-ratio.
  121.56M x 1.1477 ns = 139.52 ms. S_B: 92.54M rows give 106.2 ms. The phrase budget is 82.87/6.00M = 13.82 ns
  direct and 9.62 ns pf. The m x (chase + spelling floors) term is 46.83 ms. All of these recompute.
- Pricing direction: the constructor side is charged at floors and the budgets are at stage prices. That makes
  every exclusion conservative. Where the margin is large, the direction is sound.

## Changed premise tried: relocate phrase starts (the escape most likely to break B1)

B1 is driven by the 14.6% of greedy phrase starts that lie in thick runs. Copy validity is prefix-closed, so
another parse can move its starts into thin rows (jump-game greedy over allowed starts, with forced boundaries
where no thin start exists). Analysis oracle sa/lcp, blocks 1, 26, 52, 79, 110, 139:

| id | z_A | z_reloc | thick starts left | runs-hit X (thin + thick runs) / n |
|---|---:|---:|---:|---:|
| 1 | 20,083 | 20,783 | 1,489 | 0.657 |
| 26 | 21,374 | 22,169 | 1,524 | 0.646 |
| 52 | 43,543 | 43,657 | 647 | 0.672 |
| 79 | 23,545 | 23,993 | 2,184 | 0.664 |
| 110 | 20,886 | 21,566 | 1,436 | 0.666 |
| 139 | 20,167 | 20,856 | 1,414 | 0.657 |

About 3-7% of starts are forced into thick runs, because the whole copy window lies in thick rows. Those
few hits pull in the huge thick runs, so the thick part alone is still about 0.5 n. The per-run local
exclusion therefore survives this changed premise. It does not depend on the greedy parse.

## Defects in scope or wording (not count errors)

1. Verdict item 2 says phrase-sized tours "need an 80%-of-text dictionary and one band per visit". This is a
   measurement of the single set R = S_A, not a bound. A2 only gives V - D + Lambda >= z_A, which is weak when V ~ z_A.
   Restate it as an observed family count.
2. The offset-granular rule a1 is called "dead on pf" by a 0.7 ms margin. That margin needs bookkeeping (a
   CONDITIONAL allowance) and an m-ratio extrapolation from 20 blocks whose per-block error is up to 18%. It is
   not a rigorous STOP. The same holds for S_B stepping without bookkeeping, which fits at floors by 5.2 ms.
   Mark both UNDECIDED, not excluded. Neither is very promising: a0 and a1 are block-tailored oracle classes.
3. C2's rank-acquisition count applies only to decoders that find each source from its start rank. The whole
   table is a necessary-condition test on navigation only, and sources are unpriced. As lower bounds this is fine.
4. Non-tour, non-walk constructors are explicitly left open (item 4). So are non-left-to-right parses, where the
   delta bound is only 3.0M. The stop does not cover them, and it does not claim to.

Corrected verdict: IMPOSSIBILITY (scoped) holds for D1, for A1, for per-run (Pass-1 record-granular) local tours
(139.5 ms vs an 82.87 ms budget, robust to parse relocation) and for stepping with bookkeeping. The offset
rules and bookkeeping-free S_B stepping remain undecided. Item 2 is downgraded from a bound to an observation.
