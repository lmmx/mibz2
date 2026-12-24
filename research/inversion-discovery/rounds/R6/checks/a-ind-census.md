# Check: R6 a-ind-census (adversarial)
Status: FINAL (2026-12-24). Build-free. Scripts/outputs: `checks/a-ind-census/` (hybrid.py, hybrid8.jsonl).

**Verdict: STOP upheld (scoped).** The counts are right and the A-IND falsification stands (0.5586 r). The cap and
direct closures stand on the realisation argument. The pf IMPOSSIBILITY (iii) is sound only after widening model M.
One changed premise escapes it partly: stop the induction early and walk the leftover needed rows. That narrows
the pf margin at floors from 9.36 ms to about 1.5 ms (1T L2), or about 6.3 ms at 10T prices. pf stays closed.

## 1. Counts recomputed
- census_all.jsonl and tfx_all.jsonl both cover 233 distinct blocks, which equals B.ids(). Sums:
  - r 15,141,602; n 209,697,662;
  - N2 6,639,422 (0.4385 r); N2T 4,745,002 (0.3134 r);
  - |H u A| 18,477,701; tfx_d 8,458,185 steps (0.5586 r);
  - |H u Tails| = r + tails_not_heads = 19,431,464; sum maxblk 31,881.
  All of these match arith.out. Every verify flag is true on 233/233 blocks.
- Independent recount of N2/N2T on 8 blocks, 5 of them fresh (not in the candidate's sample): fit 5, 120, 194, 13;
  held-out 221, 305, 399, 240. Cells were taken as maximal row intervals of constant (run id, F-piece id), a different
  construction from the candidate's boundary-union. It matches census_all on all 8.
- Lean: Potential.lean checks (LEAN_OK with the v4.37.1 toolchain binary; `lean` on PATH has no default toolchain).
  Both lemmas are trivial potential arguments. The modelling content (one cell removed per step, at most one split)
  rests on the prose, not on Lean.

## 2. Budget accounting: no double count
The route-I rest (21.39) is 63.40 - tour navigation 37.83 - time bookkeeping 4.18 (lex-phrase-starts route-I table).
That is, L3 refinements, L3 interior lower bounds, merge, schedule and prep. The rest contains no positions, so the
separate positions charge at H u Tails replaces the tour's job and is not counted twice.
- Pricing: 1.15 ns per element equals the R1 nav formula per visit (chase 0.9326 + wiring 0.2151 = 1.1477), without
  the band seal or internal composition-node visits. This favours the route.
- Using 1T prices (4.91 per step, 1.15 per gather) against budgets that R2 priced at 10T (1.33) also favours the
  route. At 10T prices everything gets worse.

## 3. Escape that model M misses: early stop plus walks (changed premise)
The fixation lemma says (pi_H, d) is readable from the state iff X ⊆ H. RS also allows walks. Any cell still
holding needed rows can be left in place, and the positions traversal of the residual cycle then visits its rows.
Price per row: 1 visit at the same 1.15 as a mark.
- A step removes one whole overlay cell. So each initial needed cell costs at least min(step 4.91, 1.15 k), where k
  is its count of needed rows. This holds for target R = H u Tails, where needed means neither head nor tail. If any
  sub-cell is stepped the cost is at least 4.91; otherwise all k rows are walked.
- The same argument covers model M with walk-substituted junctions. Each distinct bigram is either composed or
  walked row by row.
- Over the 8 blocks, 31.6% of N2T cells have k = 1, and the hybrid lower bound is 0.662 of the pure-step cost.
  - x1 target R: 23.30 x 0.662 = 15.42 ms steps, + 22.35 positions = **37.77 ms > 36.28 pf** (margin -1.49, 1T floors).
  - At 10T prices: about 42.6 ms (margin about -6.3).
  - Target H: 41.50 ms.
- Effect on the claims:
  - (iii) stays an IMPOSSIBILITY at floors, but with a much thinner margin than claimed. Its scope should read
    "composition or walk per junction", not "model-M composition" only.
- The hybrid also lowers the best realised count below 63.88 (the k = 1 cells of tfx_d). Cap and direct were already
  closed at floors only for found orders; their decisive closure is the realisation:
  - Positions at the P9.3 gather floor: 19.43M x 2.82 = 54.8 ms. That exceeds cap 51.98. Direct keeps 6.7 ms against
    a junction cost of at least 15.4 ms, which is higher still with visits at 2.82.
  - This is legitimate reject-only use: the VM's larger L2 favours the body.

## 4. Other probes (no break)
- Interval-order bound (r - sum maxblk = 0.9979 r) is sound: the final residual has at most B letters, and each
  step or Zorich batch removes at most one. Pricing a Zorich batch at one 4.91 step is generous.
- Tails can't be obtained more cheaply. A tail row t and the head t+1 have unrelated SA values, so each tail is an
  independent mark and needs its own visit (Lemma Q from R2 accepted).
- Not explored by the candidate: two-sided cell steps toward N2T. This is irrelevant to pf, where even the N2T bound
  plus the hybrid stays above budget. For cap and direct, positions alone close them under the realisation.

## Recommended edits for the principal
- Widen (iii) to cover walk-substituted junctions and record a pf margin of -1.49 ms (1T floors) instead of -9.36.
- Reopen condition: any source of H u Tails positions below one visit per sample. This is the same as the R2
  lex-phrase-starts reopen; the window still hinges on positions, not on steps.
