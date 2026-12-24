# R6 RANKING: skeptical ranker across R1-R6, with the structure x floors frontier

Status: **FINAL (2026-12-24)**. Build-free: arithmetic on existing exact x1 records (no capture loads, no builds, no
git writes). Script and raw output: `rounds/R6/RANKING/frontier.py` -> `frontier.out`, `frontier.json`.

Inputs read: BRIEF, MANIFEST, principal notes P1-P11.1, map/prices.md, the i9-floors.json `headroom` bases, the R4
feasibility-envelope and construction-lower-bound (CLB) files and the CLB check, R2 RANKING-1/2, R3 RANKING-2, R4
RANKING-2 (part), R5 RANKING, all five R6 candidates and all five R6 checks. R7 (running) is not ranked.

Rule applied throughout: an optimistic price is wrong until a check or a native measurement confirms it.
- Every interval-walk event is priced at >= the P9.3 realised 2.85 ns.
- Every band start carries P10.2's 15-20 ns of control (VM, applied in the rejection direction only).
- VM numbers only reject.

## Verdict

- **Native lane: EMPTY.** No R1-R6 mechanism has a checked margin of one bar at realised prices.
  - R6 adds no candidate. Its five items are STOP, a menu-scoped STOP, or an audit with priced saving 0.
  - P11.1 closed the last construction candidate (forward band family, K-T16) at the bar on a measured VM floor.
- **10 GB/s.** No composition of live levers comes near the 69.74 ms need: about 11 ms at skeptical centrals (R5's
  10.8, after P11.1's downgrade of the forward family), which is 16%.
- **Structure x floors frontier (the deliverable).** Exact structural count levers that compose on disjoint stages
  move the F1 floor total as follows:

  | tier | levers | total (ms, x1) | allowed uniform realised/floor ratio |
  |---|---|---:|---:|
  | Open's counts | none | 104.50 | 1.141 |
  | T1 | attained exact counts | **101.88** | **1.170** |
  | T2 | T1 + the proved d_SS bound on elimination steps | **92.51** | **1.289** |

  - P11 estimated that the count levers relax F1 "to roughly 1.5x". That holds only when a fourth lever is added:
    copying the LZ77 phrases of >= 64 B inside Open's frame, priced on exact x1 counts. That lever needs an F2-lite
    acquisition of (source, length, resume row) for 582K phrases at <= 20.2 ns/phrase all-in at floors, and no known
    constructor class meets that (T3: 80.76 ms, ratio 1.476).
  - At T2 every stage except spell_settle could individually stay at today's price with the rest at floors.
    **spell_settle alone still blocks** (121.49 > 119.16), and it carries 19.9 of the 45.3 ms of price cut that T2
    still needs.
- **R6 corrections, adopted from the checks:**
  - **R4 F3 BWT-derived RLSLP.** The premise was unsupported, not refuted. The counted grammar has 0.861-0.863 r rules.
    The decoder OPL row 12 defines, counted exactly, costs 103.44 ms, so the window is A = 15.72 ms. The class is
    contained in F2.
  - **mtf-window.** Its IMPOSSIBILITY holds for total online deciders only: about 47% of decisions are decidable
    online. The STOP stands by reduction to R1 literal-streaks, R3 and R4 M.
  - **identifier-io-bound.** "Links closed for every chain-follower" is order-sampled, not proved.
  - **a-ind-census.** The pf exclusion widens to "composition or walk per junction", and its margin shrinks to
    -1.49 ms at 1T floors.
  - **hybrid-regions.** The STOP is menu-scoped and adds A1 as a third corner condition.

## 1. Ranking of live mechanisms (x1 ms pf; skeptical central at checked, realised prices)

Groups replace the same span or the same visits, so take the maximum within a group:
- C: construction, the Strips->Bands span. V6 replaced 43.33, budget 35.28.
- W: Pass 1 thin path and wiring. These are Open-internal.
- V: visit removal.
- S: settle.

| # | mechanism (round) | state after checks | plausible [worst .. best] | paid construction | group | decisive uncertainty |
|---|---|---|---:|---:|---|---|
| 1 | qfree-consumer A2, inverse-G wiring (R5) | price-hinged STOP | **+3.0** [-9.0 .. +8.2] | body 17.5-21.6 | W | U5: wiring band price 3.76 (stage) vs 8.65 (i9p); <= 1.41 extra uops/segment for 1 bar |
| 2 | streaming-induction, offline arena fusion (R2) | online IMPOSSIBILITY; offline ceiling 8.6 < haircut bar 9.63 | **+3.0** [0 .. +8.6] | fused node creation (<= 5.3 cyc/strip) | C/W (Open-internal) | per-strip increment unmeasured |
| 3 | lyndon C-thin forest DP (R1 -> R4) | STOP (best i9 corner 7.30 < 8.05) | **+3.0** [-1.7 .. +7.3] | ~6 | V | lambda >= 0.82; L3 tables on the i9 |
| 4 | forward band family: P10-SIMD K-T16 / word-dag FT / P8-SIMD (R3-R5, P11.1) | **STOP at the bar** (measured gather-free floor 1.99-2.08 ns/lookup VM; projected all-in 0.47-0.53 C0 vs 1-bar line 0.447) | **+2.5** [-5.4 .. +6.2] | 37-42 | C | K16 schedule factor <= 1.15 and SIMD band control <= ~6 ns/band, neither measured; VM projection can only reject |
| 5 | identifier-core D2 (R2; R6 hybrid-regions, identifier-io-bound) | price-conditional STOP; I/O does not close it | **+2.2** [-9.6 .. +6.4] | body 92-108 | V-lit | lambda >= 0.563 (opt) / 0.82 (meas); A1 LRU credit is model-only |
| 6 | two-coordinate hybrid towers (R5) | 10 GB/s-scoped STOP; sub-bar at mid | **+2** [-12.3 .. +11.6] | 94.4-96.9 + extent + registration | V | per-row output registration (>= 0.5 ns/row), T_c identification |
| 7 | orbit lazy claims (R1) | STOP-leaning | **+1.5** [-1.3 .. +10.2] | claims + c_t | V | L2-windowed scratch with c_t <= 0.24 ns |
| 8 | literal-streaks skip-wiring (R1; R6 mtf-window reduces to it) | STOP robust | **+1.5** [+1.5 .. +4.4] | construction floor 13.30 | V | reopen test 7.22 fails at L3 stream prices; knowledge is free at W = 0, but exploitation is capped at +4.91 |
| 9 | settle-algebra (R2) | STOP | **+1.3** [0 .. +7.4] | 7.0-7.3 | S | fused settle >= 0.102 ns/B vs 0.095 |
| 10 | cut-orbit-bands tower (R2) | not admitted (P10.3) | **+1** [+0.3 .. +4.7] | 38.6-43.0 | C (dominated by #4) | 2.26x Open's compositions |
| 11 | maximal bands / band-record-floor BE (R2 W3, R5) | exact count lever | **0** [-0.9 .. +1.4 floors; <= 3.55 stage] | coalescing test | C | frontier T1 member; detection labelled free |
| 12 | hybrid-regions routing (R6) | STOP, menu-scoped | **0** [0 .. +8.53 paper corner] | - | V | corner needs merge <= 1.165 ns/item (realised 3.95), refill <= 0.118 ns/hop and A1 |
| 13 | d_SS construction count lever (R4 CLB + check) | bound | **0** [<= 9.37 floors; <= 19.35 stage] | - | C | attainment with zero selection; gap tags free (T2 vs T2a: 4.91 ms); R7 pair-quotient tests it |
| 14 | F2-lite: LZ77 >= 64 B copies inside Open's frame (OPL row 5 at the frontier; this ranking) | allowance, no constructor | **0** [<= 7.96 floors at a' = 6.5; <= 28.35 stage, resume 6.5] | (S, Len, resume row) for 582K phrases | V/copy | every in-frame acquisition class priced so far fails (P7, cylinders, two-coordinate registration, OPL row 5 at <= 24-40 ns/group) |
| 15 | F2 copy parse from runs (R1 OPL, R4, R5, R6 audit) | allowance, no constructor | **0** (only 10 GB/s-scale room: A <= 85.07) | - | copy | parse plus ISA anchors for literals (P11.2); RLSLP is contained in it |
| 16 | RLSLP window (R6 completeness-audit + check) | contained in F2 | **0** | A = 15.72 (OPL-defined decoder); -25 .. 33 random access; 49.0 serialised | copy | rule-table residency |
| 17 | a-ind-census, last copy window (R6) | STOP (pf IMPOSSIBILITY margin -1.49) | **0** | - | copy | 1.15 ns/visit price and Lemma Q |
| 18 | identifier-io-bound (R6) | STOP for any I/O closure | **0** (a bound, not a lever) | - | - | P10.2 control applied to streak exits |
| 19 | mtf-window (R6) | STOP by reduction | **0** | rank carry 0.20-2.02 | - | - |
| 20 | completeness-audit (R6) | CONDITIONAL audit; no uncovered route with a priced saving | **0** | - | - | coverage is an enumeration (s3) |
| 21 | RIF static6 (R4); group-motion V5-D (R1); adaptive-retained-set M2 (R3) | STOP | 0 / 0 / -2 | - | V | - |
| 22 | P8 / prb / prb3 scalar forward simulation (native) | STOP (measured, 1.22-1.8x Open's replaced stages) | -9 .. -35 | - | C | none (measured) |

**Composition at skeptical centrals.** Take max(C) 3.0, plus W 3.0, plus max(V) 3.0, plus V-lit 2.2, plus S 1.3.
That is 12.5, or about 10.4 after the 0.836 composition haircut: 15% of 69.74. The optimistic upper ends sum to about
36 ms after the haircut.

## 2. Native lane: EMPTY

The rule is a checked margin, and nothing has one.
- The closest construction member (#4) is projected below one bar on its measured floor.
- The closest wiring member (#1) hinges on an Open-internal price inconsistency. Its wiring band price is 3.76 by
  the stage anchor and 8.65 by i9p, and it belongs to the typed-hole campaign (W6-2).
- Nothing in the frontier is a lane item. Every frontier lever is either a count bound without a mechanism (d_SS), a
  sub-bar exact lever (maximal bands 1.36 ms at floors), or an allowance with no constructor (F2-lite).

Decision experiments that would move this ranking, none admissible as a lane slot:
- **Spell_settle in-situ split on the i9.** This is a workstation recipe, because the VM cannot measure it. It
  decides lambda, which governs #3, #5, #8 and the D0 pack8 stores lever. It also decides how far the frontier's
  binding stage sits from 7.45 cycles per visit.
- **d_SS attainment.** This is build-free and is R7 pair-quotient-induction's question. The frontier adds a gap-tag
  price test: T2 needs each of about 0.92M I-gap and R-block tags at well under one step (T2a at one step is 4.91 ms
  worse).

## 3. Structure x floors frontier

### 3.1 Basis
F1 is Open's event shape priced at the i9 10T headroom floors (i9-floors.json; R4 envelope basis F). The total is
104.50 ms, which reproduces R4. The spell_settle floor is split using its own basis string, "4.05 cyc/row
spelling incl. LONG branch (llvm-mca 2.05) + p5 settle-crc 14 cyc/64 B":
- the CRC part, 0.0448 ns per output byte, gives 9.40 ms;
- the short visit costs 0.420 ns (2.05 cyc);
- each long visit costs 6.385 ns extra.

The count-weight split that R4's agg.py used (byte 0.036, visit 0.584, long 4.91) gives the same T2 total, 92.51.

### 3.2 Count levers (exact, x1; `frontier.out` section L)

| count (F1 price) | lever | exact? | count change | ms at floors | composes with | status |
|---|---|---|---|---:|---|---|
| elimination steps (5.327 ns, 26 cyc) | d_SS bound: strip-strip junctions, gap tags free (CLB check) | bound (Lean `program_bound`), not attained | 2,668,970 -> ~0.91M (0.87-0.94M) | **-9.37** (-9.21 .. -9.58) | all | no mechanism; zero selection overhead assumed |
| same | d_2: gap tags charged as compositions (CLB) | bound | -> 1,831,217 | -4.46 | all | no mechanism |
| same | census best measured Rauzy order | exact, attained | -> 2,223,511 | -2.37 | all | its selection costs 831 ns/step (1,848 ms); online_flat costs 159.6 ns/step: **not a lever** (reopen <= +4.9 ns/step) |
| bands (seal 5.921 ns) | maximal bands P_G (`listBandMaps_mergeCoherentBands`) | exact, attained (count) | 827,858 -> 598,260 | **-1.36** | all | coalescing test labelled free; wiring is per row in F1 |
| records (pass1 1.0654 ns) | maximal runs instead of 127-cut records | exact (representation) | 16,320,934 -> 15,141,602 | **<= -1.26** | all | upper bound: continuations ride the thick path; crosses the hole's input format (mtf_rle2) |
| visits (chase 0.9326 + spell 0.42 / +6.385 long) | LZ77 phrases >= 64 B copied in Open's frame (OPL hybrid, exact x1) | exact given (S, Len) | chased and spelled 26.57M -> 16.06M; +582,015 copies, 462,632 resume groups | **-11.75** with (S, Len) free; -7.96 at a' = 6.5 ns/phrase | all (wiring kept) | **allowance**: needs (S, Len, resume) at <= 20.2 ns/phrase all-in; sources must be emitted already across Open's lanes (unpriced) |
| same | every LZ77 phrase (LAMBDA 2) | exact given the parse | -> 5.58M phrases | -26.46 free; -10.54 at a' = 2.85; -9.84 at a' = 6.5 | all | the F2-in-frame edge: 4.7 ns/phrase for the whole parse |
| chase misses (0.9326 -> port-6 0.555) | L2-resident links | - | miss@256K 15% -> 0 | <= -10.02 (all m); **<= -3.7 credible** | all | entropy: ceil(log2 m_b) bits alone fit 256 KiB on 181/233 blocks; with 4 code bits 105/233 (0.365 of m); with 8, 10/233 |
| excluded at floors | LIMIT 4 / 2 | exact | - | +7.83 / +27.76 (worse) | | R4 envelope |
| | literal-streaks | exact | -5.98M visits | gross 8.1-9.3 vs construction floor 13.30 | | negative |
| | settle algebra (word-level CRC) | exact | - | break-even 0.1019 ns/B vs the 0.0448 floor | | negative |
| | in-frame cylinder copies, P7 twins | exact | - | negative at stage prices, so worse at floors (savings shrink, registration does not) | | negative |
| | arena fusion into Pass 1 | - | a price change, not a count | | | outside the count frontier (#2) |

Net visit lever at floors after a further per-phrase (S, Len) price a' (resume 6.5 ns/group already in):

| LAMBDA | a' = 0 | 2.85 | 6.5 | 12 | 20 |
|---|---:|---:|---:|---:|---:|
| 2 | 26.46 | 10.54 | -9.84 | -40.55 | -85.22 |
| 16 | 12.99 | 10.05 | 6.29 | 0.62 | -7.62 |
| 64 | 11.75 | 10.09 | **7.96** | 4.76 | 0.11 |
| 256 | 8.16 | 7.52 | 6.71 | 5.49 | 3.71 |
| 512 | 6.32 | 6.01 | 5.61 | 5.01 | 4.15 |

### 3.3 Compatible tiers
Steps act on elimination, bands on seal, records on pass1, visits on chase and spell, and misses on the chase floor
of the remaining visits. They are disjoint, so the sums are exact within the model.

| tier | total ms | vs F1 | uniform ratio rho | today's pf with these counts | share of that gap to cut |
|---|---:|---:|---:|---:|---:|
| T0 F1, Open counts | 104.50 | 0 | 1.1406 | 188.90 | 0.826 |
| **T1 attained exact counts** (maximal bands + maximal-run records) | **101.88** | -2.62 | **1.170** | 183.80 | 0.789 |
| T2a T1 + steps at d_2 | 97.42 | -7.08 | 1.224 | 174.59 | 0.718 |
| **T2 T1 + steps at the d_SS bound** | **92.51** | -11.99 | **1.289** | 164.46 | 0.630 |
| T3 T2 + >= 64 B copies, (S, Len) free | 80.76 | -23.73 | 1.476 | 136.09 | 0.306 |
| T3b same, a' = 6.5 ns/phrase | 84.54 | -19.95 | 1.410 | 139.88 | 0.374 |
| T3w T3 + no links for copied rows (parse known before wiring) | 78.50 | -25.99 | 1.519 | 132.54 | 0.248 |
| T3x T2 + the whole parse copied in Open's frame, free | 66.05 | -38.44 | 1.806 | 101.07 | (inside the cap at today's prices) |
| T4 T3 + L2-resident links (not credible beyond about 3.7 ms) | 74.70 | -29.79 | 1.596 | 136.09 | 0.276 |

**Frontier answer.**
- The best total from exact structural count levers without an oracle is **T2 = 92.51 ms**. It is T1 (101.88,
  attained) plus a proved but unattained composition bound.
- On T2, 10 GB/s needs every stage at <= 1.289x its floor, against 1.141x without levers. From today's prices at T2
  counts (164.46) that is 63% of the remaining headroom, against 82.6% without levers.
- P11's "roughly 1.5x" is T3 or T3w. It holds only with a free long-phrase parse inside Open's frame, which is F2's
  obstruction cut to about 10% of the phrases.
- Even T3 at today's stage prices (136.09) misses the cap by 17 ms. The count levers do not remove the
  constant-factor programme; they shrink it from 69.74 to 45.3 ms (T2) or 16.9 ms (T3).

### 3.4 Per-stage budgets the stages would still need (T2; cycles at 4.881 GHz; `frontier.out`)

| stage | count at T2 | floor ns (cyc) | uniform budget at rho 1.289 ns (cyc) | today pf ns (cyc; ratio) | cut needed ms | max if the rest at floor ns (cyc) | today's price kept, rest at floors |
|---|---:|---:|---:|---:|---:|---:|---:|
| pass1 | 15,141,602 records | 1.065 (5.20) | **1.373 (6.70)** | 2.046 (9.99; 1.92) | 10.19 | 2.825 (13.8) | 107.36 ok |
| arena | 755,021 strips | 7.785 (38.0) | **10.03 (49.0)** | 11.69 (57.1; 1.50) | 1.25 | 43.1 (210) | 95.46 ok |
| elimination | 910,000 steps | 5.327 (26.0) | **6.86 (33.5)** | 11.00 (53.7; 2.07) | 3.76 | 34.6 (169) | 97.67 ok |
| seal | 598,260 bands | 5.921 (28.9) | **7.63 (37.2)** | 11.68 (57.0; 1.97) | 2.42 | 50.5 (246) | 95.96 ok |
| wiring | 26,567,581 rows | 0.215 (1.05) | **0.277 (1.35)** | 0.338 (1.65; 1.57) | 1.62 | 1.218 (5.9) | 95.77 ok |
| chase | 26,567,581 visits | 0.933 (4.55) | **1.202 (5.87)** | 1.433 (6.99; 1.54) | 6.15 | 1.936 (9.4) | 105.81 ok |
| spell_settle | 26,567,581 visits | 1.184 (5.78) | **1.526 (7.45)** | 2.275 (11.10; 1.92) | **19.90** | 2.187 (10.7) | **121.49 BLOCKS** |
| whole call | 15.14M maximal runs | 29.8 cyc/run at floors | cap 38.4 cyc/run | Open 60.9 cyc/run | 45.3 | | |

T1 gives the same picture at rho 1.170. Its budgets are pass1 6.08, elimination 30.4 (on 2.67M steps), seal 33.8,
wiring 1.23, chase 5.33 and spell 6.76 cyc. There spell_settle blocks alone (130.86), and pass1 (116.73) and
elimination (117.02) are 2.1-2.4 ms from blocking.

Two readings for the typed-hole campaign:
- **pass1 may already meet T2.** R3's bottom-up Pass 1 of 21.86 ms is 6.54 cyc/record on 16.32M records, under
  T2's 6.70. The stale 33.41 is the only reason pass1 looks far off. Kept at 21.86 with the rest at T2 floors, the
  total is 98.24.
- **spell_settle is the binding stage of every tier up to T2.** It needs about 7.45 cyc/visit (6.76 at T1), against
  11.1 today and the 5.78 floor (4.05 spelling + 1.73 CRC). Only the visit lever (T3) relieves it structurally:
  16.06M spelled visits instead of 26.57M.

### 3.5 Caveats on the frontier (labelled)
- **Elimination floor and puts.** The 26-cycle elimination floor is the V6 kernel bound (llvm-mca 13 + 13
  mispredicts). The record does not say whether it covers the 1.65M puts and 32.9M tape bytes. If it does not, F1 and
  every tier rise by up to about 3.1 ms (32.9M x put_byte 0.095).
- **Per-composition price.** T2 prices the d_SS compositions at Open's per-step floor. A construction that attains
  d_SS has a different order and different selection work, and no attained order is near zero overhead.
- **Visit lever scope.** T3 assumes copy sources are already emitted. Open runs 4-12 lanes per block, so a source in
  another lane's unfinished segment is unpriced (cf. R5 W6-1's source-restriction penalty). It also keeps wiring for
  skipped rows (T3w drops them).
- **Floors are not achieved kernels.** The rho values are requirements, not forecasts.

## 4. Closed routes (decisive bound, scope)

1. **10 GB/s from any live lever or composition.** Skeptical about 10.4 ms after the haircut; optimistic upper ends
   about 36. Additive R2 ceilings 67.32 < 69.74.
2. **10 GB/s inside any sub-hole that keeps part of Open at stage prices** (R4 C).
   - ThinQ+Strips 87.11 > 85.76 rests on the stale pass1 price.
   - ThinQ+Bands 62.11 > 37.91.
   - Links 56.40 > 28.92.
   - Runs->Tour 72.88 > 58.58.
   - Runs->Links 48.10 > 20.51.
   - Strips->Bands and Tour->Output have no cap.
   - New: at T2 counts only spell_settle blocks alone (s3.4).
3. **Construction in model M (CLB + check).** Every construction needs >= d_SS ~0.91M compositions (d_2 1.83M with gap
   tags). The lever is <= 9.37 ms at floors. Simulation, tower and prefix-reuse classes perform 1.57-4.21x Open's
   compositions. Band-for-band constructors floor at Open's per-band cost (P10, P10.2, P11.1). This covers two-sided
   meet-in-the-middle constructions; the M escape is band-skipping holes.
4. **Forward band family** (P8 scalar, prb/prb3, P8-SIMD, P10-SIMD K-T16; P9-P11.1): STOP at the bar on measured
   floors. Reopen needs band control <= ~6 ns/band all-in with a K16 schedule factor <= 1.15.
5. **F1 family limits (R4).**
   - Plain traversal F4: <= 0.502 ns per step needed, while the tables exceed L2.
   - F4' (R6): any n-item distribution pass costs >= 440.4 / 608.1 ms.
   - Sort-based ranking of the tour: 77.05 against the chase's 38.07 (stops-ledger L, confirmed at i9 prices).
   - Head ranking: >= 141.3.
   - Late permutation by band 150.45 against 98.51; by F bucket 1,279.2.
   - Open's events on direct: 145.84 > 90.72.
6. **Grammar families.**
   - Induction-derived (Rauzy-Veech-Zorich): excluded at every cited sharing price (105.20 free sharing at S = r - 1;
     125.34 with one L2 hop per step; 148.02 at the measured 1.812 r).
   - BWT-derived RLSLP: **premise unsupported**. The memoised decoder with its L3-priced rule table is excluded even
     with free acquisition. L2-resident or sequential forms are F2-contained (window 15.72-49.0 ms against F2's 85.07).
   - Recompression on runs: >= 57.63 ms even at the inadmissible one-hop allowance, 107.91 realised.
   - CDAWG at one rule per edge: A = 9.05 < front 11.70, a 3.6-4.6% margin.
   - Every grammar on direct: g cap 4.30M < z.
   - Rytter / Gagie-Navarro-Prezza (z <= g) is used only for the general cap.
7. **Copy-constructor classes at the cap (R4 F2; R6 audit).**
   - Local-R tours (S_A, S_B), stepping with and without bookkeeping, walks and Kempa sampling (<= 1.90 ns/probe
     needed).
   - Route F lockstep: excluded only by the P9 realisation, 134.04 realised; at the chase-hop allowance 79.58, a
     5.49 ms margin.
   - G3b reach object: 125.45.
   - KKP Precopy: 261.3.
   - The A-IND last window (R6 a-ind-census): cap closed by positions at the P9.3 gather, 54.8 > 51.98; direct closed;
     pf IMPOSSIBILITY at floors 37.77 > 36.28, scoped to composition or walk per junction.
   - Frame R gap-arithmetic parses: one chain per block >= 72.22; multi-block interleave 70.1-74.0 + >= 0.33 ns/phrase.
   - Intra-block chains are still OPEN (R5 W6-1).
8. **Copy routes in Open's frame.**
   - Free LZ77 oracle replacing chase + spell + settle: 66.15 < 69.74, i.e. A_10 -5.17 at stage prices.
   - Phrase-end-ranks forced selects 17.4 > 11.07 for Links->Output.
   - OPL row 5 hybrids: STOP unless (S, Len) costs <= 24-40 ns/group at stage prices.
   - At the T2 floor tier the window narrows to <= 20.2 ns/phrase (LAMBDA 64): an allowance, not a route.
   - Twins, P7 and cylinder copies: registration.
9. **Identifier family.** No I/O-complexity closure exists: the AV floor is <= 1.24 ms, attainable within <= 5.01.
   - Links->Output and ThinQ+Bands are closed conditionally, on P6 and on P10.2 control for the tested
     chain-follower classes.
   - The routing menu pays at most 0 realised, with a +8.53 corner that needs C1 + C2 + C3 + A1.
10. **Visit-class levers at the best-evidenced lambda.** These close while lambda < 0.82:
    - C-thin (7.30 < 8.05 at its best i9 corner);
    - literal-streaks (construction floor 13.30);
    - RIF;
    - adaptive M2;
    - LIMIT (+7.83 at floors).
11. **Settle/CRC algebra.** Break-even 0.1019 > 0.095 ns/B; the whole settle is 14.5-19.9 < 69.74.
12. **Online induction and MTF windows.**
    - Open's right-end order is 0% executable online.
    - Bucket-front members reach <= 7.09.
    - No total online D-side decider exists (fooling pairs). Literal and PIDX knowledge is free at W = 0 in F
      coordinates, so its exploitation is the binding constraint, and that is already STOPped.
13. **Carried R1-R3 closures, each with its own scope:**
    - visit-lower-bound (D1 13.85, A1 >= 0.493 m);
    - compressed-permutation-ops (T1/T2, P_1 = 0.540 m);
    - sadic-grammar 94.6 > 90.61;
    - kempa-lz 236.6;
    - lex-phrase-starts 63.40 > 57.67;
    - periodicity Q2 <= 0.975 (the Q1 contract is mandatory);
    - P4 LIMIT knee;
    - P7 twins v2;
    - two-coordinate induction >= 152.7 LB;
    - Q-free chase (>= 0.5436 m entries).

**Completeness-audit coverage map (R6, corrected by its check).**

| class | covering closure | charged price |
|---|---|---|
| (a) order-free output | a1 n-item: F4' | 440.4 / 608.1 |
| | a2 tour sort: stops-ledger L | 77.05 vs 38.07 |
| | a3 head ranking | >= 141.3 |
| | a4 KKP: F4 + F2 walks / stops-ledger B | 261.3 |
| (b) late permutation | b1 lanes: F1 (already shipped) | |
| | b2 by band | 150.45 vs 98.51 |
| | b3 by F bucket | 1,279.2 |
| | b4 places-first: RD #3872 KILLED / F2 | |
| (c) two-sided | c1: model M | |
| | c2: F1 | |
| | c3 pair structures: stops-ledger; route F by P9 | 134.04 realised, 79.58 allowance, margin 5.49 |
| (d) hybrid routing | menu-scoped STOP (R6 hybrid-regions) | <= 3.33 at floors among cited decoders |
| (e) algebraic cycle methods | T1/T2, Cost.lean (Zorich batches remove <= 1 piece), DE:20, stops-ledger B, BSGS | |
| (f) literature s3 | #1: F2 window, open | |
| | #2: RLSLP F2-contained; recompression STOP; CDAWG STOP (one rule per edge); BMS -> RS | |
| | #3: F3 induction | |
| | #4: no universal probe bound beyond D1 | |

## 5. Untested premises (with the number that decides each)

| id | premise | decided by |
|---|---|---|
| U1 | d_SS attainment | ~0.91M compositions at <= +4.9 ns/step selection, gap tags at << 5.3 ns (T2 vs T2a: 4.91 ms). R7 pair-quotient-induction |
| U2 | Elimination floor includes the 1.65M puts / 32.9M tape bytes | if not, F1 and every tier rise by <= 3.1 ms |
| U3 | lambda in situ (i9 spell split) | decides C-thin >= 0.82, identifier-core >= 0.563 / 0.82, RIF >= 0.83 and the frontier's binding stage (7.45 cyc/visit at T2) |
| U4 | Pass-1 price | bottom-up 21.86 (6.54 cyc/record) vs stale 33.41. At 21.86 per-record cost, pass1 is inside T2's 6.70 cyc/record budget |
| U5 | Open's wiring band price | 3.76 (stage) vs 8.65 (i9p). Decides qfree A2 (0.54 vs 1.02 bar) |
| U6 | F2-lite acquisition | (S, Len, resume) for 582K phrases >= 64 B at <= 20.2 ns/phrase all-in at floors (<= 48.7 at stage prices), with sources ready across lanes. No class meets it |
| U7 | K16 schedule factor <= 1.15 and SIMD band control <= ~6 ns/band | reopen line of the forward family (P11.1) |
| U8 | Links lower envelope +1.43 ms at cited control (R6 identifier-io-bound) | a streak-exit control realised well below P10.2's 15-20 ns (probe term ~0.6 ns) would reopen Links->Output by <= 1.4 ms |
| U9 | Whole-frame residency/I/O bound for link-array decoders (R5 W6-3; R6 check) | entropy says fixed-width links with >= 8 code bits exceed L2 on 223/233 blocks; no time-model bound yet |
| U10 | CDAWG grammar with fewer than one rule per edge | break-even g 1.536 r vs counted 1.59-1.61 r; such a grammar would fall into F3 general, which is F2-contained |
| U11 | RLSLP decoders with L2-resident or sequential rule access | window <= 32.9 ms random-access, 49.0 serialised (an F2 parse of 2.24 z phrases) |
| U12 | Walk-substituted junctions at the pf copy window (a-ind-census check) | the -1.49 ms margin rests on 1.15 ns/visit and Lemma Q |
| U13 | Offset-rule oracles a0/a1 without the arena law | UNDECIDED (R4) |
| U14 | Maximal-band coalescing test cost | must stay << 5.9 ns per removed band for the 1.36 ms |
| U15 | Copy-source readiness across Open's 4-12 lanes | unpriced in T3 |

## 6. Wave-7 seeds (changed premises that escape the closures; none duplicates an R7 slug)

R7 is running cycle-certificate, run-signature-sources, segment-stitch-delivery and pair-quotient-induction. These
seeds either hand those R7 rankers a frontier budget, or attack a premise that no round has priced.

- **W7-1 f2-lite-in-frame (copy route, frontier-scoped).**
  - Changed premise against R4 F2, phrase-end-ranks and OPL row 5: keep Open's tour for literals and short phrases,
    and acquire (S, Len, resume row) only for LZ77 phrases >= 64 B, which is 582K x1 covering 10.51M visits. F2's
    ISA-anchor obstacle (P11.2) disappears, because the chase supplies literal rows.
  - Budget (s3.2): at T2 floors <= 11.75 ms including P5's one non-local select + miss per group, i.e. <= 20.2 ns per
    phrase for (S, Len) with sources ready. At stage prices <= 28.35 ms, of which 20.3 is above the bar: 34.9
    ns/phrase.
  - Kill lines: any per-row registration (P7: >= 0.46 m stores >= 6.1 ms); a source-readiness penalty above 15% of
    phrases; or (S, Len) costing more than 2 realised events per phrase.
  - First step, build-free on 8 fresh blocks: for >= 64 B phrases, measure the share whose end row is a run head
    (P3: LF chain-end resume is a per-run constant) and whose source lies in a finished lane segment.
  - Hand R7 run-signature-sources and segment-stitch-delivery this budget.
- **W7-2 gap-tag-free composition (construction count lever).**
  - Changed premise against CLB: compose only strip-strip junctions (d_SS ~0.91M) and derive each I-gap/R-block tag
    by a branchless restriction, a 2-3-compare search over sorted piece ends, instead of a step.
  - Budget: T2 needs about 0.92M tags at well under one 5.3 ns step, and the composition order's selection overhead at
    <= +4.9 ns/step (census).
  - Method: count tags and the search depth per tag on 8 blocks, replaying Open's arena (CLB scripts), and price the
    tags from cited rows (cmp32_avx2 0.282 per compare batch; branch_miss 3.65 for any data-dependent exit).
  - Decides U1's tag half. The order half is R7 pair-quotient-induction's.
- **W7-3 spell-settle count census (the frontier's binding stage).**
  - Changed premise: spell_settle's 5.78-cycle floor is charged per visit, but its LONG branch (about 2.0 cyc/row
    averaged, 6.39 ns per long visit) and its literal stores are counts.
  - Census on 8 blocks:
    - long visits per band word, i.e. repeated long words that could be emitted from one register-resident copy;
    - literal-streak store packing (D0 pack8 counts);
    - mispredicting LONG transitions per visit (1.92 per long visit on the i9).
  - Price each at floor cycles. Decides whether any count lever reaches T2's 7.45 cyc/visit without a parse.
  - Typed-hole handoff if Open-internal.
- **W7-4 link-entropy residency bound (theory; sharpens R5 W6-3).**
  - Changed premise against R6 identifier-io-bound: bound the WHOLE visit stream of link-array decoders in a
    time-plus-residency model, not the identifier sub-permutation in ideal-cache I/O.
  - Start from s3.2's entropy table: fixed-width links with >= 8 code bits exceed 256 KiB on 223/233 blocks.
  - Decides whether the chase floor's 10.02 ms miss component (0.933 vs 0.555 ns/row) is a true floor (closing T4) or
    a lever (<= 3.7 ms credible).

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/RANKING
python3 -B frontier.py > frontier.out    # < 1 s; writes frontier.json
```
Inputs (read-only):
- `research/cost-map/results/i9-floors.json` (headroom floors and bases) and `block-costs.tsv` (m per block);
- `rounds/R1/oracle-price-list/out/all233.jsonl` (exact x1 LZ77 hybrid stats per LAMBDA, all 233 blocks), with
  `copy_ms`, `NS` and `RESUME` imported from `price.py`;
- quoted counts: d_2 and d_SS (R4 CLB and its check), the census order 2,223,511 (CLB), maximal bands 598,260 (R2
  RANKING-1 W3), r and records (prices.md s1).
