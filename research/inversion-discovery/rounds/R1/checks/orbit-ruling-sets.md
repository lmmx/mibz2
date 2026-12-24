# Check: orbit-ruling-sets (R1), adversarial check, FINAL 2026-12-24

Candidate: rounds/R1/orbit-ruling-sets.md (STOP for structural rulers; family ceiling below 10 GB/s; lazy-claim
sub-variant CONDITIONAL). Build-free check: arithmetic, scope of the bound, escape premises. No new scripts needed.

## Decisive count, recomputed
- ceiling = 0.4635 m x 2.554 ns + 0.667 x 1,707,792 x 9.45 ns
  = 12,314,073 x 2.554 = 31.45 ms, plus 1,139,097 x 9.45 = 10.76 ms, total 42.21 ms x1 pf (the candidate gives 42.22, from rounding).
  The 10 GB/s requirement is 69.74 ms net (58.29 before the haircut) (map/prices.md:16). The ceiling is below both.
- translation_ceiling.out AGG: m 1,498,974, removable 694,841 (0.4635), twins 693,665 (0.4628), long 64,923/97,374
  (0.667). Whole corpus twins 0.4597 m (census-tour 2.3: 1 - P_1/m = 0.4597). The 13-block fraction is slightly
  generous, so the ceiling is, if anything, high.
- Per-visit 2.554 = chase 1.433 + spell 1.121. It treats a removed visit as freeing its full spell share and
  ignores the cost of copying the skipped bytes, which favours the candidate. Settle 14.50 ms stays: the output
  bytes, RLE1 and CRC are necessary.

## Is the bound rigorous in its scope?
Yes, under this scope: any rule in which a row's successor and word follow, with no chase, from one other row by
translation psiR(x) - x = psiR(y) - y with W(x) = W(y). Each such class needs at least one walked row, so at most
m - #classes rows can be removed. Translation by any shift is covered, not only d = 1. Detection, rulers and
offsets are counted as free. I found no counting error.

## Changed premises that might escape the bound (checked)
1. Use the twin structure at construction time, so that twin rows are never wired (Runs -> Links). The candidate
   does not cover this. Census-tour 2.3 gives P_1 = 0.9977 x thin runs: the twins are essentially the
   level-1 run structure. Recursive retention (Open^2 / Open^d, #104) is already STOPped in BRIEF s4. Even
   free wiring removal on twins adds only 0.46 m x 0.22 ns = 2.7 ms.
2. A successor law other than translation (for example, an offset known from an LZ-type parse). That needs ranks
   at phrase ends, which is BRIEF s4's central obstruction. It is a different family and does not escape the bound.
3. Content dedup without successors: the candidate correctly finds that it removes no visits.
No obvious escape is within reach of the family.

## Charges and weaknesses
- Lazy-claim CONDITIONAL: margins assume c_t = 0 and a rare orphan rate. The orphan rate is asserted ("rare")
  but never counted. That does not matter for the STOP, but any microbenchmark must count orphaned work.
- The scope of the STOP is "this family cannot reach 10 GB/s on its own." It is not "zero value": up to about
  13.5 ms (honest) remains as a possible complement, and the candidate says so correctly.

## Verdict
STOP is SOUND, in the scope: this family alone, for the Links -> Output hole. The count and the ceiling are
confirmed (42.2 ms < 69.74 ms). The lazy-claim sub-variant stays CONDITIONAL, a low-priority complement,
c_t <= 0.28 ns.
