# RANKING-2 - skeptical independent ranker across R1 and R2

Status: FINAL (2026-12-24). Build-free. Scripts and raw outputs: `rounds/R2/ranking-2/` (replay at the end).
Inputs: BRIEF, map/* (6 parts), principal notes P1-P10 (incl. P10 addendum), holes-output.txt, all 13 R1 candidates
and 12 R1 checks (group-motion-lcp check still running: design findings D1-D5 used), all 5 R2 candidates and checks.
RANKING-1 was not read (independence).

## Verdict

No R1 or R2 mechanism clears its budget with margin at checked prices, so the **native lane is empty**.
- The best survivor is cut-orbit-bands. Its checked central (38.59) clears the stale pf budget (39.79) by 1.20 ms
  (0.15 bar). It fails the budget implied by the shipped elimination price by 3.31 ms.
- P10 (native, measured) shows that band-for-band constructors floor at Open's per-band cost.
- Every other mechanism is STOP or IMPOSSIBILITY, or sits below the bar at the best-evidenced prices.
- The R1/R2 levers sum to about 13 ms at skeptical central values, 19% of the 69.74 ms 10 GB/s need.

Three new, decisive observations:
1. **One price decides three mechanisms.** The literal-visit spell price lambda decides identifier-core, lyndon C-thin
   and literal-streaks. At the i9 primitive (word_copy_le16 0.48/0.52, i9p:4975) all three are below the bar. They
   reach it only at lambda >= 0.563/0.82, >= 0.82 (new, section K4) and >= 1.646 (never at any row).
2. **Pass 1 must be included.** At Open's own floors, every hole that excludes Pass 1 has a 10 GB/s cap below Open's
   floor sum for that hole. Only Runs->Output has headroom (+14.81 ms), and it needs 82% of Open's whole floor gap.
3. **The P9.3 trigger is met, but it buys about 0.3-0.7 bar.** The streaming-induction arrival law (Pass 1 writes
   F-ordered per-byte tables through cursors) is exactly what P9.3 asked for: a reason to expect pieces to come free
   from Pass 1. But the saving is only 2.6 ms (tower) to 5.4 ms (P8), so no mechanism crosses to "clears with margin".

## Conventions
- **Skeptical central:** the whole-call saving at checked prices with every oracle charged, plus the conditional
  repricings below. Each repricing is labelled.
- **Worst:** the lowest defensible value.
- **Paid:** the construction body the mechanism must pay, in ms x1 pf. Bar 8.05 pf / 10.58 direct; 10 GB/s needs
  69.74 ms net (prices.md s2).
- **Stale stage prices** rank ideas but do not size savings (prices.md s3 caveat). VM numbers are used only to
  reject.

## Calibrations (ranking-2/checks.py -> checks.out; cthin_*.py -> cthin_*.out)

**K1. Open at its own 10T floors** (prices.md s3 floor column) against the 10 GB/s caps (prices.md s2).

| hole | Open at floors | 10 GB/s cap | headroom |
|---|---:|---:|---:|
| Runs->Output | 104.35 | 119.16 | +14.81 |
| ThinQ+Strips->Output | 86.96 | 85.76 | -1.20 |
| ThinQ+Bands->Output | 61.96 | 37.91 | -24.05 |
| Links->Output | 56.24 | 28.92 | -27.32 |

- Tour->Output and Strips->Bands replace less than 69.74 ms, so neither has a cap.
- The 10 GB/s destination is arithmetically inside Open's constant-factor envelope only on Runs->Output. It needs
  69.74 of the 84.55 ms gap between stale stages and floors: 82% capture, Pass 1 included (Pass 1 gap 16.03 ms).
- CONDITIONAL: the i9f floors are hard/plausible-cycle floors, not achieved kernels.

**K2. Stale-budget correction for Strips->Bands** (CONDITIONAL estimate).
- The stage elimination of 29.35 ms decomposes as 2,668,970 steps x elim_step_l2_prod 6.19 (16.52 ms) plus implied
  puts of 12.83 ms (7.79 ns/put).
- The shipped V6b step at elim_step_l2_v6 4.5 (i9p:5012-5019, 10T, excluding put) gives 24.84 ms (-4.51).
- Strips->Bands replaced work: 47.84 -> 43.33. Bar budget: 39.79 -> **35.28**.

**K3. Literal-visit price lambda.**
- Evidence: word_copy_le16 0.48/0.52 (i9p:4975, H); the VM band 0.466-0.667 (reject-only); the stale model split
  1.121 (prices.md s3 weights: 0.493 x 60.43 / m).
- Thresholds to reach the bar: identifier-core D2 >= 0.563 (opt) / 0.82 (meas); C-thin >= 0.819; literal-streaks
  >= 1.646.

**K4. New: C-thin is credited with the wrong visits.**
- The candidate and check credit each removed visit with the AVERAGE marginal visit, 3.38 ns (chase 1.43 + spell 1.73
  + wire 0.22).
- Measured removed-visit class mix (the checker's greedy4 selection; 8 blocks 1,47,120,41,218,305,387,399; s=5.5):
  - at VV 2.70: literal 0.819 / inline 0.152 / long 0.029;
  - at VV 3.38 (4 blocks): 0.801 / 0.166 / 0.033;
  - against 6.4% long spells across all visits.
- Class-weighted credit: 2.45 (lambda 0.48), 2.63 (0.67), 3.08 (stale 1.121).
- Checker greedy4 rerun, ms x1 for s = 11 / 5.5 / 0 (oracle selection, chains free, no predictor):

| VV (ns/visit) | ms x1 |
|---|---|
| 2.43 | 6.33 / 6.69 / 7.08 |
| 2.70 | 7.61 / **8.00** / 8.43 |
| 2.95 | 8.85 / 9.28 / 9.75 |

- Break-even is therefore a credit of 2.70 ns, i.e. **lambda >= 0.82**, before any predictor is paid for.

**K5. Tower (cut-orbit-bands) repricing, pf ms x1.**

| body | ms | vs stale budget 39.79 | vs V6 budget 35.28 |
|---|---:|---:|---:|
| candidate | 33.86 | +5.93 | +1.42 |
| check central | 38.59 | +1.20 | -3.31 |
| P9.3 realised 2.85 ns per root/search event, + C1/C2/C3 | 38.54-40.04 | +1.25 to -0.25 | -3.26 to -4.76 |
| + one data-dependent exit per band (P10: 1-2 per band; branch_miss 3.65 i9p:5146, 3.02 ms) | 41.61-43.06 | -1.82 to -3.27 | -6.33 to -7.78 |
| arrival-law setup (radix 3.10 -> 0.51, CONDITIONAL proxy rand_hop_mlp_open_l1 0.67), from the check central | 36.00 | +3.79 | -0.72 |

- Open's arena + elimination + seal at floors is 25.01, so the tower never beats Open at Open's floors.

**K6. Identifier floor** (P6, CONDITIONAL: one random L2 gather per identifier visit).
- 11,467,407 visits x rand_hop_mlp_open_l2 1.33 (10T) = 15.25 ms (13.19 at the 1T price 1.15).
- Links->Output: D1 13.85 + 15.25 = 29.10 > cap 28.92.
- ThinQ+Bands->Output: 8.81-10.87 ms remain for wiring, bands and 15.1M other visits, i.e. 0.58-0.72 ns/visit.

**K7. Composition.**
- Skeptical centrals: tower 4.74 + identifier 2.18 + C-thin ~2 + group-motion ~2 + settle 1.28 + literal-streaks
  1.08 = **13.3 ms**. Arena fusion adds 3.77, but only without the tower.
- The sum passes 69.74 only at candidate-level upper ends (74.45) with every oracle allowance free and no overlap
  haircut. In reality, the literal-visit levers share the same literal visits and the copy-type levers share the
  same chase visits.

## Ranking (worst defensible first, then skeptical central; ms x1 pf unless noted)

| # | slug | rd | status after checks | central | worst | paid | uncert. | decisive reason |
|---|---|---|---|---:|---:|---:|---|---|
| 1 | cut-orbit-bands | R2 | CONDITIONAL, not with margin | 4.7 (9.3 vs stale) | ~0.3 | 38.6 (32.8-43.1) | high | K5. The bound is <= 7.3 ns per root/search event all-in (IPC >= 2.3-2.5), contradicted by P9.3/P10 relatives. Exact (233/233 + 838,662 exhaustive), but a malformed-L hang needs the chain-cycle guard. |
| 2 | streaming-induction | R2 | route STOP; offline arena fusion not excluded | 3.77 | ~0 | ~5.1 | med | Fusion ceiling 8.6 (1.07x bar) needs fused node creation <= 5.3 cyc/strip against a plausible 33. Online members <= 7.09 at hard floors. IMPOSSIBILITY for Open's elimination order. Spin-off: the arrival law. |
| 3 | identifier-core | R2 | price-conditional STOP | 2.2 (meas, branch-free) | -2.6 | 101.2-105.5 body (replaced 107.65) | high | Opt -6.43/-6.89 vs -8.05. The -8.98 hop gain rests only on an LRU model (A1); without it, opt is +2.55. Reopens at lambda >= 0.563/0.82. Ceiling 7-14 (Links->Output), <= 23 (Runs->Output). |
| 4 | lyndon-cycle-splitting (C-thin) | R1 | OPEN-CONDITIONAL -> STOP at current lambda | ~2 | 0 | ~5.4 + predictor | high | K4. The oracle-selected, predictor-free ceiling is 6.3-7.1 at lambda 0.48 (11-12 only at the average-visit credit). A predictor (R4) costs extra and is moot unless lambda >= 0.82. |
| 5 | group-motion-lcp | R1 | CONDITIONAL direct under A1 (check running) | ~2 | <0 | 6.86 + A1 parse | high | pf fails the bar even under A1 (+7.59). Direct +12.39 -> ~8.2 if a piece-step costs the #283 measured 3.213x chase (check D5, reject-side analogue). G4 iff false at J = lcp+1 (check D1). Band-boundary splits uncharged (D2). |
| 6 | settle-algebra | R2 | STOP | 1.3 (3.43 without per-gap mispredicts) | <=0 | 7.0-7.3 | low | Corrected net <= 7.44 (atlas) < 8.05 at every row. Break-even 0.1019 ns/B > max row 0.095. C.10 in-situ marker 8.4-16.4 ns/visit. Never a 10 GB/s lever (settle 14.5-19.9). |
| 7 | literal-streaks | R1 | STOP | 1.1 (lambda 0.48; 4.91 at stale 1.121) | <0 | 10.36 (optimistic) | low | 5,980,130 dead rows x (1.433 + lambda) - 10.36. The bar needs lambda >= 1.646. |
| 8 | cut-orbit-copy-lengths | R1 | STOP (price) | 0 | <0 | - | low | Best +6.1 only at floors with no lane (1.9 below bar). P_1 >= runs(L_R) - pieces(tau) - 255. |
| 9 | orbit-ruling-sets | R1 | STOP; lazy-claim CONDITIONAL | 0 | <0 | - | low | Ceiling 42.21 < 69.74. The lazy-claim variant (<= 13.5 gross) needs c_t <= 0.28 ns; the nearest measurement is 11x over. |
| 10 | periodicity-cyclic | R1 | Q1 contract mandatory; Q2 STOP | ~0 (ceiling 0.975) | 0 | ~0.001 | low | A correctness contract (gcd of maximal run widths), not a lever. |
| 11 | cylinder-copies | R1 | STOP | 0 | 0 | - | low | The free-everything, lane-safe fixed-k ceiling is below the bar. Needs source discovery < 0.3 ns/visit. |
| 12 | phrase-end-ranks | R1 | IMPOSSIBILITY (scoped) | 0 | 0 | residual 20.0 pf / 40.7 direct | low pf / med direct | 10 GB/s needs >= 17.4 ms of forced selects against an 11.07 ceiling. pf bar excluded; the direct exclusion is weak. |
| 13 | lex-phrase-starts | R2 | IMPOSSIBILITY (scoped: RS, A-IND) | 0 (-5.7) | <0 | 63.40 at floors | med | Route I 63.40 > 57.67/58.27 pf. Window acquisition >= 112.1 > 82.87 direct. The lower-bound-length escape nets about 1.8 worse. |
| 14 | sadic-grammar | R1 | STOP | 0 (<= -4.0) | <0 | >= 94.6 | low | pir non-step 94.6 > 90.61. Steps >= P0 - P_K, with P0 = 0.514 m. |
| 15 | kempa-lz | R1 | STOP | 0 (-55.8) | <0 | 236.6 | low | 236.6 > 180.85. Reopens only with an L2 Psi^4 at <= 1.76 ns/step (realistic ~4). |
| 16 | compressed-permutation-ops | R1 | IMPOSSIBILITY (T1/T2, L1); G2 price STOP | 0 | 0 | - | low | Literal floor P_1 = 0.540 m. |
| 17 | oracle-price-list | R1 | price list; row 1 open | 0 (no constructor) | - | acquisition <= 72.0 (A_10, 4.76 ns/run) | med | A free LZ77 oracle in Open's frame nets 66.15 < 69.74 (A_10 -5.17). BMS/lex inputs: one giant SCC. |
| 18 | visit-lower-bound | R1 | bound (scoped) | 0 (closure tool) | - | - | low | D1 13.85 pf / 55.19 direct. A1 >= 0.493 m. Per-run local tours >= 139.5. a0/a1 and S_B stepping UNDECIDED. |

## Native lane: EMPTY

The selection rule requires a checked cost that clears the budget with margin. Nothing qualifies.
- cut-orbit-bands: +1.20 ms on a stale budget and -3.31 at the V6 repricing (+3.79 / -0.72 with the CONDITIONAL
  arrival law). The check's own range spans -2.95 to +6.98, and P10 measured a band-for-band floor.
- No other entry has a positive margin.

These three measurements are not lane survivors. They are the cheapest experiments that would change this ranking,
and each can only close a mechanism or reopen it narrowly:
- **M1. In-situ literal-visit spell price lambda.** Use identifier-core's paired D0 pack8 on S12, on the i9; the VM
  can only reject. If lambda <= 0.56, identifier-core, C-thin and literal-streaks all close.
- **M2. The arrival-law per-strip increment in Pass 1's thick-strip handler** (the measurement streaming-induction
  proposes). It decides P9.3's trigger: P8 F-piece table 5.9 -> ~0.5 ms, tower radix 3.10 -> ~0.5. It also decides
  the offline arena fusion (<= 5.3 cyc/strip).
- **M3. The tower walk alone against fsim on the VM** (reject-only). It rejects if a root/search event costs more
  than 1.3-2.2 fsim steps. P10's per-band evidence predicts rejection.

## Closed routes (decisive bound)

1. **10 GB/s inside Strips->Bands or Tour->Output, at any cost.** Replaced work is 47.84 (43.33 at V6) / 60.58, below
   the 69.74 needed. This covers cut-orbit-bands, P8/P10, streaming-induction and settle-algebra.
2. **10 GB/s inside Links->Output** (CONDITIONAL on P6). D1 13.85 + 11,467,407 x 1.33 = 29.10 > cap 28.92. At the 1T
   price this leaves 0.12 ns per other visit.
3. **10 GB/s inside ThinQ+Bands->Output, in practice** (CONDITIONAL on P6). That leaves <= 0.58-0.72 ns per
   non-identifier visit, including wiring and bands, against a 37.91 cap. Open's floors there are 61.96.
4. **The copy route in Open's frame.**
   - A free LZ77 oracle nets 66.15 < 69.74 (A_10 -5.17).
   - lex/Phi BMS inputs have no cheap exact consumer (one giant SCC; -470.9 as given).
   - Route I via lex phrase starts: 63.40 > 57.67 pf at floors (scoped: RS + A-IND).
   - Window acquisition >= 112.1 > 82.87 direct.
5. **Settle/CRC algebra.** The whole settle is 14.5-19.9 < 69.74. The bar is closed at every price row: corrected
   <= 7.44 < 8.05, break-even 0.1019 > 0.095 ns/B.
6. **The identifier-class path.** Ceiling <= 7-14 (Links->Output) / <= 23 (Runs->Output). Bar closed while
   lambda < 0.563.
7. **Online induction.** IMPOSSIBILITY for Open's right-end order: the last D-item holds row n-1. Online members are
   <= 7.09 at hard floors.
8. **S-adic self-coordinate induction.** Steps >= P0 - P_K; pir non-step 94.6 > 90.61.
9. **Fixed-power sampling (Psi^k).** 236.6 > 180.85.
10. **Translation, orbit and cylinder copy families as 10 GB/s levers.**
    - orbit-ruling: ceiling 42.21.
    - cylinder: free-everything ceiling below the bar.
    - L1 literal floor P_1 = 0.540 m.
    - cut-orbit-copy-lengths: P_1 >= runs(L_R) - pieces(tau) - 255.
11. **literal-streaks at every price row** (needs lambda >= 1.646 > 1.121).
12. **Lyndon C-thin at the best-evidenced lambda.** Oracle-selected and predictor-free, it reaches only 6.3-7.1 < 8.05
    (K4). It reopens only at lambda >= 0.82.
13. **Band-for-band interval-walk constructors as decisive bar levers.**
    - P10: prb is 1.32-1.40x Open's replaced stages; i9 cachegrind shows equal L2 misses.
    - The tower check central fails the V6 budget by 3.31.
    - **Fewer bands alone:** maximal 598,260 vs sealed 827,858, x (seal 11.68 + band_ns 3.76) = **3.54 ms** < bar.
14. **Composition of the R1/R2 levers, in practice, not rigorously.** 13.3 ms at skeptical centrals; it exceeds 69.74
    only with every oracle free and no overlap (74.45).

## Untested premises (what each decides)

- **U1. lambda in situ** (M1). Decides identifier-core, C-thin and literal-streaks (K3 thresholds).
- **U2. Tower event realisation.** <= 7.3 ns per root/search event all-in and <= ~5 ns per band, with branchless
  band/child select and root refill, bounded buffers, u16 width checks and the chain-cycle guard.
- **U3. Shipped stage prices (V6b/BM8/P6/T5).** Every near-bar verdict flips on stale vs shipped: tower +1.20,
  fusion 1.07x, identifier 0.563. Only V6 elimination has a row (K2).
- **U4. The arrival law.** Pass-1 cursor writes at ~0.67 ns/strip (proxy) and fused node creation <= 5.3 cyc/strip
  (M2). Exactness at the primary row and on periodic blocks is not yet replayed.
- **U5. A-IND.** Partial induction fixing (pi_H, d) in <= 0.488 r steps (pf) or <= 0.827 r (direct). Also
  RS-completeness of the acquisition classes, which is an enumeration, not a theorem.
- **U6. The P6 identifier gather floor**, which closes routes 2 and 3 only conditionally, and identifier-core's LRU
  co-travel model A1 (-8.98).
- **U7. group-motion-lcp.**
  - A1: a free group-aligned parse, with a residual that must be <= 2 ms for 25.7-36.6K groups.
  - The certification lemma (G4 is false at J = lcp+1).
  - D2 band-boundary splits (final nodes are 1.42x pieces).
  - D5 bookkeeping ratio.
- **U8. Lyndon run-only predictor (R4).** Moot unless U1 gives lambda >= 0.82.
- **U9. visit-lower-bound offset rules a0/a1** and bookkeeping-free S_B stepping (UNDECIDED).
- **U10. Remaining reopen thresholds:** orbit lazy-claim c_t <= 0.28 ns; Kempa L2 Psi^4 <= 1.76 ns/step.
- **U11. oracle-price-list row 1:** a full left-to-right copy parse from runs + primary at <= 4.76 ns/run. No
  constructor is known.
- **U12. Joint reachability of the i9f floors:** 82% capture of the 84.55 ms gap (K1).
- **U13. P8-SIMD.** P10's estimate is 50-55 ms VM against Open's ~55, with about 20 ms of refills unmeasured. With
  the arrival law it is about 42-47 VM, but this is VM-only, so it cannot confirm.

## Wave-3 seeds (build-free, each with its changed premise)

- **W3-1. Identifier gather lower bound.**
  - Changed premise: lower-bound the identifier visits over ANY visit order consistent with the tour, not Open's
    order.
  - Method: stack distance of the identifier rows' table lines, plus an exchange/adversary argument, on 8 blocks.
  - Decides: whether routes 2 and 3 close rigorously, which would leave 10 GB/s room only in Runs->Output.
- **W3-2. A-IND oracle census.**
  - Changed premise: partial induction stops per phrase as soon as (pi_H, d) is fixed.
  - Method: measure the oracle-minimum step count against 0.488 r / 0.827 r.
  - Decides: the last copy window (lex-phrase-starts).
- **W3-3. Pass-1-native piece tables (arrival law).**
  - Changed premise: the F-ordered strip-image/F-piece table is a by-product of Pass 1's per-byte cursors
    (capacity floor(count_c/17)+1), not a radix pass or a separate table build.
  - Method: verify exactness on 8 blocks (arrival order == F order for every entry; primary-row split; gcd periodicity
    contract; RLE1 seams untouched), then reprice P8-SIMD and the tower against the V6 budget 35.28.
  - Decides: whether P9.3's trigger buys >= 1 bar.
- **W3-4. Predicated band emission.**
  - Changed premise: per-band decisions (terminal exit, fresh/reuse, band-start piece, child select) are data
    (masked stores into bounded buffers), not branches.
  - Method: count them and measure their empirical entropy per band on the captures; price them as uops at a stated
    IPC from the cited rows.
  - Decides: whether ANY band-for-band constructor can undercut Open's per-band cost by >= 8.05 ms, which would open
    or close the whole interval-walk family at the bar.
- **W3-5. MTF-window determinability.**
  - Changed premise: Pass 1's MTF ranks are free side information in a local coordinate system, not just L.
  - Method: for strip F-bucket position, thin-queue order, band starts, literal-streak/identifier membership and
    C-thin selection, measure the smallest window of MTF records that determines each, on 8 blocks.
  - Decides: which downstream work Pass 1 could emit at <= its floor increment. Runs->Output is the only frame with
    10 GB/s room (K1), at <= 7.87 ns/run all-in.
- **W3-6. A restaged price sheet.**
  - Changed premise: budgets come from shipped kernels, not stale stage pins.
  - Method: re-derive every bar budget from post-pin rows where they exist (K2 is the only one now) and list the
    missing rows.
  - Decides: the sign of every near-bar verdict above (tower, fusion, identifier, group-motion).

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/ranking-2
python3 checks.py > checks.out                       # K1-K7, J (arithmetic only, < 1 s)
python3 cthin_class.py 1.43 2.70 9.4 1 47 120 41 218 305 387 399   # K4 class mix (~60 s)
python3 ../../R1/checks/lyndon-cycle-splitting/greedy4.py 1.43 2.70 9.4 1 47 120 41 218 305 387 399  # K4 (~50 s)
```
