# R6 completeness-audit: routes outside every closure model, and closures narrower than their claimed scope

Status: **FINAL (2026-12-24)**, R6 inventor "completeness-audit". Build-free (Python 3 + numpy on the captures,
arithmetic). Scripts and raw outputs: `rounds/R6/completeness-audit/` only. sa, lcp, T, isa are ANALYSIS ORACLES
(counting only). Verdict: **CONDITIONAL (scoped)**. No exact route was found that escapes every closure with a priced
saving. One IMPOSSIBILITY is false as stated: R4 F3 "BWT-derived RLSLPs are excluded even with free acquisition". It
used the O(r log(n/r)) upper bound as the grammar's size, and a counted locally consistent RLSLP has 0.863 r rules,
which is 0.228 of that bound. The class therefore reopens as a CONDITIONAL acquisition window of <= 43.84 ms, i.e.
2.90 ns or 14.1 cycles per run. Its natural constructor, recompression on runs, is STOP at cost bound (>= 107.91 ms
realised against 43.84). CDAWG grammars are also STOP at cost bound. Seven more scope holes are listed, each now
covered; three stops-ledger UNTESTED items (4, 6, 8) are priced to STOP.

## Question
Every closure in R1-R5 rests on an enumeration or a model, not a theorem about all algorithms. That covers the R4
feasibility-envelope families F0-F4 and their IMPOSSIBILITY sub-results, the R4 construction-lower-bound model M, the
R2 model RS with A-IND, R1 visit-lower-bound and compressed-permutation-ops, R5's first-visit law and the stops
ledger. Two questions follow:
1. Which exact inversion routes (runs + p -> checked bytes) have a cost NOT bounded by any existing closure?
2. Which closures claim a scope wider than their model?

The classes examined are:
- (a) order-free output;
- (b) non-text-order emission with a late permutation;
- (c) two-sided structures;
- (d) hybrid region decoders;
- (e) algebraic cycle-structure methods;
- (f) the items in map/literature.md s3.

## Mechanism or bound (exact)

### 1. Frame, and the only universal bound
An exact decoder must read the runs, produce every byte, and fix each byte's text position. A position can be fixed
in four ways:
- **(I) adjacency:** traverse psi, or an induced first-return map psi_R (F4, F1).
- **(II) reference:** copy from an already-placed position (F2).
- **(III) derivation:** expand a grammar (F3).
- **(IV) explicit placement:** compute a position per unit, by sorting, scatter or a late permutation.

A fifth case, **(V)**, mixes these by region. (IV) needs positions, which come from ranking an adjacency relation
or from a parse, so it reduces to (I) or (II) plus a placement charge.

This frame is a classification, not a theorem. The only bound that holds for every exact decoder is **D1 = 13.85 ms
pf** (stores + CRC + reads; R4 F0). Every other closure is scoped to a class, and the audit below checks each class's
model against its claim.

### 2. Closure inventory: model against claimed scope

| closure | what the model actually bounds | claimed scope | audit |
|---|---|---|---|
| F0 D1 13.85 | stores + CRC + reads | every exact decoder | holds (the only universal bound) |
| F1 Open's events (104.50 at floors) | Open's event counts at i9 floors | Open's event shape | holds; a constant-factor window (<= 1.1406x floors), not a closure |
| F1 sub-holes | kept stages at stale stage prices | IMPOSSIBILITY for 5 sub-holes | pass1 part rests on the stale 33.41 (self-declared; R3 bottom-up 21.86) |
| F2 enumerated constructors | local-R tours (S_A/S_B), stepping, walks, fixed-power sampling | "every decoder-realisable copy-constructor class" | **H5**: an enumeration; the missing classes (route F, recompression, CDAWG, BMS segment resolution, gap arithmetic, MTF side information) are covered elsewhere, route F only by the P9 realisation |
| F2/C1-C2 z_A rank acquisitions | left-to-right copy decoders (Lean `acquisitions_ge_resumes`) | as stated | holds; grammar and BMS decoders are outside it, covered by F3 (g >= z) and OPL rows 6-7 (BMS: one giant SCC) |
| F3 general (K + 3.155 ns/rule) | g <= 26.96M with free acquisition | as stated | holds |
| **F3 BWT-derived RLSLP** | g := r log2(n/r) = 57.41M (0.2738 n) | "excluded even with free acquisition" (IMPOSSIBILITY) | **H1, false as stated**: an O() upper bound with constant 1 used as the size. A counted locally consistent RLSLP has 0.863 r = 13.07M rules -> 75.32 ms with free acquisition. CONDITIONAL |
| F3 induction-derived | g = steps S >= r - 1 (Cost.lean:350), one rule per loser (SG) | "grammars derived by induction over psi" | **H2**: one rule per loser is a convention. With maximal sharing (g = z) at S = r - 1 and the P9 floor the total is 105.20 (< cap). Closed only by the sharing price (>= one L2 hop per step -> 125.34) or by the measured S = 1.812 r (148.02 at any sharing) |
| F3 on direct | g cap 4.30M < z | every grammar on direct | holds (z <= g) |
| F4 plain traversal | >= 1 table-dependent RANDOM LOAD per byte | "covers every published RLBWT->LZ77 conversion" | **H3**: sort/scan/distribution traversals make no random load (bounded-inversion README: "a requirement for n random row loads would be false") -> outside the model; patched by F4' (s3a). **H4**: Kempa SODA'19 is not a per-byte walk; it is covered by F2's kempa-lz probe exclusion, not by F4 (a mis-attribution, no gap) |
| M (construction lower bound) | binary interval compositions building Open's sealed bands from Open's atoms | as stated, with named escapes | holds; two-sided/meet-in-the-middle constructions are inside M; seal-free simulation decoders are outside M, covered by P9/P10 measurements |
| RS + A-IND (R2) | positional information via walks, retained-set tours, IET induction, Kempa sampling, pair walks | acquisition classes ("an enumeration, not a theorem", U5) | **H5**: missing classes are mapped in s3; recompression on runs, CDAWG and sort-based ranking are now STOP; MTF side information and partial induction are R6 peers |
| R1 T1/T2/L1, R5 first-visit law | rigid quotients; single-seed propagation; translated-copy literals; gap-arithmetic decoders | as stated | hold as stated; class (e) maps here |
| P5 locality duality, P6 identifier floor | argued, not proved | used to close routes 2/3 conditionally | **H7**: still unproved (R6 identifier-io-bound) |
| stops-ledger L, sort-based list ranking | VM evidence (reject-only) | class STOP | **H6**: confirmed at i9 cited prices (an m-item radix pass, 77.05 ms 10T, is 2.0x the chase it replaces, 38.07 pf) |
| stops-ledger UNTESTED 4, 6, 8 | unpriced | open | **H8**: priced here (G3b reach object, recompression as grammar construction, scan versus sort): each STOP at cost bound |

### 3. Coverage map for the requested classes
Each row gives the minimal exact mechanism, the closure it escapes and why, the covering closure or the new bound,
and the charged price (s5 gives the rows).

**(a) Order-free output (sorting, merging, distribution).**
- **a1, n granularity.** Covers FGM external-memory inversion, the bounded-inversion sorting algorithm, and the
  sigma-way merge of per-bucket ascending streams (= R1 route B).
  - It escapes F4's random-load model.
  - New bound **F4'**: any decoder that makes one distribution/scatter pass over n items pays at least n x
    radix_pass_4b = **440.4 (1T) / 608.1 (10T) ms**.
  - A counting-only pass (hist_tiled) is 74.2 ms and places nothing; a row scatter (conjugate_row_4b_l3) is 1,279.2.
  - **STOP at cost bound.** This closes stops-ledger UNTESTED 8 at the cap: the question is time, not I/O, and the
    I/O ledger's 19.29 ms bound is not the binding one.
- **a2, m granularity: sort-based ranking of Open's tour.** Sort-gather and ruling sets.
  - It still needs psi_R, so it pays F1's construction.
  - One m-item pass costs **77.05 ms (10T)** against the chase it replaces, 38.07 pf (24.78 at floors). Two to three
    passes cost 154-231 (literature s2.10: "work >= 2-3 random passes").
  - **STOP (dominated).** This also confirms stops-ledger L at i9 prices (H6).
- **a3, r granularity: ranking run heads by sorting.** It needs psi_H, the first return to the heads. R1 E3 prices
  that construction at **>= 141.3 / 149.1 ms added at floors**. **STOP.**
- **a4, KP ESA 2010 / CCP 2011.** They copy repeats found by walking, so they fall under F4 plus F2's walk class.
  KKP DCC 2012 uses a super-alphabet, which is stops-ledger B's labelled powers (DE:25, STOP). Its Precopy needs
  0.28 n misses x L3 MLP 4.45 = 261.3. **Covered / STOP.**

**(b) Non-text-order emission with a late permutation.**
- **b1, coarse: lanes and anchors.** Open already does this with 12 lanes and 96 anchors. Permuting all bytes costs
  3.56 ms at the hot-cache word_copy_chunk32 price, more at L3 residency. There is no saving left to take.
  **Covered (F1).**
- **b2, by band.** One word load per band, then a scatter to each visit. The cost is chase 38.07 + distributing
  visits by band 77.05 + word scatter at L2 MLP 35.33 = **150.45**, against Open's chase + spell_settle 98.51.
  **STOP (dominated).**
- **b3, by F bucket.** This is a row-level scatter at n x 6.1 = **1,279.2**. **STOP.**
- **b4, by entity / places-first / reverse spans.** Positions need a parse (F2) or a ranking (a2). Stops-ledger I has
  RD #3872 places-first KILLED (1.0755x, i9 ceiling <= 15.8 ms wall) and whole-span reverse emission STOP. **Covered.**

**(c) Two-sided structures (L-side runs and F-side buckets at once).**
- **c1, construction from both ends meeting in the middle.** This means LF towers from J plus forward simulation
  from R. It is inside M, because the junction count d_2 = 1,831,217 does not depend on order or direction. Open
  performs 1.4575x that, so the lever is <= 9.22 ms stale / 4.47 at floors. Open's arena overlay E is already
  two-sided: top pieces are L-components, bottom pieces are F-images. **Covered (M).**
- **c2, bidirectional tours (psi forward, LF backward).** This reduces depth only; every visit still pays F1's
  per-visit floor. **Covered (F1).**
- **c3, pair structures.** Paired returns (Allsup) and packed pair walks (DE:135) are STOPs in the stops ledger.
  - Route F (R1 lockstep walk over H u E) as a pure copy-parse constructor needs 1.000 m interval ops = **1.755
    events/run**, above the envelope's realised budget of 1.61. That is 134.04 ms realised against F2's 85.07.
  - At the chase-hop allowance route F would be 79.58 < 85.07. That allowance is inadmissible by P9/P10, so route F is
    **excluded only by the realisation evidence**, with a 7.5 ms margin (H5).

**(d) Hybrid region decoders (O(1)-per-run router).**
- The routing gain among already-priced decoders at floors is <= 3.33 ms. It comes only from the identifier class
  (Open floor 29.33 against IC 26.00; envelope table B); no cheaper cited decoder exists for the other classes.
- That is below the 8.05 bar, so **STOP at cost bound for routing among cited decoders**.
- New per-class decoders and seams are R6 hybrid-regions' scope.

**(e) Algebraic cycle-structure methods for psi as a product of r translations.** These are all covered.
- Rigid quotients are IMPOSSIBLE (T1) and single-seed propagation needs >= (N-1)/2 ops (T2).
- Cost.lean's equal-step bound S >= r - 1 survives Zorich acceleration, because each batch removes <= 1 piece.
- Conjugation and renumbering are exact but change no piece count (WiringChase.orbitOutput_conj; DE:20 STOP).
- Labelled powers, doubling and move squaring are STOPs in stops-ledger B.
- Discrete log by baby-step giant-step costs about sqrt(N) per query, and all times are needed (T2).
- The S-adic / multidimensional continued-fraction expansion is F3 induction-derived (H2).
- A commutator [psi, tau] of an IET with a translation is again an IET with O(r) pieces whose orbit is a new problem.
  No commutator or cycle-type identity was found that lowers the event count.

**(f) map/literature.md s3 ("not in print").**
- **#1, an o(n) route to text / LZ77 / SA samples / PLCP:** F2's open window, <= 85.07 ms = 5.62 ns/run. No
  constructor exists. **Open (CONDITIONAL).**
- **#2, an RLSLP, lex-parse or BMS sources from runs alone:**
  - RLSLP reopened (H1): A <= 43.84 ms.
  - Recompression on runs: **STOP** (s3.1).
  - CDAWG grammars: **STOP** (s3.2).
  - BMS sources are head SA samples (Lemma P), so they fall under RS.
- **#3, endpoint induction as a grammar:** F3 induction-derived, with the H2 caveat.
- **#4, r/z-parameterised probe lower bounds:** none is universal. R1 visit-lower-bound, L1 and R5's first-visit law
  are class-scoped, and D1 is the only universal floor.

### 3.1 New bound: recompression on runs (stops-ledger UNTESTED 6)
**Mechanism.** Run Jez recompression on the implicit text. The row-space identity behind it:
- L[psi(x)] = F[x], so the pair at text positions (t, t+1) is (L[y], F[y]) at the row y = x_{t+1}.
- A pair-compression round (a in Left, b in Right) therefore removes a union of row intervals of the L-run x F-bucket
  overlay. Block compression a^k removes the k-1 later rows.
- The induced map psi_{k+1} is the first return of psi_k to the kept rows. It is a piecewise translation in
  kept-rank space.
- A piece of psi_k that holds a kept row whose successor leaves must be recomposed. Lazy deletion cannot avoid that.
  **composed_k** counts those pieces; it is a lower bound on the compositions of any constructor that materialises
  psi_{k+1} as pieces.

**Counts (8 fresh blocks).**
- composed pieces summed over all rounds: **1.542 r**;
- pieces of psi_k summed over all rounds: 5.929 r;
- until the induced text is shorter than Open's tour (length 0.833 m after 7-8 rounds): composed 1.092 r, touched
  2.218 r, rules 0.484 r.

For comparison, Open builds psi_R with 0.281 r events (steps + strips + bands), and model M's floor is 0.121 r.

**Price.**
- Full RLSLP: compositions 1.542 r x P9 3.483 = 81.33, plus one scan per piece per round at psum_avx2 0.296 = 26.57.
  The total is **107.91 ms realised, against the 43.84 allowance: STOP**. At the inadmissible one-L2-hop allowance it
  is 57.63, still STOP. Only a scan-free one-hop sliver (31.06) stays under, and P9 forbids it.
- Truncated at length <= m, then toured: compositions 57.58 + scans 18.91 + rule words 3.81 + tour/spell of 0.833 m at
  floors 46.87 + front 11.70 = **138.87 > 119.16: STOP**.

### 3.2 New bound: CDAWG grammars
**Count (8 fresh blocks; maximal repeats of the cyclic text).** These are the left-maximal LCP intervals of the
rotation trie.
- e = Sum of child counts = **1.5914 r = 4.116 z** (per block 1.568-1.615 r);
- maximal repeats = 0.4347 r;
- e >= r, as the literature requires.

**Price, assuming one rule per CDAWG edge (labelled).**
- g = 24.10M x1, consumer 110.11, so A <= **9.05 ms**. That is less than the front floor of 11.70 that any run-reading
  constructor pays.
- With one rule per edge and per node (2.026 r) the consumer alone is 130.88.

**STOP at cost bound**, even with free acquisition beyond reading the runs.

### 3.3 H1 in numbers: the reopened RLSLP window
- **Counted size.** Recompression RLSLP g_rc = **0.8630 r = 2.232 z = 0.0569 n** (minimum of 3 seeds; seed mean
  0.8739 r; per block 0.792-0.918 r). That is 0.228 of r log2(n/r), and 0.485 of F3's general cap of 26.96M.
- **Consumer.** At x1, K + 3.155 g = 34.09 + 41.23 = **75.32 ms**.
- **Allowance.** A = 43.84 ms = **2.896 ns = 14.1 cycles per run** = 3.36 ns per rule.
- **Event budget.** That is 0.83 realised interval events per run, and recompression on runs needs 1.542 per run
  (s3.1).
- **Literature map.** map/literature.md s2.6's sentence "r log2(n/r) = 0.27 n rules ... even free, expansion is not
  cheaper than the chase" is wrong in substance for the same reason: 0.057 n rules against m = 0.127 n visits.

### 3.4 H2 in numbers: induction-derived grammars with rule sharing
The envelope's form is g = S = r - 1 at P9, giving 134.60. With maximal sharing (g_d = z, the least that z <= g
allows), the totals are:

| steps S | total | sharing allowance per step |
|---|---:|---:|
| r - 1 (Cost.lean) | **105.20** | 0.922 ns (one L2 hop per step -> 125.34; the sharing table, >= z_block x 12 B ~ 300 KB, exceeds L1 and L2, so even the L2 price is optimistic) |
| 1.2203 r (A-IND floor) | 116.82 | 0.127 ns |
| 1.812 r (measured right-end) | 148.02 | none, at any sharing |

The IMPOSSIBILITY holds at every cited sharing price. Its stated reason (one rule per loser) is not the operative
one. The operative reasons are the sharing price and the step count of any known induction order.

### 3.5 G3b reach object (stops-ledger UNTESTED 4)
The eventual set V_inf of G3b's deterministic action contains p's orbit. RTF LOG states a unique recurrent component,
so V_inf is the trajectory: 53,739,628 ranks = **2.023 m** visits, in only 526,331 intervals (0.0348 r).

Used as a retained set, its tour and spelling at floors plus the front cost **125.45 > 119.16: STOP at cost bound**.
Its low interval complexity would help only its construction, which this bound does not charge.

### 4. Uncovered routes ranked by plausible saving
1. **An RLSLP constructor from runs at <= 43.84 ms all-in** (H1 window).
   - Saving if one existed: 113.58 - A, which is >= 69.74 iff A <= 43.84.
   - Level-1 rules are visible on runs by a scan (distinct (L, F) overlay classes). Every later level needs the
     psi_k that rounds 1, 2, ... materialise: 1.542 r compositions in all for recompression partitions, 1.26 r of
     them after round 1 (66 ms at P9).
   - No mechanism. Plausible saving **0**.
2. **The existing F2 window** (any parse constructor <= 85.07 / 5.62 ns per run). Unchanged; no new information.
3. **Hybrid routing**: <= 3.33 ms at floors (R6 hybrid-regions).
4. **Rule-sharing induction (H2)**: needs S <= ~1.27 r and sharing at <= 0.13-0.92 ns/step. No mechanism; **0**.
5. **Offset-rule oracles a0/a1**: block-tailored, not decoders; undecided without the arena law (self-declared in R4).

Every other examined route is covered or STOP (s3).

## Exactness
**Laws used.**
- L[psi(x)] = F[x] (blocks.py conventions), so text pairs are row-local (L, F) pairs.
- A pair-compression round removes no two consecutive text positions: a pair second is in Right, and a pair first is
  in Left. The induced map's return time is therefore at most k+1 across a block a^k.
- psi_{k+1} is the first-return map of psi_k to the kept rows. It is order-preserving on each piece in kept-rank
  space, so its piece list is well defined.
- **composed_k** is a lower bound for that constructor class, under a fixed partition rule (best of 4 random bit
  assignments per round; 3 seeds vary g by 2%). Other locally consistent parsings change the constants. They are not
  bounded here, and s4 item 1 says so.

**Small-case checks** (`check_small.py` -> `check.txt`):
- CDAWG counts equal a brute-force cyclic maximal-repeat enumeration on random non-periodic cyclic strings.
- Every recompression grammar expands back to its input, with the same rule count, on 20 random strings.
- On all 8 blocks: suffix-tree edges = intervals + n - 1, and e >= r.

**Model consistency.** H1 and the CDAWG bound use exactly R4 F3's consumer model (copy loop K_class 34.09 + 3.155 ns
per rule, OPL row 12). Only the size changes, from bounded to counted.

**Obligations.**
- Primary row: T is the linear text from x_0 = p (the captures' contract), so grammar sizes are for the output T.
- Periodic blocks: the 8 blocks are non-periodic (max lcp < n). A grammar for u^k adds one run-length rule, and the
  R1 periodicity contract is unchanged.
- RLE1 and CRC are inside K_class's settle (14.66) and inside D1.
- Necessary output bytes are produced by every priced route.

**Counterexamples to claimed scopes.**
- H1: a counted RLSLP with 0.863 r rules against the claimed 3.79 r.
- H3: bounded-inversion's sorting inversion makes no random row loads.
- H2: g_d = z sharing at S = r - 1 gives 105.20 < cap.

## Counts
Blocks are 8 fresh ids: fit 19, 83, 147, 192 and held-out 239, 275, 329, 401. None appears in any earlier replay
command. Totals: n 7,199,905; r 474,526; m 1.743 r; z 0.387 r (n/z 39.2).

| block | r | z | g_rc (r) | g_rc (z) | CDAWG e (r) | maximal repeats (r) |
|---|---:|---:|---:|---:|---:|---:|
| 19 | 50,447 | 19,931 | 0.906 | 2.29 | 1.607 | 0.445 |
| 83 | 60,934 | 23,190 | 0.840 | 2.21 | 1.589 | 0.435 |
| 147 | 51,933 | 20,149 | 0.885 | 2.28 | 1.591 | 0.432 |
| 192 | 59,976 | 22,646 | 0.849 | 2.25 | 1.568 | 0.430 |
| 239 | 51,297 | 20,585 | 0.918 | 2.29 | 1.615 | 0.443 |
| 275 | 84,815 | 31,439 | 0.792 | 2.14 | 1.574 | 0.423 |
| 329 | 51,811 | 20,755 | 0.899 | 2.25 | 1.600 | 0.439 |
| 401 | 63,313 | 24,784 | 0.867 | 2.21 | 1.602 | 0.439 |
| **8 blocks** | 474,526 | 183,479 | **0.863** | **2.232** | **1.591** | 0.435 |

**Recompression on runs** (`rc_pieces.jsonl`, `rc_pieces.summary.txt`). Pieces of psi_k fall about 0.8x per round
(1.00, 0.78, 0.64, 0.53, 0.44 ... r). Composed pieces per round run 0.25-0.31 r in round 1, then 0.17-0.21, 0.15-0.18,
and so on. The sums are in s3.1.

Fit and held-out blocks agree. The fit blocks give g_rc 0.86-0.91 r and e 1.57-1.61 r; the held-out blocks give
0.79-0.92 r and 1.57-1.62 r.

The raw files are `grammar_sizes.jsonl` (per-round recompression trajectory included), `rc_pieces.jsonl`, `price.txt`
and `check.txt`. All are in `rounds/R6/completeness-audit/`.

## Charged budget
All values are x1 ms pf against the cap of 119.16. Prices are from map/prices.md s4 (i9p rows), s3/i9f stage floors,
and catalogue s5. P9 realisation is 17 cycles = 3.483 ns per interval-walk/composition event. Every one-hop
allowance is shown, then re-priced at P9.

| route | charged operations (price, row) | total | verdict |
|---|---|---:|---|
| a1 n-item sort/scan inversion | n x radix_pass_4b 2.1/2.9 (i9p:5111) | 440.4 / 608.1 | STOP |
| a2 sort-ranked tour | m x radix_pass_4b 2.9 vs chase 1.433 (s3) | 77.05 vs 38.07 | STOP (dominated) |
| a3 head ranking | psi_H construction, R1 E3 added at i9 floors | >= 141.3 / 149.1 | STOP |
| a4 KKP Precopy | 0.28 n x rand_hop_mlp_open_l3 4.45 (i9p:4968) | 261.3 | STOP |
| b2 by-band emission | chase 38.07 + m x 2.9 (77.05) + m x mlp_l2 1.33 (i9p:4961, 35.33) | 150.45 vs 98.51 | STOP |
| b3 by-F-bucket scatter | n x conjugate_row_4b_l3 6.1 (i9p:5125) | 1,279.2 | STOP |
| c3 route F constructor | m x {1.433 allowance; P9 3.483} + stitch 1.284 r x 1.433 + floors 13.65 | 79.58 allowance; **134.04 realised** vs F2 85.07 | excluded (P9) |
| d routing among cited decoders | identifier 29.33 -> 26.00 at floors (envelope B) | <= 3.33 saving | STOP (< 8.05 bar) |
| **H1 RLSLP, free acquisition** | K 34.09 + 13.07M x 3.155 (OPL 12) | **75.32**; A <= 43.84 | **CONDITIONAL** |
| H1' recompression on runs (full) | 1.542 r x P9 (81.33) + 5.929 r x psum_avx2 0.296 (cat. s5, 26.57) | 107.91 (57.63 at one L2 hop) vs A 43.84 | STOP |
| H1'' truncated recompression + tour | 1.092 r x P9 (57.58) + 4.219 r x 0.296 (18.91) + 0.484 r x word_copy_le16 0.52 (3.81) + 0.833 m x (0.933 + 1.184) floors (46.87) + front 11.70 | **138.87** | STOP |
| CDAWG grammar (>= 1 rule/edge, labelled) | K + 24.10M x 3.155 | 110.11; A 9.05 < front 11.70 | STOP |
| H2 induction + sharing | K + z x 3.155 + S x P9 + S x sharing (L2 hop 1.33) | 125.34 (S = r-1); 141.39 (1.22 r); 184.51 (1.812 r) | STOP |
| G3b reach object as retained set | 2.023 m x (chase 0.933 + spell 1.184 floors) + front | 125.45 | STOP |

**Conditional allowances (labelled).**
- The one-L2-hop composition price in H1' is optimistic and violates P9.
- One scan per piece per round at psum_avx2 is the cheapest per-run vector price on the sheet. It is a 1T catalogue
  row.
- The CDAWG assumes one rule per edge.
- H2 is priced with maximal sharing (g_d = z).
- G3b treats each eventual rank as a visit.
- All floors are i9 10T floors. They make the STOPs conservative.

## Verdict
**CONDITIONAL (scoped).**
- **No uncovered route with a priced saving.** The examined classes (a)-(f) contain no exact route that escapes every
  closure with a priced saving.
- **STOP at cost bound.** Order-free output (a1-a4), late permutation (b2, b3), routing among cited decoders (d),
  recompression on runs (full and truncated), CDAWG grammars and the G3b reach object.
- **Covered by name.** Sort-based list ranking is confirmed at i9 prices. Two-sided constructions fall under M and
  bidirectional tours under F1. Algebraic methods fall under T1/T2/Cost.lean, stops-ledger B and DE:20.
- **One false IMPOSSIBILITY.** R4 F3 (BWT-derived RLSLP "even with free acquisition") should read: CONDITIONAL.
  - A locally consistent RLSLP of the counted size gives 75.32 ms with free acquisition.
  - Acquisition from runs is allowed <= 43.84 ms all-in: 2.90 ns, 14.1 cycles and < 0.83 realised interval events
    per run.
  - GNP's own grammar was not counted, so the IMPOSSIBILITY's premise, size = r log2(n/r), is unsupported, not
    refuted for that one construction.
  - The same correction applies to map/literature.md s2.6.
- **Other scope holes, each now covered.**
  - H2: induction grammars are excluded by the sharing price and the step count, not by one rule per loser.
  - H3: F4's random-load model omits sort/scan traversal; F4' patches it.
  - H4: Kempa is covered by F2's kempa-lz probe exclusion, not by F4.
  - H5: route F is excluded only by the P9 realisation, with a 7.5 ms margin.
  - H6: stops-ledger L is confirmed at i9 prices.
  - H7: P5/P6 are still argued, not proved.
  - H8: stops-ledger UNTESTED 4, 6 and 8 are now STOP.

**Scope.** 233 Wikidata Open blocks, x1 pf cap 119.16 ms. The grammar sizes are ratios from 8 fresh blocks, with fit
and held-out agreeing. The recompression counts are for recompression partitions only.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/completeness-audit
python3 -B check_small.py > check.txt                                        # brute-force checks (~2 s)
python3 -B grammar_sizes.py 19 83 147 192 239 275 329 401 > grammar_sizes.jsonl   # z, CDAWG e, recompression g (~10 s)
python3 -B rc_pieces.py 19 83 147 192 239 275 329 401 > rc_pieces.jsonl           # psi_k pieces / touched / composed (~3 s)
python3 price.py > price.txt                                                  # every charged number above (< 1 s)
```
- Inputs: `tools/blocks.py` captures, and `map/census-text/ct.py` (lpf, greedy, sparse_table, psv_nsv).
- Ratios are scaled to x1 by r. The z-ratio gives 13.00M rules against 13.07M.
- `rc_pieces.summary.txt` is a per-round convenience view written by an inline snippet. Every sum the verdict uses is
  recomputed by `price.py`. A replay on 2026-12-24 reproduced both jsonl files byte for byte, apart from timings.
- The block ids came from a scan of earlier replay commands, choosing ids no earlier round had used.
