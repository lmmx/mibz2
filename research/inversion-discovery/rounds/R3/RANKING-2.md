# R3 RANKING-2: independent skeptical ranker across R1, R2, R3

Status: FINAL (2026-12-24). Author: R3 ranker 2 (skeptical). Build-free: arithmetic, plus one Python + numpy census
that uses sa, lcp and T as counting oracles only. Scripts and raw outputs are in `rounds/R3/ranking-2/`:
- `arith.py` writes `arith.out` (calibrations).
- `visit_pop.py` writes `visit_pop.out` (visit-population census) on 8 fresh blocks:
  - fit: 5, 43, 71, 93;
  - held-out: 257, 285, 315, 327.

Rule followed throughout: an optimistic price counts as wrong until a check or a measurement confirms it. Ranking is by
the skeptical central, with the worst defensible value shown. VM timings are used only to reject.

## Verdict

1. **No R1-R3 mechanism has a checked margin at shipped prices.**
   - The operative Strips->Bands budget is **35.28** ms x1 pf: replaced work is 43.33, with elimination at
     elim_step_l2_v6, prices.md:106, i9p:5012-5019. This is R2 RANKING-2 K2, the budget the principal uses (P10.3) and
     the one the R4 simd-realisation check uses.
   - The two best skeptical centrals are:
     - C-thin forest DP (R1, realised in R4 and R5): 5.73;
     - the K-T form of R3 post-p8-residual (P10-SIMD, R5): 5.58.

     Each is about 0.7 bar, against the 8.05 bar.
   - Nothing reaches 1 bar at its central, and nothing approaches 10 GB/s (69.74 ms net).
2. **Native lane: no lever is admitted.**
   - The principal's P8 lane work (P9-P10.4) was justified, and it is complete. It turned the wave-1 cost-bound
     survivor into measured, exact STOPs for the whole scalar forward family.
   - R3 FT (forward-band-sim) is **not justified as a lever**:
     - Its checked margin of +0.45 ms holds only at the stale budget and at an unbuilt event price (A-ev 6.19 ns).
     - At V6 it fails by 4.06 ms (Tier B) or 2.95 ms (B-seq). It would need an event costing at most **5.02-5.30
       ns all-in**.
     - Projected from the family's own measured VM unit prices, FT costs **0.78-1.15x Open's replaced share**
       (central ~0.96x) against a kill line of 0.814x.
   - If anything is built at all, it should be one family-closing decision run (section 3).
3. **Closures.** Section 4 lists 14, each with its decisive bound. Two of them are new or sharpened here:
   - FT's projected realisation, which closes the scalar forward family at the bar;
   - a fragility in the Links->Output 10 GB/s closure.
4. **New counted fact** (fresh 8 blocks). LZ77 phrases of 64 B or more make up 0.0208 m phrase ends. They wholly
   contain **0.439 m** of Open's visits, including:
   - **55.6% of the non-identifier literal visits**;
   - 19.7% of the identifier visits.

   The non-identifier literal visits, 0.406 m in all, are:
   - 71.8% digits or hex letters;
   - 83.2% in thin runs of width 2-16, i.e. repeats of low multiplicity.

   This sizes a bar-level copy hybrid (seed W4-2). It also shows that the P6 identifier floor, which carries the
   Links->Output 10 GB/s closure at a margin of 0.18 ms, counts about 3.0 ms of identifier visits that a copy could
   produce.

## 1. Conventions and calibrations (`arith.out`)

All figures are ms x1 par_fused (pf), with prices at 10T.
- Saving = replaced work - mechanism cost.
- The bar is 8.05 (prices.md s2).
- 10 GB/s needs 69.74 net.

| item | stale | V6 (operative) |
|---|---:|---:|
| elimination | 29.35 (11.00 ns/step) | 24.84 (9.31 ns/step all-in) |
| Strips->Bands replaced / budget | 47.84 / 39.79 | **43.33 / 35.28** |
| FT Tier B 39.34 (A-ev): saving; break-even event | 8.50; 6.32 ns | **3.99 (0.50 bar); 5.02 ns** |
| FT B-seq 38.23 (A-ev): saving; break-even event | 9.61; 6.66 ns | **5.10 (0.63 bar); 5.30 ns** |
| P10-SIMD K-T, M-realised 34.7-40.8 (R5) | 10.09 [7.04, 13.14] | 5.58 [2.53, 8.63] |
| word-dag FT 38.76 [34.0, 43.9] (R4 check) | 9.08 | 4.57 [-0.57, 9.33] |
| tower 38.59 [32.8, 42.7] (R2 check, before realisation) | 9.25 | 4.74 [0.63, 10.53] |
| P8-SIMD K-T M 40.17-41.56 (R5) | 6.97 | 2.46 [1.77, 3.16] |
| prb3 scalar all-in, 0.668-0.728 C0 (P10.4 + P9 pieces) | | -9.4 to -14.1 (1.22-1.33x Open replaced) |

### FT realisation projection (VM, reject-only)
The projection uses only the forward family's MEASURED VM unit prices:
- C0 is 430 us/blk, and Open's replaced share is 0.549 C0 = 236 us/blk (P10).
- One serial own lookup costs ~6 ns (P10.2). An FT event does at least that much: idx6, an 8-wide compare and a rec
  load.
- Band control costs ~6 ns per literal band and ~15 ns per non-literal band (P10.4). In the optimistic corner it is one
  exit mispredict at 8.5 ns (FT check).
- Records plus tape cost ~5 ns per band (P10.2).
- The pieces table costs 39 us/blk (P9) plus a record build of ~30 (P10.4). In the optimistic corner it is ~5 ns per
  piece (P10.4 lever b).

It applies them to FT's exact counts from its check: 3,204,281-3,372,000 events; 827,858 bands; 1,272,957 pieces;
283,246 splits; 579,899 rigid tests; 544,612 roots.

| corner | events | tables | band ctl | records | splits+rigid+roots | reorder | total us/blk | x Open replaced |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| optimistic | 82.5 | 27.3 | 30.2 | 17.8 | 18.1 | 7 | 182.9 | **0.775** |
| measured-today | 115.8 | 74.0 | 35.6 | 17.8 | 18.1 | 10 | 271.2 | **1.149** |

The kill line is 0.814x at the V6 bar ratio (0.447 C0, 192 us/blk) and 0.832x at the stale ratio (0.457 C0). FT passes
only in the corner where every fixed cost is already optimised and an FT event is no dearer than prb's simplest
lookup. The central, 0.96x, is about +1.6 ms at V6. This agrees with P10.4, which caps the family at about 1 bar, and
with the FT check's VM lower bound of 178 us/blk, which leaves 18 us/blk for eight uncharged items: idx6, the rigid
test, records, splits, chain copies, band records, LONG and the reorder.

### Construction count lever (R4 construction-lower-bound and its check)
Up to 1.73-1.80M of Open's 2.67M steps are removable in model M, and only if junction tags are free:

| price per removed step | lever |
|---|---|
| 5.33 floor | 9.2-9.6 ms |
| 4.50 (V6 excl. put) | 7.8-8.1 ms |
| 9.31 (V6 all-in) | 16.1-16.8 ms (2.0-2.1 bars) |

The junction half alone, 0.92M steps, is 4.1 / 4.9 / 8.6 ms at those prices. Every forward or tower construction
performs 0.887-4.21x Open's events, so none of them can capture this lever on count.

## 2. Ranking (skeptical central; whole-call saving in ms x1 pf; V6 budget where the hole is Strips->Bands)

| # | mechanism (round) | central [range] | paid construction | uncertainty | decisive reason |
|---|---|---:|---|---|---|
| 1 | C-thin oracle-free forest DP (R1 lyndon-cycle-splitting; R4 realised 6.06; R5 i9) | 5.73 [-1.73, 7.30] | forest DP + run index (L3-class tables on the i9) | medium | its best i9 corner, 7.30, is below 8.05, so it stops alone; it is only a composite component (W4-3) |
| 2 | P10-SIMD K-T (R3 post-p8-residual SIMD form; R5 i9) | 5.58 [2.53, 8.63] | 37.75 [34.7, 40.8] (all of Strips->Bands) | high: unmeasured K-T lane-step, path-cache stores 0.10-0.50 ns, band control <= ~11-15 ns (R5-A1..A3) | the only member whose best corner clears the bar at V6; parked behind N1 |
| R4 ref | word-dag FT (R4; FT's SIMD-shaped sibling) | 4.57 [-0.57, 9.33] | 38.76 [34.0, 43.9] | high: needs an FT-shaped SIMD event <= 3.21 ns | check: VM central 0.48 C0 is above its own 0.457 kill line |
| 3 | streaming-induction, offline arena-into-Pass-1 fusion (R2) | 3.76 [0, 8.6] | fused node creation <= 5.3 cycles/strip | medium | ceiling = the arena pass; a constant-factor Open tweak, left to the typed-hole campaign (P10.3) |
| 4 | literal-streaks (R1) | ~3 [0, 4.91] | 10.36 (optimistic items) | medium: rests on the stale 1.121 ns/visit spell credit (U9) | below the bar even when optimistic |
| 5 | P8-SIMD K-T (R4 simd-realisation; R5) | 2.46 [1.77, 3.16] | 40.87 [40.17, 41.56] | medium | R4 check: STOP at realistic prices; gather form STOP on the i9 (GDS) |
| 6 | FT forward interval tower (R3 forward-band-sim) | +1.6 [-6.5, +9.8]; A-ev tiers 3.99 / 5.10 | 38.23-39.34 at A-ev; projected 0.78-1.15x Open's replaced | high: event price, band control and tables all unbuilt | 1.20x Open's events: it can win only on per-event price; V6 break-even 5.02-5.30 ns/event |
| 7 | adaptive-retained-set M2 (R3) | 1.19 [1.19, 2.66] | links 7.69 at 7.4 ns (interval_isect, grade M) + width test | medium | margin 0.17 ns per removed visit against 1.15 needed (fresh 8); 9.29 only if links cost 5.0 ns, records 4.17 and allowance F applies |
| 8 | pass1-without-arena (R3) | 0 [-0.73, 0] | Pass 1 21.86 (bottom-up) | low | exact null: Pass 1 does no arena-specific work |
| 9 | group-motion-lcp V5-D (R1) | ~0 (-0.08) | chase-order pre-pass | low | R5: STOP on both routes, even with A1 free |
| 10 | orbit-ruling-sets lazy claims (R1) | <= 0 [ceiling 13.5] | claim scratch | high | i9: the DRAM variant stops; it needs an L2-windowed scratch and c_t <= 0.24 ns (R4 estimate 0.359) |
| 11 | settle-algebra (R2) | -1.45 | RLE1/CRC algebra | low | break-even 0.1019 ns/B > 0.095 at every price row |
| 12 | identifier-core (R2) | -1.6 [-9.59, +6.42] | two-phase D2 | high: lambda in situ | reopens only at lambda >= 0.563 (optimistic) / 0.82 (measured) |
| 13 | cut-orbit-bands tower (R2) | -5 [-15, +4.74] | 38.59 at check prices | medium | 2.26x Open's compositions; needs an event <= 0.44x Open's step all-in; not admitted (P10.3); R5 STOP |
| 14 | sadic-grammar (R1) | <= -4.0 | Rauzy-Zorich SLPs | low | non-step work alone 94.6 > 90.61 |
| 15 | lex-phrase-starts (R2) | <= -5.7 | window acquisition >= 112.11 | low (scoped to RS + A-IND) | route I 63.40 > 57.67 pf at floors |
| 16 | cylinder-copies (R1) | -9.2 | 107.9 against replaced 98.66 | low | source discovery and registration |
| 17 | post-p8-residual scalar (P10 prb/prb3) (R3) | -9.4 to -17.3 | all-in 0.67-0.73 C0 | low (native, measured) | per-band control and serial step latency (P10.2, P10.4) |
| 18 | P8 scalar, incl. R3 V0/V1 (principal; R3) | -15 to -35 | 1.35-1.8x Open's replaced (native) | low | measured; dependent misses transfer to the i9 (R5 C3) |
| 19 | adaptive M1 (R3) | < -10 | P8 re-simulation | low | rides on P8's scalar realisation |
| 20 | compressed-permutation-ops (R1) | -17.65 [-45.87, -6.28] (best route G2, tour copies; the high end needs oracle tests) | co-travel bits + copies, 36.24 extra | low | IMPOSSIBILITY in scope: the cycle order is incompressible; copies' charges exceed the visits they remove |
| 21 | kempa-lz (R1) | -55.8 | 236.6 against 180.85 | low | narrow opening: L2-resident Psi^4 at <= 1.76 ns/step |
| - | not levers: visit-lower-bound, phrase-end-ranks, cut-orbit-copy-lengths, periodicity-cyclic, oracle-price-list (R1) | n/a | | | bounds, contract (Q1 mandatory, ~0.001 ms; Q2 <= 0.975) and allowance (133.7 ms / 8.83 ns per run; 72.0 ms for 10 GB/s) |

Sum check: even optimistically added, the best centrals in disjoint stages (rows 1, 2, 4 and 7, plus R5 qfree A2) give
about 15-21 ms, 1.9-2.6 bars, before interactions. Rows 1, 4 and 7 act on the same thin and literal population. That is
at least 48 ms short of 69.74.

## 3. Native lane

### 3.1 Judgement on the principal's P8 / FT lane
- **Justified:** P8 fsim, bal, pr/prb/prb2/prb3 (P9-P10.4).
  - They are exact (233/233 + CRC).
  - They reproduced the screen counts exactly.
  - They measured paired against C0, with decomposition ablations and an i9-like cachegrind run.
  - That evidence is what closes the scalar forward family: rows 17-19, closure 3.
  - It is complete; nothing more is owed to P8 itself.
- **Not justified as a lever:** R3 FT.
  - Its only positive margin is +0.45 ms stale (0.06 bar) at an event price that has never been built.
  - It fails the V6 budget by 2.95-4.06.
  - The projection puts it at about Open parity (section 1).
  - Its hole has no 10 GB/s cap. The count lever needed to escape per-event pricing is unavailable to it, because it
    performs 1.20x Open's events.
- **Lane slots for levers: none.** No R1-R3 candidate has a checked margin at the operative budget.

### 3.2 If FT is built anyway (decision-only, as a prb3 sibling reusing its piece and record builders), the harness must measure
1. **Exactness.**
   - `lane check CORPUS ftower` gives 233/233 equal to Open, with CRC.
   - Band lists equal those of `rounds/R3/checks/forward-band-sim/ftk.py` on at least 22 blocks, including the
     idx6-overflow blocks 159, 165, 239, 277, 278 and 376. The idx6 fallback must be implemented, not assumed.
   - The exhaustive small-case suite (>= 834K (L, p, LIMIT) cases) passes, including:
     - malformed L, which needs a visit-mark or cycle guard;
     - periodic blocks (R1 Q1 gcd contract);
     - the primary-row split;
     - u16 field limits.
   - The free self-check is removed, because it misfires.
2. **Counts, reproduced exactly:**

   | quantity | count |
   |---|---:|
   | events (3.372M if remainders are re-looked-up) | 3,204,281 |
   | roots | 544,612 |
   | splits | 283,246 |
   | pieces | 1,272,957 |
   | rigid tests | 579,899 |
   | bands (= Open's sealed bands) | 827,858 |

   23.1% of adjacent band pairs are out of seal order.
3. **Timing.**
   - Run `lane stage CORPUS R K ftower` paired and alternating with C0 in the same rounds.
   - Measure all-in B: pieces, rec/chain build, idx6, root list, rigid test, kernel, splits, chain copies, band
     records and tape, LONG, and the seal-order reorder (or the fused-wiring seek, for variant C).
   - Report ablations per part in the P10.2 style, ns per event, and mispredicts per band (callgrind branch-sim).
   - Run cachegrind with I1/D1 32 KiB and L2 256 KiB 4-way on 12 blocks, against Open's 65,603 L2 misses.
   - Compare K = 1 with K = 8 using stealing.
4. **Decision.**
   - All-in B > **0.447 C0** (0.814 x 0.549 C0; 0.457 at the stale ratio): STOP. This closes the band-for-band family
     at the bar: FT, word-dag FT, the tower, and the P8 and P10 SIMD forms all need an event at or below FT's.
   - B <= 0.40 C0: an i9 run (10T, pf) that measures A-ev directly, before any production work.

### 3.3 N1, the one decision run worth lane time (not a lever; it is preferred over FT)
- **What:** prb3 plus lockstep K-T lanes (gather-free SoA, K = 3-8) plus predicated per-band control (R2 RANKING-2 W3-4;
  R5 band-record-floor).
- **Same exactness and pairing as 3.2.** Report:
  - lane-step ns;
  - per-band control ns;
  - all-in B/C0.
- **What it decides, in one measurement:**
  - U1/U2 for P10-SIMD K-T, whose best corner (8.63) clears the bar;
  - P8-SIMD K-T and word-dag FT;
  - a lower bound for FT, since an FT event is a lane-step plus a split/leaf decision.
- **Kill line:** 0.447 C0, as for FT.
- **Prerequisites:** R5 band-record-floor's floor and the R5 i9-residency check. If either puts band control above
  ~11 ns realised-equivalent, skip N1 and record the family as closed at the bar.

## 4. Closed routes (decisive bound; scope)

1. **10 GB/s from Strips->Bands.** Replaced work is 47.84 (43.33 at V6), less than 69.74. This follows from the budget
   alone (rigorous). It covers FT, P8/P10 in every form, the tower, word-dag and arena variants.
2. **Construction count in model M** (R4 + check). Removable steps are <= 1.73-1.80M even with free junction tags:
   - 7.8-8.1 ms at V6 excl. put, which is <= 1.01 bar;
   - 9.2-9.6 at the floor.

   Constructions with 0.887-4.21x Open's events (FT 1.20x, tower 2.26x) cannot win on count; they can win only on
   per-event price.
3. **Scalar band-for-band forward constructors** (P8 fsim, P10 prb/prb2/prb3, R3 FT V0/V1). Measured at 1.22-1.80x
   Open's replaced share on the VM. The verdict transfers to the i9: L2 misses are 76,619 against 65,603, and the
   misses are dependent rather than streamed (R5 C3).

   **Scalar FT is projected at 0.78-1.15x** against the 0.814x kill line (this file), so it passes only in the corner
   where every fixed cost is already optimised.
4. **Gather-based SIMD forms** (P9.3 walk16, P10 gather): STOP on the i9 because of GDS (R5 C5).
5. **Removing the arena from Pass 1** is an exact null within the Q-based consumer scope (R3 + check). The Q-free
   consumers stop too (R5): ceilings 6.38 and 6.65 ms, below the bar.
6. **Local retained-set rules** (R3 adaptive). M2 saves 1.19-2.66 at cited prices. M1 is negative once P8 is realised.
   This is price-hinged: it reopens only if a link costs <= 6 ns with a fused width test.
7. **Tower (R2):** 2.26x Open's compositions, so it fails V6 and fails under the P9/P10 realisation. Not admitted
   (P10.3, R5).
8. **Links->Output and ThinQ+Bands->Output at 10 GB/s:** D1 13.85 + P6 15.25 = 29.10 > 28.92 (R2 RANKING-2).
   - **Fragile:** P6 charges all 11.47M identifier visits, but 19.7% of them (fresh 8) lie wholly inside LZ77 phrases
     of >= 64 B. That is about 3.0 ms, against a margin of 0.18.
   - The closure therefore also needs copying those visits to cost >= ~2.8 ms over the long phrases that contain them.
     R6 identifier-io-bound must charge or exclude them.
9. **Copy constructions:**
   - In Open's frame: 66.15 < 69.74.
   - Forced selects: 17.4 > 11.07 (R1 phrase-end-ranks), for full parses at the cap.
   - Lex-parse route I: 63.40 > 57.67 (R2, scoped to RS + A-IND).
   - Decoder-realisable copy-constructor classes at the 119.16 cap: R4 envelope, which its check narrows to
     conditional for some classes.
10. **R1 STOP / IMPOSSIBILITY results:**
    - kempa-lz: 236.6 > 180.85;
    - sadic-grammar: 94.6 > 90.61;
    - compressed-permutation-ops: best route -17.65 against the bar;
    - cylinder-copies: 107.9 > 98.66;
    - cut-orbit-copy-lengths;
    - periodicity Q2: <= 0.975;
    - C-thin: best i9 7.30 < 8.05 (R5);
    - V5-D: -0.08 (R5);
    - lazy claims, DRAM variant (R5).
11. **R2 results:**
    - settle-algebra: 0.1019 > 0.095 ns/B;
    - identifier-core: price-conditional;
    - streaming-induction: IMPOSSIBILITY for Open's own elimination order; fusion <= the arena pass, 8.88.
12. **R4 envelope, robust exclusions:**
    - F4 plain traversal, which would need <= 0.502 ns/step;
    - F3 induction-derived grammars;
    - F1 on direct;
    - per-run local-R tours;
    - stepping with bookkeeping;
    - bookkeeping-free S_A stepping.
13. **Composites of R1-R3 survivors:** they cannot reach 10 GB/s. The optimistic additive ceilings give 67.32 < 69.74
    (R2 rankings), and the R3 additions are alternatives within Strips->Bands, not additions.
14. **Doubling, cylinder-memo, interval-power and co-travel schemes over R- or q-ranks** pay >= 14.35M pieces per
    composed step (census-tour 2.3). Every visit-merging scheme in R-coordinates must therefore store (Lemma T) or
    leave R.

## 5. Untested premises (each flips at least one verdict above)

- **U1. FT's event price, all-in.** A-ev is 6.19 ns i9; V6 needs <= 5.02-5.30. Also FT's band control and tables, which
  the projection puts at 0.78-1.15x.
- **U2. K-T lockstep lane-step on the i9** (R4 S1-S5) and R5-A1..A3:
  - fused build/walk;
  - path-cache stores at 0.10-0.50 ns;
  - band control <= ~11-15 ns realised.

  These decide rows 2, 5 and R4-ref, and bound row 6.
- **U3. Shipped stage prices beyond elimination:** seal, arena, wiring, chase, spell, and Pass 1 (33.41 stale stage,
  21.86 bottom-up, 17.38 floor). Each near-bar sign depends on them; K2 is the only post-pin row.
- **U4. The gap-tag (junction) price and Open's junction-step count.** prices.md has no row. They decide whether the
  model-M lever is < 1 bar (d_2) or up to ~2.1 bars at V6 all-in (d_SS) (W4-1).
- **U5. Composition link <= 6 ns all-in** with a fused width test (adaptive M2 reopen).
- **U6. Offline fused arena node creation** at <= 5.3 cycles/strip (streaming-induction).
- **U7. Literal-visit lambda in situ** (identifier-core) and lazy-claim c_t <= 0.24 ns (L2-windowed).
- **U8. F2:** a copy-parse acquisition from runs at <= 5.62 ns/run; A-IND partial induction (R6). For a bar-level
  hybrid: discovery + resume + registration <= ~51 ns per >= 64 B phrase (W4-2).
- **U9. The stale 1.121 ns/visit spell m-share credit,** used by every visit-removal mechanism (rows 4, 7, 12).
- **U10. Additivity of the near-bar set:** the shared thin-run and literal population, and M2 changing P10's strips
  (W4-3).
- **U11. FT's delivery interface:** seal-order reorder (+1.66 ms) or fused wiring (variant C, 47.78 against 48.78).

## 6. Wave-4 seeds (changed premises; distinct from the R4-R7 slugs, R2 W3-1..W3-6 and BRIEF s4)

- **W4-1. Gap-tag price and a census of Open's junction steps (removes construction).**
  - *Changed premise:* the (I,S) and (S,R) junction bigrams, d_2 - d_SS ≈ 0.92M x1, are tagged by one sorted,
    branch-free merge of band endpoints against J/R-block boundaries, not formed by elimination steps. (R4 check:
    UNPRICED, not excluded.)
  - *Method:* replay WordIET.step with typed atoms on 8 fresh blocks. Count:
    - junction-forming steps and their put bytes;
    - redundant steps beyond d_2.

    Price the merge from the radix/merge rows.
  - *Decides model M as a whole:*
    - If tags cost a step, the d_2 bound leaves <= 0.84M removable steps, i.e. <= 7.8 ms at V6 all-in. Strips->Bands
      is then closed at the bar for every model-M constructor.
    - If merge-priced at <= ~1 ns, up to 1.73-1.80M steps (16.1-16.8 ms, 2.0-2.1 bars) are removable, jointly with R7
      pair-quotient-induction (the redundancy half).
  - *Kill:* junction-forming steps < 0.6M x1, or put-free junction steps (the junction half is then <= 4.1 ms).
- **W4-2. A bar-level copy hybrid restricted to phrases of >= 64 B (reduces paid row acquisitions).**
  - *Changed premise against R1 phrase-end-ranks, R4 F2 and R5 parse-vs-ranks:* the target is one bar, not 10 GB/s.
    Open's tour still serves every visit except those wholly inside a >= 64 B LZ77 phrase, so only about 0.55M x1
    phrase ends need ranks (0.0208 m on fresh 8), not z or m.
  - *Prize (fresh 8):*
    - 0.439 m of visits are removable, including 55.6% of the non-identifier literal visits;
    - gross about 39.4 ms at Open's marginal visit (3.38 ns), minus a 3.1 ms copy body (chunk32 0.017 ns/B on 86.3% of
      bytes), so about 36 ms;
    - hence discovery + resume + registration must cost <= **~51 ns per long phrase**;
    - for >= 256 B phrases: 0.0089 m ends and 0.299 m visits, so <= ~69 ns per phrase.
  - *Method:* on 8 fresh blocks, count within those phrases only:
    - Lemma-X forced selects;
    - Lemma-T registration stores;
    - nested-source depth (sources that are themselves copies);
    - the seam cost at both ends.
  - *Hand-off:* give R7 run-signature-sources the remaining discovery budget as its acceptance line, or prove a lower
    bound above 51 ns per phrase in a stated model. The latter closes R1 visit-lower-bound's open window for long
    phrases.
  - *Kill:* forced selects + stores inside >= 64 B phrases above ~21M x1 (28 ms at 1.33 ns).
- **W4-3. A composite ledger with interaction counts (decides whether any native composite matters).**
  - *Changed premise:* score composites across disjoint stages, not single mechanisms.
  - *The near-bar set:*
    - C-thin forest DP 5.73;
    - P10-SIMD K-T 5.58;
    - adaptive M2 1.2-2.7;
    - R5 qfree A2 0.3-2.6;
    - literal-streaks <= 4.9.

    Taken as additive, that is 15-21 ms. But C-thin, M2 and literal-streaks claim the same thin and literal rows,
    and M2 changes P10's strips.
  - *Method:* count overlapping claims on 8 fresh blocks, recompute each saving conditional on the others, and price
    at V6.
  - *Decides:*
    - >= 2 bars after interactions justifies one native composite run;
    - < 1.5 bars closes the R1-R5 constant-factor portfolio for the destination (it is >= 48 ms short of 69.74 in
      any case).
- **N1.** The native decision run of section 3.3. It is for the principal, not for an inventor.

## 7. Census: where Open's visits sit (`visit_pop.out`; fresh 8; pooled m = 889,585)

| class (identifier = literal visit in a tour-order literal streak >= 32; census-tour 2.2) | share of m | wholly inside >= 64 B phrases | inside >= 256 B |
|---|---:|---:|---:|
| identifier literal | 0.395 | 0.078 (19.7% of the class) | 0.060 |
| non-identifier literal | 0.406 | 0.226 (**55.6%**) | 0.153 (37.6%) |
| inline (2-16 B) | 0.137 | 0.090 | 0.057 |
| long (> 16 B) | 0.062 | 0.045 | 0.029 |
| all | 1.000 | **0.439** | 0.299 |

- **Phrases.** Phrases of >= 64 B number 18,526 (0.0208 m, matching census-tour's 0.0209 m) and cover 86.3% of bytes.
  Phrases of >= 256 B number 7,874 (0.0089 m) and cover 69.1%.
- **Non-identifier literal visits, by thin-run width:**

  | width | share |
  |---|---:|
  | 1 | 16.8% |
  | 2-7 | 40.0% |
  | 8-16 | 43.2% |

  The 8-16 class is the population adaptive M2 targets.
- **Non-identifier literal visits, by byte:**

  | byte | share |
  |---|---:|
  | digit | 51.7% |
  | hex letter | 20.1% |
  | other letter | 19.6% |
  | JSON structural | 2.3% |
  | other | 6.2% |

- **Non-identifier literal visits, by streak length:**

  | streak length | share |
  |---|---:|
  | 1 | 6.9% |
  | 2-7 | 40.0% |
  | 8-31 | 53.0% |

- **Reading.** The literal visits outside identifiers are mostly numeric tokens that repeat 2-16 times. Open's LIMIT
  16 retains their rows, so each byte of each occurrence costs a visit, even though more than half of them lie inside
  long LZ77 copies. That is the population for W4-2, R4 offset-rule-visits (RIF) and R7 run-signature-sources.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery
python3 rounds/R3/ranking-2/arith.py > rounds/R3/ranking-2/arith.out
python3 rounds/R3/ranking-2/visit_pop.py 5 43 71 93 257 285 315 327 > rounds/R3/ranking-2/visit_pop.out   # ~1 min
```

Inputs:
- prices: map/prices.md (s2, s3, row 106) and holes-output.txt:196;
- principal notes P9-P10.4;
- R3 candidates and checks;
- R2 RANKING-2 (K2, closures, W3);
- R4 construction-lower-bound + check, simd-realisation + check, word-dag check, feasibility-envelope + check;
- R5 i9-residency-repricing and qfree-consumer (FINAL);
- census-tour 2.2-2.4.
