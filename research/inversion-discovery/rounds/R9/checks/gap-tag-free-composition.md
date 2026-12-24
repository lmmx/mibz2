# R9 check: gap-tag-free-composition (independent adversarial check)

State: COMPLETE (2026-12-24). Build-free. My scripts and raw outputs are in `rounds/R9/checks/gap-tag-free-composition/`:
`indep.py` -> `indep7.jsonl`, `indep7_summary.txt`; the candidate's `presplit.py` replayed on fresh blocks ->
`presplit4.jsonl`, `presplit4_summary.txt`; `ceiling.py` -> `ceiling.txt`. lf/psi are used only as analysis oracles.

**Verdict on the candidate: STOP CONFIRMED (scoped as the candidate states). The decisive counts reproduce on fresh
blocks. B1 is sound in its scope, which is the right-end zero-selection family. I add a charged ceiling that closes
most of what B2 leaves open at the bar.**

## Blocks

7 fresh blocks: fit 12, 110, 190; held-out 240, 301, 377, 429. None is in the candidate's two sets. The presplit
replay used 12, 190, 301 and 429.

## 1. Decisive counts, recomputed

`indep.py` computes the d-counts with my own labelling. Strip ids are thick components split at run changes. R-blocks
are maximal runs of retained rows. I-gaps are maximal runs of positions with R[psi]. I also count d_IR a second way,
as the maximal runs of J∩R positions. Then I replay Open and IH with the candidate's `gtf.analyse` on the fresh
blocks.

All 7 blocks agree on every check:
- LIT = d_IR = J∩R run count;
- SS = puts (block-costs);
- distinct SS = d_SS;
- distinct ST = d_IS and distinct EN = d_SR;
- d_2 = d_SS + d_IS + d_SR + d_IR, and my d_2 equals the candidate's;
- IH iterations = steps - LIT;
- IH cells equal the oracle cells;
- Open replay costs_diff = {}.

Fresh-7 totals:

| quantity | value |
|---|---|
| steps | 91,629 |
| SS / d_SS | 1.694 (candidate 1.765 / 1.821) |
| steps / d_2 | 1.416 |
| LIT / steps | 0.1685 (candidate 0.1698) |
| IH / steps | 0.8315 (candidate 0.8302) |

Presplit replay (4 blocks, all modes exact):

| mode | SS / d_SS | SS / Open SS | iterations / steps |
|---|---|---|---|
| JR | 2.012 | 1.195 | 0.758 |
| J | 1.809 | | |
| R | 1.901 | | |
| Jw (minimum) | | | 0.745 |

No mode goes below d_2 (steps/d_2 1.416 gives Jw 1.055 d_2). The numbers are within the candidate's sample spread.
B1(a) and B1(c) and the tag-sharing direction (static cuts raise SS) reproduce.

## 2. Is the bound rigorous in scope?

- **B1(a), SS unchanged when holes are folded.** This is a step simulation, and it is confirmed on 23 blocks in total.
  It holds as a law.
- **B1(b), refinement only adds SS.** This is a proof sketch (the R7 T2 refinement applied to SS) plus measurement.
  SS never fell on 20 blocks. I accept it in scope.
- **B1(c), loop events >= 1.09 d_2.** This is a measured minimum, not a theorem. The candidate labels it that way.
- **B2.** For non-right-end orders, the candidate states the general impossibility is not proved. That is correct.
- **Exactness and R7 contract.** No walk is skipped, delivery is Open's, and IH reproduces Open's final cells. So no
  class-H certificate is owed. This is correct. The periodic self-close path is untested, as the candidate says.

## 3. Charged ceiling that bounds the open part (my addition; `ceiling.py`, fresh-7 shares, x1 anchors)

Prices:
- floor step 5.327 (prices s3);
- pf control share 6.40 ns/step (the candidate's PF LIT price);
- put 5.55 + 20 B x 0.095 (prices s4);
- fold + seal 0.86 ms, and C1 VM cap F 1.15 / PF 1.73 ms (both from the candidate).

Bar: 8.05 ms.

| construction (zero selection cost unless stated) | F ms (bar) | PF ms (bar) |
|---|---|---|
| IH, LIT folded (recomputed) | 1.54 (0.19) | 2.02 (0.25) |
| SS = puts family ceiling: LIT, ST and EN all free, plus C1 at the VM cap | 5.38 (0.67) | 6.99 (0.87) |
| ideal SS = 1.00 d_SS, ST/EN at distinct counts | 5.71 (0.71) | 12.27 (1.52) |
| SS = 1.30 d_SS (offline RePair on the output oracle W) | 4.10 (0.51) | 8.07 (1.00) |
| SS = 1.33-1.39 d_SS (census online orders) | 3.6-3.9 (0.45-0.49) | 6.8-7.6 (0.85-0.95) |

What the ceiling shows:
- Every variant that keeps Open's SS events is below the bar even if all non-SS events were free.
- Once the tag-sharing law is applied (ST/EN not free), the seed misses the bar at floors even at exact d_SS.
- At stage prices, crossing the bar needs SS <= ~1.30 d_SS together with a selection cost <= +2.9 ns/event at
  d_SS, or +0.0 ns/event at 1.30 d_SS. The only order that reaches 1.30 d_SS is offline and needs the output W.
  Online orders cost 159.6-831 ns/step.

So the unproved B2 gap is not where a bar route lives. This rests on the PF decomposition prices; the VM
cannot accept a route, it can only reject one.

## 4. Objections considered

1. **Strongest: the impossibility covers only the right-end family.** An order that reached d_SS cheaply would
   pass the bar at PF (1.52 bar). The candidate's stop outside that family is evidence-based, not proved. The
   ceiling above narrows the requirement to a selection cost under ~3 ns/event, but it is not a theorem.
2. **The fold is priced at cmp32_avx2 0.282 ns, a SIMD per-element price.** For a scalar, loop-carried max this is
   optimistic and favours the candidate. The STOP does not change.
3. **Memoising junctions or words.** 92.7% of SS compositions produce distinct words, so that saves at most about
   7% of SS (~0.6 ms). It does not escape the stop.
4. **Making ST/EN branchless side operations** is Open-internal and is bounded by row 2 of the table (0.87 bar
   at PF).

## Residue

The IH literal fold (about 1.5-2.0 ms x1, 0.19-0.25 bar) is an Open-internal micro-lever. Typed-hole handoff to the
Strips->Bands owners, with C1 to be measured on the i9. This agrees with the candidate.
