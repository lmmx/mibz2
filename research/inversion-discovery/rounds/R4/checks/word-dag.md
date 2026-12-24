# R4 check: word-dag (independent adversarial check)

Status: RUNNING (2026-12-24). Checker: R4 adversarial check of rounds/R4/word-dag.md. Build-free.
Scripts/raw outputs: rounds/R4/checks/word-dag/.

## Question
Does word-dag's claim hold?
- (A) Content suffix DAG from the strip IET: STOP (cost-bound) at 45.97 / 55.15 / >=62.34 / 62.09 vs 39.79.
- (B) Forward same-past tower FT: exact (FT bands == R2 bands == Open's), 2.37M dependent walk events x1
  (0.887x Open steps), 0.440 scalar exits/band, charged 27.82 ms pf under C1+A2-A6; CONDITIONAL ~1 bar.

## Plan
1. Read wdag.py / agg.py / price.py / stab.py; locate every oracle use (sa, lcp, T, isa, lf) -- DONE (see s1).
2. Re-implement FT independently from runs + p + n (LF bases from run counts, no lf/psi oracle); compare with
   my own backward tower, a brute-force first-return signature partition, and Open's sealed bands (dsl.py
   arena + elimination replay, imported read-only from the R2 checker) on exhaustive small (L, p, LIMIT).
3. Adversarial cases: p in a thick run / at run ends, bucket boundaries, periodic (g > 1) and multi-cycle
   malformed L (closure semantics), fn-chain precompute termination, RLE1/CRC end-to-end on captures.
4. Recount on fresh blocks (not used by the inventor; incl. held-out): walk searches, jumps, lane exits,
   splits, lane starts, literal bands, fn strips, spans, depth, subtree (drain) sizes, working set.
5. Recharge against Strips->Bands 39.79 pf with P9/P9.3/P10 realisation evidence; list uncharged items.

## Progress
### s1 Reading of the inventor's scripts (done)
- wdag.py builds FT from `b.lf()` (oracle LF, equal to the run-derived LF bases) and `b.open_retained()`;
  sa/T/lcp/tour used only for checks and SA-interval counting. No oracle feeds a charged count.
- fn-chain precompute loop (wdag.py:381-387) has NO cycle guard: hangs on any fn-strip cycle (malformed,
  multi-cycle L). To be demonstrated in s2.
