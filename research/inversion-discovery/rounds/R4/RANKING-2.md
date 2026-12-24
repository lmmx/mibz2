# R4 RANKING-2 (independent skeptical ranker across R1-R4)

Status: CHECKPOINT 1 (2026-12-24). Reading: BRIEF, MANIFEST, principal P1-P10.4, map/prices.md, holes-output.txt,
R4 six candidates + six checks, R2 RANKING-2 (V6 budget K2, lambda K3/K4) done. Next: R3 candidates/checks,
R1/R2 rankings for carried-over items, then recomputation scripts in rounds/R4/RANKING-2/.

## Question
Rank every mechanism from rounds R1-R4 (plus principal P8-P10 lane results) by worst defensible whole-call saving
(ms x1, par_fused), paid construction cost and uncertainty. Optimistic prices are presumed wrong until a check or a
native measurement confirms them; P9/P9.3/P10.2 realisation evidence is applied to every "one MLP hop per
interval-walk event" allowance. At most 2 native-lane candidates, only with checked margin; closed routes (scope);
untested premises; wave-5 seeds (changed premises only).

## Working observations (to be priced)
- O1. Two cross-round corrections the R4 checks did not apply:
  (a) Strips->Bands mechanisms must be judged at the V6 budget 35.28 (R2 RANKING-2 K2, used by P10.3 and the
      simd-realisation check), not the stale 39.79: word-dag FT central 38.76 then FAILS by 3.48 ms;
  (b) visit-removal mechanisms (RIF, C-thin forest DP) credit removed visits at the stale average/model split
      (3.38 ns or spell 1.121 ns), while their removed visits are mostly literal (RIF literal share 0.73-0.77;
      C-thin 0.82 by R2 RANKING-2 K4). At lambda = word_copy_le16 0.48-0.52 (i9p:4975) the credit falls.
- O2. Every R4 constructive survivor (FT, P8-SIMD, RIF, forest DP) is <= ~1 bar at checked prices; none is
  structural. 10 GB/s needs 69.74 ms; the realised lever sum is <= ~41 ms (envelope check).

## Progress
- [x] skeleton, reading of R4 + checks
- [ ] R3 forward-band-sim / adaptive / post-p8 / pass1 checks; R1 rankings
- [ ] recompute: lambda-corrected RIF and forest-DP nets; V6-corrected FT; composition
- [ ] final ranking, lane decision, closures, premises, seeds
