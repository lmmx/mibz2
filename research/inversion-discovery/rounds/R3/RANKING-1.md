# R3 RANKING-1: independent ranker (optimistic-rigorous) across R1, R2, R3

Status: **FINAL (2026-12-24).** Build-free. Scripts and raw outputs are in `rounds/R3/ranking-1/`:
`wide_mass.py` -> `wide_mass.jsonl`, `limit_sweep.py` -> `limit_sweep.jsonl`, and `arith.py` -> `arith.out`.

## Question

The task has five parts:
- Rank every R1-R3 mechanism by plausible whole-call saving net of paid construction, together with its paid
  construction and its uncertainty.
- Choose at most 2 mechanisms for the native lane. Judge whether the principal's P8/FT lane is justified, and say
  what its harness must measure.
- State which routes the evidence closes, each with its decisive bound.
- List the untested premises.
- Give wave-4 seeds whose changed premises reduce paid row acquisitions or remove construction.

R4 results that decide R1-R3 items are used as evidence: RIF, the C-thin forest DP, word-dag FT,
simd-realisation and construction-lower-bound. So are R5 qfree-consumer and principal P9-P10.4.

## Conventions

- **Units.** x1 ms with pf/10T prices. Saving = the replaced stages minus the body. The bar is 8.05 ms, and
  10 GB/s needs a 69.74 ms net saving on Runs->Output (map/prices.md s2).
- **Budgets.**
  - Strips->Bands: 47.84 replaced, 39.79 budget, no 10 GB/s cap.
  - The V6 repricing (R2 RANKING-2 K2) gives 43.33 replaced and a 35.28 budget.
  - Links->Output: 98.66 replaced, 90.61 budget.
  - ThinQ+Bands->Output: 107.65 replaced, 99.60 budget.
- **"Plausible".** The independent check's central figure at checked prices. Labelled allowances appear only in
  the range.
- **Optimistic-rigorous.** Proved exactness and measured counts are credited even when the margin is thin. A
  mechanism that needs a free oracle gets 0.
- **Prices.** Cited by row: i9p lines from map/prices.md s4, or the rows that the R3 FT check's Tier B cites.
- **Sample.** New counts use 8 fresh blocks: fit 11, 38, 97, 166 and held-out 225, 274, 342, 409. Their m, strips
  and long_spells equal block-costs.tsv on all 8.

## New evidence from this ranking

### N1. FT composed with Pass-1 F-piece emission

Neither the FT check nor the pass1 check applied this composition.

- FT's Tier B pays two items that R3 pass1-without-arena M3 (one-sweep F-piece emission, CONDITIONAL) produces
  for 0.73 ms:
  - the strip bucket pass, 755,021 x radix_pass_8b 4.1 = 3.10 ms;
  - the F-piece records, 1,272,957 x 0.52 = 0.66 ms.

  The credit is **3.03 ms**. The R2 streaming-induction "arrival law" spin-off is the same emission.
- The check's own sequential rigid-test variant (B-seq, -1.12 ms) stacks with it.
- Results at A-ev 6.19 ns (`arith.out` s1):

  | variant | body ms | saving | margin vs 39.79 | break-even event | break-even at V6 |
  |---|---:|---:|---:|---:|---:|
  | B | 39.34 | 8.50 (1.06 bars) | | 6.33 ns | |
  | B-seq | 38.22 | 9.62 (1.20 bars) | | 6.66 ns | |
  | B + M3 | 36.31 | 11.53 (1.43 bars) | | 7.24 ns | |
  | B-seq + M3 | **35.19** | **12.65 (1.57 bars)** | +4.60 | 7.57 ns | 6.22 ns |

### N2. FT against V6 and against Open's floors

- **At the V6 budget (35.28):**
  - B-seq + M3 at its own A-ev is break-even (+0.09 ms; saving 8.14 against 43.33).
  - Plain B fails by 4.06 ms.
  - Only if FT's event gains as much as V6 did (4.5 ns) does B-seq + M3 reach 29.57 (+5.71).
- **Against Open's floors (25.01):**
  - FT matches them only at a SIMD event price of 2.85 ns combined with scalar Tier B fixed costs (24.08). That
    combination is not realisable: R4 word-dag's check prices the SIMD shape at a 38.76 central, with per-band
    control as the largest correction.
  - So FT's value is relative to Open's present elimination price. It vanishes if Open's stages reach their floors.

### N3. The LIMIT knee does not move under FT: closed, measured

FT and the Open replay ran at LIMIT 4, 8, 12 and 16 (checker's `ftk.py`, imported read-only).
- **Exactness.** 32 of 32 (block, LIMIT) cases are exact: FT bands equal Open's, the spelled text equals T, and the
  CRC matches.
- **Sample check.** The sample reproduces P4's shipped LIMIT-4 deltas:

  | delta, LIMIT 4 vs 16 | this sample | P4 |
  |---|---:|---:|
  | visits | -9.32M | -9.51M |
  | Open steps | +3.35M | +3.54M |
  | strips | +1.01M | +1.06M |
  | bands | +0.80M | +0.82M |
  | long visits | -0.37M | -0.40M |

- **FT's events grow faster than Open's steps as LIMIT falls.** The FT/Open event ratio rises 1.18 -> 1.27 ->
  1.43 -> 1.65 from LIMIT 16 down to 4. That is 0.41 / 0.48 / 0.71 FT events per removed visit.
- **Priced net vs LIMIT 16** (FT Tier B rows, Pass 1 pass1_thick_strip 12.1 / pass1_thin_run 0.86 at
  i9p:5167-5174, wiring 0.2212 per row and 3.76 per band, chase 1.433, spell weights; `arith.out` s2):
  - with **free** kernel events the best case is +0.98 ms (LIMIT 12, stale λ);
  - at 2.85 ns per event every arm loses 1.6-33 ms;
  - at 6.19 ns per event every arm loses 4.7-56 ms.
- LIMIT 8 would clear the bar only if a narrow strip cost less than a thin run in Pass 1.
- So no cheaper band-for-band constructor moves the knee. Pass 1's strip price, the per-band costs and the rising
  event count decide it.

### N4. The visit-contraction members act on the same rows

Counted from runs alone (`wide_mass.py`).
- **Rows in thin runs, by run width:**

  | width | 1 | 2-5 | 6-7 | 8-16 |
  |---|---:|---:|---:|---:|
  | share of m | 0.412 | 0.260 | 0.045 | 0.283 |

- **Analysis oracle:** twins are 0.452 m and literal visits are 0.823 m.
- **RIF's removed set lies in the wide runs.** RIF's removed set Y = succ(F) consists of k >= 6 D-consecutive rows
  reached by parallel paths. Such rows are row-adjacent, so they lie in one thin L-run of width >= 6. Rare
  coincidences of the realisable code test are the only exception.
- **RIF and M2 are one lever.** Rows in runs of width >= 6 are 0.328 m. RIF static6 removes 0.301 m; M2 removes
  0.283 m (all rows in runs of width 8-16). So |RIF ∩ M2| >= 0.256 m, and composing them adds at most 0.027 m.
- **C-thin and lazy claims act on the same rows.** C-thin gates on the same runs (w >= 6). Lazy claims act on
  twins, which contain most of these rows.
- **The lever's ceiling, even with free construction:**

  | rows removed | at 2.80 ns (RIF's reuse-adjusted, stale) | at floor 1.763 ns |
  |---|---:|---:|
  | all rows in runs w >= 6 | 24.4 ms | 15.4 ms |
  | all twins | 33.6 ms | 21.2 ms |

- **RIF is the efficient representation.** It needs 0.154 walk events per removed row. Any LIMIT/M2-style
  strip-ification needs 0.41-0.71 events per removed visit (N3), plus new strips and bands.

### N5. Composition of compatible survivors

**literal-streaks is not additive.** It removes literal rows of thin runs with w >= 2 (R1: 12.1M candidates).
Literal visits inside runs of width >= 6 are 0.243 m, and that row set is shared with the V-wide members. So
literal-streaks cannot be added to RIF.

**Compatible composition:** FT B-seq + M3 (construction), plus the V-wide maximum (RIF or C-thin, 6.5).

| price basis | FT | V-wide | total | bars | share of 69.74 | gap to 10 GB/s |
|---|---:|---:|---:|---:|---:|---:|
| 0.5.35 table | 12.65 | 6.5 | **19.15 ms** | 2.38 | 27% | 50.6 ms |
| V6 | 8.14 | 6.5 | **14.64 ms** | 1.82 | 21% | 55.1 ms |

identifier-core (rows in width-1 runs, mostly disjoint) would add at most about 1 ms.

## Ranking (plausible whole-call saving net of paid construction; x1 ms pf)

Group: C = construction (Strips->Bands); V-wide = visit contraction on wide thin runs (members not additive); V-thin =
literal rows of thin runs with w >= 2 (overlaps V-wide); V-lit = identifier visits in width-1 runs; S = settle; - = no
lever.

| # | mechanism (round) | checked verdict | plausible [range] | paid construction | group | hinge / uncertainty |
|---|---|---|---:|---:|---|---|
| 1 | forward-band-sim FT (R3) + M3 | CONDITIONAL, thin; exact (233/233 + CRC; 838,662 + 834,133 exhaustive; 3 recounts; +32 LIMIT cases here) | **9.6** [~0 .. 12.65] | 35.2-39.3 | C | Unbuilt event at <= 6.66 ns (7.57 with M3). Break-even at V6 unless the event gains. P10.4 projects about 0.8x Open replaced (kill line 0.832x). |
| 2 | RIF static6 (R4 offset-rule-visits, R1 lineage) | CONDITIONAL about 1 bar; check running | **6.5** [0 .. 9.0] | 14.5-16.5 (A1) | V-wide | Removes 30.1% of visits (8.0M). Check: C1 price unit -3.29 (METHOD), 96 anchors +13..41% events, acceptance needs walked == abs(Y) + Q1. Event <= 4.5 ns on links-sized tables. A1 fused scan. |
| 3 | lyndon C-thin forest DP (R1 -> R4 check) | about 1-bar CONDITIONAL; predictors STOP | **6.5** [3.7 .. 8.3] | about 6 (selection + about 1 ms table) | V-wide | Needs s ~ 0, a u16 D->run table in i9 L2, and free union bookkeeping. 6.2-7.4 at s >= 5.5. Same rows as #2. |
| 4 | orbit-ruling-sets lazy claims (R1) | CONDITIONAL sub-variant | **5.0** [3.55 .. 13.46] | claims + 7.04 (c_t) | V-wide | Exposed c_t 0.359 against break-even 0.276; hot scratch is an allowance; orphan rate uncounted. |
| 5 | cut-orbit-bands tower (R2) | CONDITIONAL thin; not admitted (P10.3) | **5.0** [1.6 .. 9.3] | 33.9-46.3 | C | 2.26x Open compositions; AVX2 STOP 48.45; fails at V6. Dominated by FT at realised event prices. |
| 6 | streaming-induction, offline fused arena (R2) | online IMPOSSIBILITY; offline ceiling 8.6 | **3.8** [0 .. 8.6] | node creation | C (Open-internal) | Needs <= 5.3 cyc/strip (plausible 33 cyc). An alternative to FT, not additive. Its arrival law is credited in N1. |
| 7 | literal-streaks (R1) | STOP, parked by price | **2.5** [1.2 .. 4.9] | 10.36 | V-thin (w >= 2; overlaps V-wide) | λ in situ: needs >= 1.646 to clear. Its literal rows in runs of width >= 6 (0.243 m) are shared with #2-#4. |
| 8 | adaptive-retained-set M2 (R3) | STOP at cited prices (price-hinged) | **1.2** [1.2 .. 10.4] | about 18 | V-wide | Composition link <= 6 ns plus a fused width test. Inside RIF's rows (N4). |
| 9 | identifier-core D2/D0 (R2) | price-conditional STOP | **1.0** [-9.6 .. 6.4] | body 92.2-108.3 vs 98.66 | V-lit | The positive term is a model-only LRU credit; hardware relatives lost. |
| 10 | post-p8-residual / P10 prefix reuse (R3) | STOP scalar (native-measured 1.32-1.40x); SIMD about break-even | 0 (absorbed in #1) | - | C | Lever (a) of P10.4 is FT's precomposed chains. |
| 11 | settle-algebra (R2) | STOP <= 7.44 | 0 [ceiling 7.44] | - | S | Fused settle >= 0.102 ns/B, or markers <= 1.0 ns per kept visit. |
| 12 | pass1-without-arena (R3) | STOP, exact null | 0 (M3 credited in #1) | 0 | - | Pass 1 does no arena work. Its M3 emission at 0.73 is CONDITIONAL. |
| 13 | cylinder-copies (R1) | STOP <= 6.79 | 0 | - | - | Source discovery and registration. |
| 14 | cut-orbit-copy-lengths (R1) | STOP <= 6.12 | 0 | - | - | |
| 15 | group-motion-lcp V5-D (R1) | STOP pf (-1.22); direct +0.63 nominal | 0 | parse allowance | - | Needs a free parse. |
| 16 | periodicity-cyclic (R1) | Q1 contract mandatory; Q2 STOP <= 0.975 | 0 | - | - | A correctness contract, not a lever. |
| 17 | lex-phrase-starts (R2) | IMPOSSIBILITY scoped (RS, A-IND) | 0 | - | copy route | Route I 63.40 > 57.67; window >= 112.1 > 82.87; A-IND tested in R6. |
| 18 | visit-lower-bound (R1) | IMPOSSIBILITY scoped (D1, A1, local tours 139.5) | 0 (bound) | - | - | |
| 19 | oracle-price-list (R1) | allowance | 0 (frontier spec) | F2 <= 85.07 (5.62 ns/run) | copy route | Defines the copy-route constructor budget. |
| 20 | sadic-grammar (R1) | STOP 94.6 > 90.61 | 0 | - | - | |
| 21 | kempa-lz (R1) | STOP 236.6 | 0 | - | - | |
| 22 | compressed-permutation-ops (R1) | IMPOSSIBILITY (P_1 = 0.540 m) | 0 | - | - | The single-coordinate piece wall. |
| 23 | phrase-end-ranks (R1) | IMPOSSIBILITY (17.4 > 11.07) | 0 | - | - | |

Notes on the ranking:
- **R4 forward-family results are inside #1.**
  - word-dag FT, SIMD shape: central 38.76 (34.0-43.9), saving 9.08.
  - simd-realisation P8-SIMD: tier M 40.15, saving 7.69, failing at V6.
  - They are FT's alternative realisations, not separate levers.
- **V-wide entries #2, #3, #4 and #8, and V-thin #7, are not additive.** Take the maximum, about 6.5.

## Native lane (at most 2)

### Slot 1: FT, as one bounded decisive A/B on the principal's prb3 harness

**Is the principal's P8/FT lane justified?**

- **As built: yes.** P9-P10.4 turned the FT/P8 family's unbuilt event price into measured VM decompositions:
  - scalar P8 and P10 are STOP;
  - per-band control is 15-20 ns per band start on the VM;
  - 6 ns per serial own lookup;
  - the family is capped at about 1 bar.

  No build-free round could have settled that.
- **To continue: yes, for exactly one more build.** That build combines FT's two remaining levers:
  - precomposed forward chains;
  - Pass-1 F-piece emission (M3), plus the monotone rigid test and branch-free band records.

  The case for it:
  - It is the only construction-side form with a projected margin of at least 0.4 bar beyond the first at A-ev:
    35.19 against 39.79, 1.57 bars in total.
  - One run decides the whole band-for-band family: FT, the tower, P8-SIMD and P10-SIMD.
  - This ranker wants that bar, because it is two thirds of the best compatible composition (N5).
- **As a 10 GB/s route: no.** Strips->Bands has no cap, FT does not beat Open's floors (N2), and at V6 it is
  break-even unless its event gains.

**What its harness must measure:**

- **(a) All-in body per block,** in interleaved rounds with Open C0 in the same process. It must include:
  - the Pass-1 F-piece emission increment (or the bucket pass);
  - the F-piece table and directory, with the idx6 overflow fallback;
  - the sequential rigid test;
  - chain precomposition with a visited-mark guard;
  - the roots, kernel events, split pushes, band records and inline16;
  - LONG: hash, probe, dedup and their mispredicts;
  - the seal-order interface, or the fused-wiring seek.

  It is compared with Open's replaced share: arena + elimination + seal.
- **Decision rule:**
  - kill above 0.832x, about 0.457 C0;
  - promote at or below 0.74x (about 0.40 C0), which is B-seq + M3 at A-ev;
  - park in between, at about 1 bar.
- **(b) Counters:**
  - ns per kernel event;
  - per-band control ns, and mispredicts per band against 1.34 = (827,858 + 283,246) / 827,858;
  - the fixed part, against <= 14.6 ms x1-equivalent.

  Event counts must reproduce exactly:
  - 3,204,281 total: roots 544,612, rrem 108,050, bcont 2,376,423, brem 175,196;
  - 283,246 pushes;
  - 1,272,957 pieces;
  - 579,899 rigid pieces.
- **(c) i9 transfer.** Cachegrind with LL = 256 KiB (the P10 addendum method). FT's tables are 159-262 KiB per
  block, and block 377 exceeds 256 KiB. L2 misses must be at or below those of Open's replaced stages.
- **(d) Exactness:**
  - `lane check` 233/233 + CRC;
  - band lists equal to `ftk.py` and to Open's sealed bands;
  - malformed inputs: L = a^17 b, and the 262,515 fn-chain-cycle cases;
  - the idx6 window overflows;
  - alternative primaries inside thick runs;
  - periodic blocks under the R1 contract: reduce by g, then W^inf cut at n.

### Slot 2: RIF static6 with A1, the visit-side lever that reduces paid row acquisitions

**Condition.** Slot 2 applies only if the R4 offset-rule-visits check upholds CONDITIONAL.

**Why RIF:**
- It is the only measured mechanism that removes paid visits (8.0M x1, 30.1% of m) without time stores, with a
  dictionary that fits in L2.
- It is the efficient member of the V-wide lever (N4).
- It survives the floors regime: A2 floor-consistent +8.3 before the anchor correction.
- It composes with FT, because it runs after wiring on the same bands.

**Gates, in order:**
- **Gate 1: micro-kernel.** Measure RIF's interval-walk event on real links tables (L3-resident, 4 B x m >= 340 KiB
  per block), interleaved with Open.
  - At <= 4.5 ns all-in, continue.
  - Above 6 ns, kill. That also kills M2's link reopen (6 ns) and prices C-thin's lookups.
- **Gate 2: full build.**
  - The twin scan is fused into Open's per-band wiring loop (A1, <= 0.05 ns/row).
  - C2 selection bitmaps, the breadth-first interval walk, and composite codes.
  - Anchors are chosen among kept rows.
  - Acceptance is taken == m - abs(Y), plus walked == abs(Y), plus Q1 gcd reduction. This must reject the check's
    counterexamples u^6 and L_A ++ stretch6(L_B).
- **What to measure.** Net against Open's wiring + chase + spell/settle in interleaved rounds. It must be at least
  8.05 ms x1-equivalent, and it must include the effect of the 3.2x dictionary on spelling (DE:104 law 4) and the
  near-reuse loss.

**Fallback.** If RIF's check fails, use C-thin forest DP's native selection pass instead: a links read, a u16
D->run gather and a DP read per gated thin run. It acts on the same rows.

## Closed routes (decisive bound, scope)

1. **10 GB/s from Strips->Bands, by any constructor.**
   - The replaced 47.84 is below 69.74.
   - The construction-lower-bound check (corrected) puts the count lever at floors at 9.2-9.6 ms, and Open sits at
     about 2.9x d_SS.
2. **The band-for-band family as a decisive lever.**
   - Scalar P8 and P10 are VM-measured at 1.32-1.8x Open's replaced stages.
   - P10.4 caps the forward family at about 1 bar (0.44 C0 against 0.549).
   - The tower needs 2.26x Open's compositions; its AVX2 form is 48.45 ms.
   - A content DAG is worth at most 4.5 ms even free.
   - FT does not beat Open's floors (25.01).
3. **Moving the LIMIT knee with any band-for-band constructor (new, N3).**
   - Net vs LIMIT 16 is at most +0.98 ms even with free kernel events; it is negative at 2.85 or 6.19 ns.
   - FT events grow 0.41-0.71 per removed visit.
   - Scope: LIMIT 4-16; the cited Pass 1, wiring and FT rows; 8 fresh blocks.
4. **Additive visit contraction (new, N4).**
   - M2, RIF, C-thin and lazy claims remove the same rows of thin runs with w >= 6: 0.328 m, overlap >= 0.256 m.
   - The family ceiling is 24.4 ms (w >= 6) or 33.6 ms (all twins) at stale prices, and 15.4 or 21.2 ms at
     floors, with free construction. That is below 69.74.
   - M1's local selection is STOP; M2 at cited prices is +1.2-2.7.
5. **Pass 1 arena removal (0 ms, exact null).** The Q-free consumers also close (R5): ceilings 6.38 and 6.65, at
   the P_1 rigidity wall of 0.54 m pieces.
6. **Construction-only 10 GB/s.** The post-P8 ledger is 166.8-168.0 against the 119.16 cap.
7. **R1 and R2 closures**, as their checks scoped them:
   - sadic: 94.6 > 90.61;
   - kempa: 236.6;
   - compressed-permutation-ops: P_1 = 0.540 m;
   - phrase-end-ranks: 17.4 > 11.07;
   - per-run local tours: 139.5 > 82.87;
   - S_B with bookkeeping; a0/a1 and bookkeeping-free S_B (R4); chase-time skip rules (Lemma L2);
   - streaming online; lex-phrase-starts in RS: 63.40 > 57.67, window >= 112.1;
   - settle <= 7.44; cylinder <= 6.79; cut-orbit-copy-lengths <= 6.12; periodicity Q2 <= 0.975;
   - group-motion pf; C-thin run-only predictors (precision <= 4.9%).
8. **Composition.**
   - The best compatible plausible sum is 14.6-19.2 ms (1.8-2.4 bars): FT + the V-wide maximum.
   - literal-streaks overlaps V-wide and is not added.
   - The free-ceiling sum crosses 69.74 only with three limits at once:
     - construction at the d_SS floor with free gap tags (15.6 ms);
     - all 0.452 m twin visits removed for free;
     - settle at its ceiling.

     No mechanism approaches any of these.
   - 10 GB/s therefore needs one of two things:
     - Open at its stage floors (K1: 104.35 <= 119.16, outside this campaign);
     - phrase-level copy acquisition below the P_1 wall (F2 <= 5.62 ns per run; the R6 and R7 copy lines).

## Untested premises (each with the number that decides it)

1. **FT's kernel event, all-in on the i9 at 10T:**
   - scalar shape: <= 6.33 / 6.66 / 7.24 / 7.57 ns (B / B-seq / B + M3 / B-seq + M3);
   - SIMD shape: <= 3.21 ns including drain (R4 word-dag check).
2. **M3's one-sweep emission at 0.73 ms.** Its uop price is DERIVED (0.039 ns/uop), and the per-byte segments have
   slack. FT's lookup must work across segment gaps.
3. **Whether FT's event shares a V6-like gain** (6.19 -> 4.5). Without that gain, B-seq + M3 is break-even at V6.
4. **Per-band control at <= about 5 ns on the i9**, against 15-20 ns per band start on the VM (P10.2), with
   branch-free band records (R5 band-record-floor).
5. **RIF:**
   - an event at <= 4.5 ns on L3-sized links tables;
   - the A1 fused scan at 0.05 ns/row;
   - no spelling slowdown from the 3.2x dictionary;
   - anchors among kept rows;
   - the stale chase price inside the 2.80 ns reuse-adjusted saving.
6. **M2:** a composition link at <= 6 ns. **C-thin:** an L2-resident u16 table, a build <= 0.5 ms, s ~ 0. **Lazy
   claims:** c_t <= 0.276.
7. **The in-situ spell m-share λ** (stale 1.121 against le16 0.52). It decides:
   - literal-streaks (>= 1.646);
   - identifier-core (0.563 / 0.82);
   - every V-wide saving per visit.
8. **The stale versus bottom-up Pass 1 gap** (33.41 against 21.86): 11.5 ms unattributed.
9. **A-IND (R6)** and the copy-parse constructor at <= 5.62 ns per run (F2).
10. **Gap tagging below a step price.** This is the construction-lower-bound check's open lever, about 9.4 ms at
    floors.
11. **The fused-arena node creation at <= 5.3 cycles per strip** (streaming-induction).
12. **i9 L2 residency of FT's tables** (159-262 KiB per block).

## Wave-4 seeds (changed premise; reduce paid row acquisitions or remove construction)

These avoid the slugs of R5, R6 and R7.

### W4-1 contraction-frontier

- **Changed premise:** price the visit-contraction lever once, not rule by rule. N4 shows that M2, RIF, C-thin and
  lazy claims act on the same 0.33 m of rows.
- **Method:** for each representation, count on the same 8 blocks:
  - removed visits;
  - construction events;
  - dictionary bytes;
  - chase-time checks.

  The representations: strip-ify/LIMIT, link-compose (M2), image-fuse (RIF static/adapt), claim (lazy) and DP-select
  (C-thin). Then price the frontier at i9 residency on the event ladder 2.85 / 3.77 / 4.45 / 7.9 ns.
- **Decision:**
  - Close the family if no point nets >= 8.05 ms, which requires construction <= 1.8 ns per removed visit at
    >= 0.29 m removed (stale), or <= 0.75 ns at floor savings.
  - Otherwise the best point is the only visit-side native candidate.

### W4-2 group-first-copies (dictionary-free RIF)

**Changed premise.** Drop RIF's composite codes (+82 KiB per block) and its construction-time interval walk. Keep
its cheap twin and group detection (C1 fused, C2). Each head's code carries a group id.

**At chase time:**
- The first head of a group to be visited walks its chain normally.
- At the first kept row it publishes (output offset, exit row).
- Later heads copy the published bytes from the output and jump to exit + (j - first).
- Lane races are benign: a duplicate walk is always correct.

**Why this is not a repeat of earlier stops:**
- **Not Lemma L2:** one lookup skips a whole chain (5.2 rows), not one visit.
- **Not lazy claims:** there is one check per head (0.058 m), not per walked step (0.74 m), and no scratch arena or
  offset pass.
- **Not S_B:** there is one publish per group (0.012 m), not a time store per visit.

**Estimate** from RIF's static6 counts x1 (1.54M heads, 0.316M groups, 8.0M removed):
- It removes the removed rows of non-first heads, 6.36M visits. At 2.80 ns that is 17.8 ms.
- Construction (A1) costs 4.6 ms.
- Chase-time work costs 4.6-9.0 ms:
  - a group-record load in an L1/L2-resident table (21.7 KB per block);
  - first-versus-later mispredicts;
  - long copies;
  - publishes.
- Net: **+4.2..+8.6 ms** at stale savings. That is comparable to RIF, with no dictionary growth and no event-price
  hinge.

**Decision.** Count the first heads, cross-lane races and group sizes under Open's 4-lane / 16-anchor schedule.
Promote it over RIF if its net is at least RIF A1's, or if RIF's dictionary fails the in-situ spelling test.

### W4-3 bigram-assembly constructor (d_SS-first)

- **Changed premise:** no induction at all. Create each strip-strip bigram once (d_SS, about 0.91M x1) by a merge of
  F-ordered strip images (from M3) against strips. Tag I-gaps and R-blocks with vectorised sorted-merge compares,
  not compositions. Then assemble the band words from the bigram DAG with prefix and suffix sharing in both
  directions.

  FT shares forward only (1.2x Open's steps); the tower shares backward only (2.26x). R7 pair-quotient-induction
  attacks the same floor through an induction quotient. This seed removes induction instead.
- **Decision:** count (with oracles, for counting only) the minimal interval-narrowing events needed to assemble
  Open's sealed bands from the bigram DAG on 8 blocks.
  - At <= 1.3 d_SS plus a linear merge at <= 0.3 ns per element, it beats Open's floors by about 1 bar and survives
    the floors regime, which FT does not.
  - At >= 2.5 d_SS, close it.

### W4-4 residual-acquisition census

- **Changed premise:** the visits that the best contraction leaves (0.62-0.70 m: non-twin literal rows in runs of
  width 1-5, and the like) are what block 10 GB/s in every single-coordinate representation.
- **Method:** measure the copy-phrase coverage of exactly those residual visits, using oracle sa/lcp for counting.
  The quantity is the fraction of their bytes inside copies of length >= 16 whose source is already emitted in
  the same lane.
- **Decision:** whether a contraction + copy hybrid can bring paid acquisitions below 0.40 m. If coverage is under
  20%, close the hybrid and leave 10 GB/s to Open's floors and the F2 line. If it is at least 40%, specify the
  source discovery for those copies only. This is narrower than R6 hybrid-regions and R7 run-signature-sources.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/ranking-1
python3 -B wide_mass.py 11 38 97 166 225 274 342 409 > wide_mass.jsonl     # < 1 s; runs only + psi oracle for twins
python3 -B limit_sweep.py 11 38 97 166 225 274 342 409 > limit_sweep.jsonl # ~6 s; imports R3 check ftk.py read-only
python3 arith.py > arith.out                                                # FT tiers, V6, LIMIT pricing, union, composition (< 1 s)
```
