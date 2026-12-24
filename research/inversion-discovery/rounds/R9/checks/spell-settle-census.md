# Check: R9 spell-settle-census (W7-3)

Status: **FINAL (2026-12-24, build-free)**. Checker verdict: **STOP UPHELD (scoped, price-hinged); no IMPOSSIBILITY,
correctly not claimed. The "frontier correction" is NOT ADOPTED as a fact: CONDITIONAL on a 10T stage measurement.**
Scripts and raw outputs: `rounds/R9/checks/spell-settle-census/` (recount.py, recount8.out, recount_fresh8.out,
price_check.py, price_check.out).

## 1. Counts: recomputed independently, exact
Method differs from the candidate's: no Open elimination/seal replay. Visit words are the tour return words of
`B.open_retained()` (sa used as a counting oracle only), classed by length (1 literal, 2..16 inline, > 16 LONG); RLE1
by a vectorised quartet scan; CRC via bit-reversed `binascii.crc32` (CRC-32/BZIP2).

| item (blocks 13 63 130 200 / 237 299 346 413) | candidate | recount |
|---|---:|---:|
| m / literal / inline / LONG | 769,200 / 627,268 / 87,554 / 54,378 | same |
| LONG bytes / ceil(l/32) units / max LONG | 6,094,300 / 214,028 / 2,364 | same |
| distinct LONG words | 2,195 | same |
| LONG/short transitions / literal transitions / LONG runs | 72,079 / 139,697 / 36,043 | same |
| N / RLE1 frames / quartets inside one word / equal-byte seams | 7,199,587 / 493 / 374 / 33,958 | same |
| CRC | 8/8 | 8/8 |

Per-block m, long_spells, out_bytes and rle1_runs also equal block-costs.tsv on all 16 blocks checked.
Fresh 8 blocks (fit 1 52 110 165, held-out 218 274 332 384; 1,103,766 visits): literal 0.8198, inline 0.1184, LONG
0.0618 of m (x1 0.0643), mean LONG 81.6 B, 1.403 LONG transitions per LONG visit (candidate 1.326), literal transitions
0.1815/visit (0.1816), 29.3 LONG visits per distinct word (24.8), 0.044 frames/kB, CRC 8/8. The per-visit shares the
pricing uses transfer; the candidate's x1 scaling (per-LONG ratios on x1 LONG, literal shares scaled) is reasonable.
The fresh set's higher LONG transition rate would raise mispredicts slightly (L2 gross up, shipped baseline up);
it does not change any decision.

## 2. Arithmetic: reproduced
price_check.py recomputes every decision cell from the cited rows (le16 0.52 i9p:4975; long visit 9.43
release-prices:43; settle rows i9f p5 / i9p:5234 / pf model / i9p:5220; L5 2.13; central levers 2.69) and agrees to
0.01 ms: H rows 7.56 / 7.62 cyc (+0.58 / +0.96 ms over T2 40.54) at pf-model / atlas+L5 settle; PMU 8.02 / 8.09
(+3.11 / +3.48). T2 settle threshold with levers 0.0664 (H), 0.0544 (PMU). Needed lever saving at H/pf-model 3.27 ms =
0.602 cyc vs central 2.69 ms = 0.494 cyc. VW = 0.467 + 1.727 + 0.25 = 2.444 cyc = 13.30 ms.

## 3. Soundness findings
1. **STOP is price-hinged, not robust.** The decisive margin at H rows is +0.58 / +0.96 ms (0.11-0.17 cyc/visit,
   1.4-2.4% of the 40.54 ms budget), and it flips at settle <= 0.0664 ns/B (crc_unfused+RLE1-free row is already inside,
   -1.17). The candidate states the threshold, so the STOP is honest in scope; it must be read as "count levers are
   worth <= ~0.5 cyc/visit central (charged), short of the gap on today's settle kernels", not as a count obstruction.
   Every correction I can find moves the spelling basis UP (s3.3), which strengthens the STOP; only a cheaper settle
   (typed hole (a)) escapes it. Count levers' uncharged ceiling (18.26 ms) exceeds the gap, so the STOP rests on the
   charged mispredict/test rows (branch_miss 3.65 i9p:5146) and on VM reject-only regressions; those are cited.
2. **Bound VW is not a lower bound for the model as stated.** Model VW allows "any vectorisation"; V2's 0.467
   stores/visit assumes no cross-class register assembly (an inline word can be loaded and blended with adjacent
   literals, or overlapping blind stores used), and V1's 14 cyc/64 B is one CRC kernel's port-5 count, not a floor
   for all CRC schedules (table lookups on load ports can be mixed in). Rigorous in-scope: byte stores 0.2467 + the
   p5 CRC kernel = ~1.97 cyc/visit (the candidate also gives this). Both loosenings only LOWER the bound, so the
   conclusion "no count obstruction; the stage is realisation-bound" is unaffected. Relabel 2.44 as "bound under
   class-separated stores and the p5 CRC kernel".
3. **Frontier correction unsupported as stated.** The candidate re-prices "today" bottom-up (H rows 38.7-49.2 ms,
   5.33 cyc spelling) and declares the pf 2.275 ns (11.10 cyc) stage stale, concluding spell_settle "no longer blocks
   T2" (110.28 <= 119.16). Staleness is real (plan.py:355: spell-inline-long and atlas-settle-v6 ship after the
   pricing). But:
   - the replacement is a sum of 1T micro-primitive rows clock-scaled to 10T (0.48 -> 0.52), not a stage
     measurement. The cost map's own stage rows (stage_table.out) give a per-visit spelling base of 0.606 x 37.67 ms /
     m = 0.859 ns 1T (4.55 cyc) in the 1T spelling stage, whose long term (0.394 x 37.67 / 1.708M = 8.69 ns) already IS
     the #3877 long-visit measurement the candidate uses. That stage's whole spelling is 7.51 cyc/visit before settle;
     the micro row word_copy_le16 (2.54 cyc) omits code read, dst prefix, loop/branch and page handling. The
     candidate's own PMU in-situ short code (2.98 cyc) is closer, and on that basis every today-settle row stays over
     T2 after levers (+1.35 to +3.48 ms).
   - pf/1T for this stage is 1.604 vs 1.13-1.15 for chase, pass1, elimination (clock alone 1.085). Neither the H nor
     the PMU basis carries any 10T-specific excess. If part of it is real (worker plumbing, output bandwidth, L3
     sharing), the correction shrinks.
   - prices.md s8: a stale price ranks, it does not size; the replacement is equally unmeasured at 10T.
   So "spell_settle's T2 cut is 3.3-8.7 ms, not 19.9" should enter the frontier as CONDITIONAL on the R6 decision
   experiment (spell_settle in-situ split on the i9), not as a correction. The direction (19.9 is too high) is
   plausible.
4. **Exactness: holds.** L1 is trivially exact (literal code = byte). DeferredSpell.lean checks with
   `lean +leanprover/lean4:v4.37.1` (no sorry); its scope is one page's short pass then that page's LONG copies.
   Cross-page/cross-lane blind-store spill ordering is outside the file but inherited unchanged from Open's shipped
   blind stores (a deferred LONG copy only writes its own region, which lies after the page's earlier visits), so no
   new hazard. L5 tests every seam (the counterexample is right), RunUnfinished is caught, the CRC still folds every
   byte. No walk is skipped, so the R7 contract holds trivially (no class-H certificate needed); periodic blocks
   via R1 Q1 as charged today.
5. **Missing charges:** none that changes a decision. Minor: L1 and L2 both rewrite the main loop and are composed
   additively (unverified interaction); L2's >= 65,536 B length fallback and u16 table read are uncharged (negligible).
   The largest omission is in the "today" basis (finding 3), not in the levers.

## 4. Check verdict (data for the principal)
- STOP (count premise, scope VW, cited rows): **UPHELD, price-hinged** (margin +0.58 to +0.96 ms at H; +3.1 to +3.5
  at PMU in-situ). Corrected central: spell_settle after central levers 43.64 ms x1 (PMU basis, pf-model settle; range
  41.12 H .. 44.02 PMU+atlas/L5) vs T2 40.54.
- No IMPOSSIBILITY: correct. The rigorous forced-work floor is ~1.97 cyc/visit (2.44 under the stated restrictions);
  the 5.78-cycle floor is a loop-shape floor.
- Typed-hole handoff (a) settle <= 0.0664 ns/B, (b) in-situ short code, (c) L1/L2 net: correctly Open-internal.
- Frontier correction: DOWNGRADE to CONDITIONAL (needs a 10T in-situ stage measurement); do not reduce the 45.3 ms
  T2 programme by 11.2-16.6 ms on this evidence.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R9/checks/spell-settle-census
python3 -B recount.py 13 63 130 200 237 299 346 413 > recount8.out      # < 1 s
python3 -B recount.py 1 52 110 165 218 274 332 384 > recount_fresh8.out
python3 -B price_check.py > price_check.out
```
