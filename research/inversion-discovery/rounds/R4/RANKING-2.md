# R4 RANKING-2 (independent skeptical ranker across R1-R4)

Status: FINAL (2026-12-24). Build-free. Read: BRIEF, MANIFEST, principal P1-P11, map/prices.md, holes-output.txt,
the six R4 candidates and six R4 checks, the R3 candidates and checks, R1/R2 RANKING-2, R2 RANKING-1, R3 RANKING-1
(after my own derivations, to answer its lane picks). R4 RANKING-1 was not read. Scripts and raw outputs are in
`rounds/R4/RANKING-2/` (Replay at the end). Units: ms x1 CPU, par_fused (pf), unless noted.

## Verdict

- **Native lane: EMPTY.** No R1-R4 mechanism clears its bar at checked realistic prices. Strips->Bands members are
  judged against the V6 budget 35.28 (replaced 43.33). The visit-removal family is judged at realistic event prices
  over the whole lambda interval that the i9 counters allow. Composed changes are judged against the composition
  haircut bar 9.63 (labelled conditional).
- **10 GB/s is out of reach for R1-R4, alone or composed.** The skeptical compatible composition is 11.9-17.5 ms
  (10.0-14.6 ms after the composition haircut). That is 17-25% of the need: 69.74 ms gross, which already
  includes the haircut (58.29 net).
- **New evidence on lambda, the per-visit spelling price.** The existing i9 stage counters (pr 3718) put lambda at
  0.90 ns 10T. The range is 0.74-1.19, with a hard floor of 0.62. That moves the central off the 0.48-0.52
  catalogue copy row that R2 RANKING-2 K3/K4 used as its skeptical value. Even so, it reverses no STOP: every
  visit-removal member stays under 8.05 for every lambda <= 1.12 unless an unconfirmed allowance is granted. The
  allowances in question are:
  - RIF's A1 fused scan;
  - identifier-core's opt ESTIMATEs or its A1 LRU credit;
  - hot scratch with c_t ~ 0 for lazy claims;
  - an L1/L2 event price on L3-resident links.

  With allowances, members clear 8.05 as follows:
  - RIF (A1 + moved anchors at the L1/L2 price) and lazy claims (hot scratch, c_t 0) from lambda ~0.9;
  - identifier-core with A1 LRU from ~0.6.

  Only allowance rows clear 9.63.
- **New closures, each with its scope stated below:**
  - bookkeeping-free S_B stepping at the 10 GB/s cap;
  - offline arena-into-Pass-1 fusion under the haircut;
  - C-thin forest DP at every lambda;
  - orbit lazy claims at the counter lambda;
  - adaptive-retained-set M2;
  - the forward family at V6. FT needs <= 1.63 ns per event including drain; P9.3 measured 2.82-2.88 for the simpler
    P8 step.
- **Corrections to R3 RANKING-1's lane picks:**
  - Slot 1, FT: at V6 its kill line is 0.814x Open's replaced share, about 0.447 C0, not 0.832x / 0.457 C0. The
    word-dag check's VM-shaped central, 0.48 C0, is on the kill side.
  - Slot 2, RIF: Gate 1 ("<= 4.5 ns, continue") is too loose. RIF + A1 never clears 8.05 at 4.45 ns for any lambda
    <= 1.12. With anchors moved it needs <= 3.33 ns at lambda 0.90, below one L3 MLP hop, on L3-resident links.

## Conventions (skeptical)

- **Bars.** pf bar 8.052 (holes-output.txt). Composed changes need 8.052 / 0.8359 = **9.63**, because two or more
  top-level stages change (plan.py:51 alpha 0.1641; R1 RANKING-2; labelled conditional). Every visit-removal member
  is composed (wiring/chase/spelling, or construction plus chase). So is any Pass-1 fusion.
- **Strips->Bands budget.** V6 is **35.28** (R2 RANKING-2 K2: the shipped elim-v6b step at 4.5 ns 10T, i9p:5012-5019;
  the shipped 0.5.35 kernel stack includes elim-v6b, map/open-structure.md:5-6). The stale 39.79 is shown alongside.
- **Event prices (P9).** An interval-walk event priced at one MLP hop is not realised:
  - exact AVX2 walk16 is 2.85 ns on L1/L2 tables (P9.3);
  - an L3-resident table costs at least the L3 MLP hop, 4.45;
  - scalar is >= 7.9.
- **Lambda.** I use the points 0.62 / 0.90 / 1.00 / 1.121 (see E1). The catalogue row 0.52 is kept only as the
  extreme.

## New evidence (scripts in RANKING-2/)

### E1. Lambda from existing i9 counters (`i9_lambda.py`), plus a reject-only VM regression (`vm_lambda.py`)

**i9 counters.** Source: i9-stage-counters.json, 1T default build, spelling unfused from settle, wikidata-x4.
- 800.5M cycles at 5.29 GHz, IPC 2.19.
- 35.0% bad speculation, 1.92 mispredicts per long visit.
- 7.53 cycles and 16.5 instructions per visit.

The shipped loop (src/open/out_tail_tour.rs:465-520) has one data-dependent branch, `len != LONG`. Give every
bad-speculation cycle to long visits, and split the remaining cycles by instruction share:

| long-visit insns | short visit | lambda 10T | long visit (1T) |
|---:|---:|---:|---:|
| 30 | 4.62 cyc | 0.947 | 9.43 ns |
| 40 | 4.42 cyc | **0.905** | 9.99 ns |
| 80 | 3.60 cyc | 0.738 | 12.24 ns |

Other bases:
- Long visits exactly at their H row (8.685 1T): 1.003.
- Half of the bad speculation on short visits: 1.03-1.19.
- Floor (12.1 short-visit instructions at IPC 4): 0.62.

The catalogue copy row 0.52 needs the short visits to retire at the macro-fusion limit. **Central 0.90, range
0.74-1.19, floor 0.62.**

**VM regression (reject-only).** 233 Open blocks; fit split for fitting, held-out split for validation, rel-rms
4.1% / 3.3%.
- spelling_med ~ 1.08 ns VM per visit + 30.2 ns VM per long visit, with no per-block constant (n is constant).
- Visits explain 0.36 of the VM stage (90% CI 0.31-0.41), against the stale split's 0.65.
- Transferring that share to the i9 gives 0.63 (0.54-0.71). Transferring the stage ratio instead gives about 0.96.
- The VM does not decide lambda. It is consistent with 0.6-1.0.

### E2. Visit-removal family across lambda (`family_sweep.py`)

Net ms. A cell in bold clears 8.05. Rows marked (allowance) or (ESTIMATE) rest on an unconfirmed item, and only
such rows clear the haircut bar 9.63.

| member (realistic prices unless named) | l=0.62 | l=0.90 | l=1.00 | l=1.121 |
|---|---:|---:|---:|---:|
| RIF as specified, events 4.45 (L3 hop) | -3.57 | -1.28 | -0.46 | 0.54 |
| RIF + A1 (ESTIMATE), events 4.45 | 2.58 | 4.87 | 5.69 | 6.69 |
| RIF + A1 (ESTIMATE) + anchors moved, 4.45 | 4.34 | 6.64 | 7.46 | **8.46** |
| (allowance) same, events 2.85 (L1/L2 price on L3 links) | 6.35 | **8.66** | **9.48** | **10.47** |
| C-thin forest DP, realistic selection, after 1 ms build (chord = upper bound) | 3.95 | 5.46 | 6.00 | 6.65 |
| C-thin, favourable selection | 4.71 | 6.21 | 6.75 | 7.41 |
| lazy claim L=8, DRAM scratch, c_t 0.05 | 2.87 | 4.82 | 5.52 | 6.36 |
| (allowance) lazy, hot scratch, c_t 0 | 6.72 | **8.67** | **9.37** | **10.21** |
| identifier-core D2 opt (ESTIMATE prices), no A1 LRU | -0.60 | 4.87 | 6.83 | **9.20** |
| identifier-core D2 meas branch-free, no A1 | -4.84 | 0.63 | 2.59 | 4.96 |
| (allowance) identifier-core D2 opt with A1 LRU | **8.38** | **13.85** | **15.81** | **18.18** |
| literal-streaks | 1.92 | 3.59 | 4.19 | 4.91 |
| adaptive-retained-set M2 | -2.34 | -0.36 | 0.35 | 1.20 |

**Reading the table.**
- Only allowance rows clear the bar at the counter-central lambda.
- **RIF.** Its links are L3-resident on the i9 (4 B x m >= 340 KiB/block). The 2.85 row therefore prices them as if
  they were L1/L2 tables.
- **Lazy claims.** These need hot scratch for 210 MB, and c_t <= 0.03 ns. One extra uop is about 0.05.
- **identifier-core.** Its A1 is a model-only LRU co-travel credit of -8.98 ms. Its hardware relatives lost
  (1.289-1.384x). R6 identifier-io-bound prices identifier-core C2's shared-cache probe at 1.379 ns, against Open's
  links at 1.346 under the same model, so it shows no co-travel advantage.

### E3. C-thin forest DP under class-weighted credit (`cthin_lambda.py`)

Setup:
- 12 fresh blocks: 221 319 30 126 246 269 291 344 and 2 59 93 157; m 1,341,453.
- The DP is re-optimised for each credit.
- At VV 3.38, the overstated average-visit credit, it reproduces the R4 lyndon check exactly (set A 8.19).

Pooled at s = 0, before the build, under the realistic selection rows (links read + L2 gather, dependent L2 read):

| lambda | net before build |
|---:|---:|
| 1.121 | 7.65 |
| 0.67 | 5.22 |
| 0.52 | 4.43 |

- Removed visits are 77-81% literal.
- s = 5.5 is lower by about 1 ms (set A: 6.33 at 1.121).
- **STOP at every lambda <= 1.12**, including favourable selection after the build (7.41) and the L3 table. The R4
  lyndon check's "near-bar ~1-bar CONDITIONAL" came from VV 3.38. That credit adds spell 1.73 per removed visit,
  where class weighting gives lambda plus 9.448 x the long share.

### E4. Forward family at V6 (`ledger.py` [2])

| body (checked central) | ms | margin vs V6 35.28 | saving vs V6 replaced 43.33 |
|---|---:|---:|---:|
| word-dag FT (R4 check; 34.00-43.92) | 38.76 | -3.48 | 4.57 (0.57 bar) |
| R3 FT Tier B / B-seq (unbuilt A-ev 6.19) | 39.34 / 38.23 | -4.06 / -2.95 | 3.99 / 5.10 |
| R3 FT B-seq + M3 (R3 RANKING-1 projection; composed: Pass 1 + construction) | 35.19 | +0.09 (haircut needs 33.70: -1.49) | 8.14 |
| R2 tower, checked / AVX2 events 2.85 | 38.59 / 43.0 | -3.31 / -7.72 | 4.74 / 0.33 |
| P8-SIMD K-T (R4 check) | 55.30 | -20.02 | -11.97 |

- The word-dag check gives a slope of 2.86 ms per ns of event price, which counts the drain. Break-even is 3.21 ns
  against the stale budget and **1.63 ns at V6**, which is 1.2 L2 MLP hops. P9.3 measured 2.82-2.88 for the simpler
  P8 step.
- VM kill line for any construction A/B: 0.549 C0 x 35.28 / 43.33 = **0.447 C0**, provided the harness's C0 runs
  elim-v6b. If it runs the prod elimination, the line is 0.457.

### E5. Bookkeeping-free S_B stepping at the 10 GB/s cap: closed (`ledger.py` [3])

The envelope check (section 5) left it UNDECIDED at 119.02 against 119.16, with a range of -1.56 to +1.84, "free
sources". Lemma T, confirmed in the RIF check (section 5), says sources need at least one walk event per copy phrase:
4.50M x1 phrases, on tables at L2 or below.

| case | ms | margin vs cap |
|---|---:|---:|
| central + 4.50M x 1.33 | 125.0 | -5.84 |
| best of range + 4.50M x 1.33 | 123.3 | -4.14 |
| best of range at the L1 hop (0.67; does not apply) | 120.3 | -1.17 |

The envelope's F2 list of enumerated constructor classes is again fully excluded.

### E6. Offline arena-into-Pass-1 fusion (R2 streaming-induction)

- The fusion changes Pass 1 and arena, which are two top-level stages. Its ceiling is 8.6 at zero cost (R2 check),
  which is below the haircut bar of 9.63. **Under the haircut it is closed at any cost.**
- At the plain bar it needs fused node creation <= 0.55 ms, about 5.3 cyc/strip, against a plausible 33 cyc (3.77).

### E7. Composition

Compatible (non-overlapping) members at skeptical prices:
- FT at V6: 4.57;
- one V-wide member: C-thin 5.46 at lambda 0.90 (RIF, lazy claims and M2 act on the same rows);
- V-lit, identifier-core meas, no A1: 0.63;
- settle-algebra: 1.28.

That sums to **11.94**, or 9.98 after the haircut. At the stale lambda the sum is 17.46, or 14.6 after the haircut.
That is 17-25% of the 69.74 gross need, or equally of 58.29 net. P11.3's count-times-price frontier (R6) remains
the only quantitative 10 GB/s route.

## Ranking (skeptical central; lambda 0.90, V6, realistic events, no unconfirmed allowance)

| # | slug (round) | status after checks + this ranking | plausible saving | worst | paid construction | uncertainty, decisive hinge |
|---|---|---|---:|---:|---:|---|
| 1 | word-dag FT (R4) | marginal CONDITIONAL -> fails V6 | 4.57 | -0.59 | 38.76 (34.0-43.9) | high: FT-shaped AVX2 event <= 1.63 ns incl. drain at V6; A2 overlay merge <= 2.9 ns/piece (else 47.05); per-band exits at 15-20 ns |
| 2 | lyndon-thin-predictor C-thin forest DP (R4) | STOP (E3) | 4.5 (5.46 at s=0; ~4.2 at s=5.5) | 1.7 | ~11 (selection 3.3 + excision ~5.8 + gate 0.6 + build 1) | med: lambda and s; fails at 1.121 even under favourable selection |
| 3 | forward-band-sim FT (R3) | CONDITIONAL thin -> fails V6 | 3.99 | <0 (scalar 1.32-1.8x measured relatives) | 39.34 | high: unbuilt A-ev 6.19; same family as #1, not additive |
| 4 | orbit-ruling-sets lazy claims (R1) | STOP (E2) | 3.8 (DRAM scratch, c_t 0.1) | -7.3 (c_t = L1 flag load 0.67) | 7.4 + 19.6M x c_t | high: needs hot scratch and c_t <= 0.031 at lambda 0.90; same rows as #2 |
| 5 | streaming-induction offline fusion (R2) | closed under haircut (E6) | 3.77 | 0 | ~5 | med: 33 vs 5.3 cyc/strip; an alternative to #1 |
| 6 | literal-streaks (R1) | STOP | 3.59 | 1.3 | 10.36 | low: needs lambda >= 1.646 |
| 7 | settle-algebra (R2) | STOP | 1.28 | <=0 | 7.0-7.3 | low: break-even 0.1019 ns/B > 0.095 |
| 8 | identifier-core D2 (R2) | price-conditional STOP | 0.63 (meas) / 4.87 (opt) | -6.8 | body 101-108 vs 107.65 | high: only A1 (LRU) lifts it (13.85); R6 C2 probe 1.379 vs Open 1.346 |
| 9 | cut-orbit-bands tower (R2) | not admitted (P10.3); fails V6 | 0.33 (realised events) | <0 | 43.0 | low: 2.26x Open compositions; dominated by #1 |
| 10 | pass1-without-arena (R3) | exact null | 0 | 0 | 0 | none |
| 11 | post-p8-residual / P10 prefix reuse (R3) | scalar STOP measured (1.32-1.40x) | 0 (SIMD form is #1's family) | -15 | - | low |
| 12 | group-motion-lcp (R1) | STOP pf (-1.22) | 0 | <0 | 6.86 + parse | low (pf) |
| 13 | construction-lower-bound (R4) | bound; headline -> CONDITIONAL | 0 (count lever <= ~8 at V6, steps only) | - | - | med: gap tags/splits << a step |
| 14 | feasibility-envelope (R4) | CONDITIONAL scoped (check-narrowed + E5) | 0 (frame) | - | F2 acquisition <= 72.0 (4.76 ns/run) | med: F1 at <= 1.41x cheapest floors |
| 15 | periodicity-cyclic (R1) | Q1 contract mandatory | 0 (Q2 <= 0.975) | 0 | ~0.001 | none |
| 16 | visit-lower-bound (R1) | bound (scoped) | 0 | - | - | low |
| 17 | oracle-price-list (R1) | allowance | 0 | - | <= 72.0 | med |
| 18 | word-dag A, content DAG (R4) | STOP | 0 (<= 4.5 even free) | <0 | 50.70 | low |
| 19 | lyndon run-only predictors (R4) | STOP (precision <= 4.51%) | 0 | <0 | - | low |
| 20 | offset-rule a0 / a1 (R4) | STOP | 0 | <0 | a0 keeps 1.1-1.4 m; a1 >= 425 | low |
| 21 | orbit-ruling-sets rulers (R1) | STOP (42.21 < 69.74) | 0 | <0 | - | low |
| 22 | cylinder-copies (R1) | STOP | 0 | <0 | registration | low |
| 23 | cut-orbit-copy-lengths (R1) | STOP (<= 6.12) | 0 | <0 | - | low |
| 24 | phrase-end-ranks (R1) | IMPOSSIBILITY scoped | 0 | 0 | 17.4 > 11.07 | low |
| 25 | lex-phrase-starts (R2) | IMPOSSIBILITY scoped (RS, A-IND) | 0 | <0 | 63.40 | med |
| 26 | sadic-grammar (R1) | STOP | 0 | <0 | >= 94.6 | low |
| 27 | compressed-permutation-ops (R1) | IMPOSSIBILITY | 0 | 0 | - | low |
| 28 | kempa-lz (R1) | STOP | 0 | -55.8 | 236.6 | low |
| 29 | adaptive-retained-set M2 (R3) | STOP (E2) | -0.36 | -3.0 | ~18 | low |
| 30 | offset-rule-visits RIF static6 (R4) | STOP as specified (E2) | -1.28 (L3 hop) | -9.7 (7.9 ns) | 15.72 fixed + 1.54M events | high only through allowances: A1 + moved anchors + <= 3.33 ns on L3 links |
| 31 | simd-realisation P8-SIMD K-T (R4) | STOP | -11.97 | -24 | 55.30 (49.6-67.3) | low: break-even 1.30-1.70 ns/lane-step |

Additivity:
- #1, #3, #9, #11 and #31 are one construction family. #5 is an alternative to it.
- #2, #4, #29 and #30 act on the same rows (R3 RANKING-1 N4).
- #6 overlaps them on literal rows in runs of width >= 6.

## Native lane: EMPTY

Every candidate fails on a checked figure:
- FT: -3.48 at V6;
- C-thin: -2.6 at the bar;
- RIF: -1.28 as specified;
- the forward family is capped at about 1 bar by measurement (P10.4).

If lane time is spent anyway, these are the cheapest experiments. They can only reject; they admit nothing:
1. **The FT-shaped AVX2 event in isolation**, on prb3 tables with drain, interleaved with Open C0.
   - Kill above 1.63 ns-equivalent per event (V6), or above 0.447 C0 all-in.
   - It needs no full build, and it decides #1, #3 and the event side of P10-SIMD.
2. **The RIF interval-walk event on real L3-sized links.**
   - Kill above 3.33 ns at lambda 0.90, or above 4.77 ns even at the stale lambda.
   - P9 predicts a kill: the realised price is at least the L3 hop of 4.45.

## Closed routes (scope)

**New in this ranking:**
- **C-thin forest DP.** STOP at every lambda <= 1.12. Scope: W >= 6, CAP = 1, the DP-prefix policy, s in {0, 5.5}, and
  four selection price sets.
- **RIF, all variants, at realistic event prices for lambda <= 1.12.** As specified it nets <= 0.54. With A1 at 4.45
  it nets <= 6.69. Only A1 + moved anchors at <= 4.77 ns and lambda 1.121 clears 8.05, and it fails the haircut bar
  at the L3 hop.
- **orbit lazy claims L=8.** STOP for lambda <= 1.12 unless the scratch is hot and c_t is at most 0.031 (lambda 0.90,
  bar), 0.11 (stale, bar) or 0.03 (stale, haircut). DRAM scratch fails at every lambda.
- **adaptive-retained-set M2.** <= 1.20 at every lambda <= 1.12.
- **Bookkeeping-free S_B stepping at the 119.16 cap.** >= 123.3 (E5).
- **Offline arena-into-Pass-1 fusion.** Closed under the haircut (ceiling 8.6 < 9.63).
- **The forward family at V6.** It needs <= 1.63 ns per FT event including drain. Kill line 0.447 C0.

**From the checks:**
- **R4.**
  - P8-SIMD K-T at realistic prices (49.6-67.3).
  - R2 tower on AVX2 (43.0).
  - The content DAG (<= 4.5 even free).
  - 10 GB/s from Strips->Bands, from the budget.
  - Simulation/tower/prefix subclasses at 1.57-4.21x compositions.
  - a0 / a1.
  - Lemma L2 (<= 1.8).
  - Run-only thin predictors.
  - The envelope's robust exclusions: F4 traversal; F3 induction grammars via the L3 arena (142.2); F1 on direct;
    per-run local-R tours; stepping with bookkeeping; S_A bookkeeping-free.
- **R3.**
  - Scalar P8 / P10 (native 1.32-1.8x).
  - pass1-without-arena (exact null).
  - The LIMIT knee (R3 RANKING-1 N3).
  - adaptive-R at base.
- **R2.**
  - lex-phrase-starts (RS, A-IND).
  - settle-algebra.
  - identifier-core without A1.
  - Online streaming induction and Open-order induction.
- **R1.**
  - sadic-grammar, kempa-lz, compressed-permutation-ops, phrase-end-ranks, cylinder-copies, cut-orbit-copy-lengths,
    orbit rulers.
  - group-motion-lcp pf.
  - visit-lower-bound D1 / local tours.
  - periodicity Q2.
  - Lyndon A / B / C-thick / E2.

## Untested premises (each with the number that decides it)

- **U1. Where the per-visit spelling residual sits.** The i9 counters give central 0.90 with a range of 0.74-1.19.
  - A per-class (short/long) spelling counter run would replace the instruction-share split (the existing recipe
    `bench-stage-counters-i9` gives totals only).
  - No member flips inside the range without an allowance (E2).
- **U2. Elimination provenance.** Does the 0.5.35 Strips->Bands elimination price (29.35, 11.00 ns/step) already
  include elim-v6b?
  - It decides FT: +1.03 against the stale budget, -3.48 at V6.
  - It decides the tower: +1.20 / -3.31.
  - It decides the kill line: 0.457 or 0.447 C0.
  - It can be checked build-free from the cost-map recipe provenance.
- **U3. The FT event.** It needs <= 1.63 ns per event including drain at V6 (3.21 stale), and A2 <= 2.9 ns/piece.
- **U4. RIF on the i9.** The links are L3-resident, so events cost at least 4.45. The VM (2 MiB L2) cannot show this.
- **U5. The haircut.** alpha 0.1641 is a model parameter. It decides:
  - lazy claims at c_t 0 (8.67 against 9.63);
  - RIF at the stale lambda with A1 + moved anchors at 2.85 (10.47);
  - the fusion (8.6);
  - FT + M3 (35.19 against 33.70).
- **U6. RIF A1** (twin scan fused into wiring at 0.05 ns/row). This ESTIMATE is worth 6.15 ms.
- **U7. Lazy-claim c_t and scratch residency.**
- **U8. C-thin's u16 D->run table:** whether it builds in <= 1 ms and stays L2-resident on the i9, and whether union
  bookkeeping is free.
- **U9. identifier-core A1**, the LRU co-travel credit of -8.98. R6's probe model contradicts it.

## Wave-5 seeds (changed premises; none duplicates R5-R7)

### W5-1. d_SS-first bigram assembly with word accounting

This seed sharpens R3 RANKING-1 W4-3, which has not been run.

**Changed premise.** No elimination and no simulation:
- compose only at strip-strip junctions (d_SS about 0.91M x1, against Open's 2.67M steps);
- turn gap junctions (about 0.92M) into tags;
- assemble each final band word once, which replaces 1.65M tape puts (32.9 MB) with the 12.07 MB of final words.

**Target at V6 (arena and seal kept).**
- The replacement must cost <= 16.79 ms. At Open-like prices (4.5 ns per composition and 7.79 ns per put, K2), d_SS
  costs 11.18.
- That leaves <= 4.7 ms for ordering and tags, i.e. <= 2.56 ns per d_2 junction.
- The ceiling is 13.6 ms (1.7 bars) inside one top-level stage, so no haircut applies.

**Decision census** (oracles used for counting only; at most 8 fresh blocks, held-out included):
- the interval-narrowing events needed to assemble Open's sealed bands from the bigram DAG;
- the bytes written;
- the working set against 256 KiB.

Close the seed if it needs >= 2.5 d_SS events or more than about 1 realised event per d_2 junction.

### W5-2. Lambda-free visit removal

**Changed premise.** Price visit removal on its lambda-independent credit alone: chase 1.433 + wire 0.22 = 1.653 ns
per removed visit. Select at band granularity from the seal's records and a Pass-1 bitmap of run starts, not by a
per-row twin scan or a per-head walk.

**Target.** For RIF's 8.21M removed visits the lambda-free gross is 13.57 ms. Selection, walks and composite codes
must then fit in <= 3.94 ms (haircut bar), i.e. <= 0.48 ns per removed visit or <= 4.8 ns per band.

**Census.** Count the share of RIF's removed rows whose parallel-path witness is a band adjacency, meaning the band
image lies inside one thin-run segment of Q_a.

**Kill.** Close the seed if that share is < 70%, or if the walk events needed exceed 0.1 per removed row. This is
not W4-1's frontier pricing. It removes the per-row scan that dominates every V-wide member's fixed cost.

## Replay (from rounds/R4/RANKING-2/; each well under 2 minutes)

```
python3 -B cthin_lambda.py ../checks/lyndon-thin-predictor/npz 0 221 319 30 126 246 269 291 344 > cthin_A_s0.txt
python3 -B cthin_lambda.py ../checks/lyndon-thin-predictor/npz 0 2 59 93 157 > cthin_B4_s0.txt
python3 -B cthin_lambda.py ../checks/lyndon-thin-predictor/npz 5.5 221 319 30 126 246 269 291 344 > cthin_A_s5.5.txt
python3 -B rif_lambda.py > rif_lambda.txt          # RIF ledger, lambda sweep (check's price_check, read-only)
python3 -B i9_lambda.py > i9_lambda.txt            # E1 i9 counter attribution
python3 -B vm_lambda.py > vm_lambda.txt            # E1 VM regression (reject-only)
python3 -B family_sweep.py > family_sweep.txt      # E2 table
python3 -B ledger.py > ledger.txt                  # E4-E7 arithmetic
```
