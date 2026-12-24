# R6 hybrid-regions: run-level routing of BWT regions to the cheapest exact decoder

Status: **FINAL, verdict STOP (scoped)**. R6 inventor "hybrid-regions", 2026-12-24. The work is build-free:
Python 3 + numpy on the captures, plus a core-Lean seam lemma that checks. Scripts and raw outputs are in
`rounds/R6/hybrid-regions/`.

## Question

Every decoder so far applies one mechanism to the whole block. The changed premise here is a router that
needs O(1) per run, from runs alone: the byte class of the run and its neighbours, the width, and the MTF rank
if available. It sends each BWT region to one of the exact decoders that have already been priced:

- D0: Open bands and tour;
- D1: the plain move-structure walk;
- D4: the P8/P10 forward band simulation;
- D3: the literal skip-walk (literal-streaks skip-wiring);
- D2: the direct thin-row tour without bands (literal rows emitted straight from the overlay);
- D5: the identifier-core two-phase design, added for the identifier class.

Seams are paid explicitly. The question has two parts:

1. Does the best assignment save at least 8.05 ms x1 pf after seams?
2. Is it more than identifier-core or literal-streaks under a new name?

## Mechanism or bound (exact)

**Classes.** There is one class per maximal L run. Each is decided from (start, width, byte) and the 256
bucket starts C, so the cost is O(1) per run.

- **T, thick:** width > 16. Open eliminates these rows. If the primary row lies in a thick run, it is split
  out as a retained singleton of class N1.
- **I, identifier:** thin, the L byte in A_id = [0-9a-fA-F$-], and the F byte of the run's first and last
  row also in A_id. This is identifier-core's p1AA_id.
- **N1:** other thin runs of width 1.
- **N2:** other thin runs of width 2-16.

I2 (I whose two L-neighbour runs are both thin and in A_id) is counted for coverage only.

**Decoder per class.** The hybrid keeps one retained set, Open's R with p in R, and one tour. For each row x of
class c, the decoder assigned to c produces the successor slot I(psi_R x) and the word W(x). A seam is a visit
whose successor lies in another class.

**Structural laws found here.** All are exact on 8/8 blocks; the Open replay matches block-costs.tsv on every
field.

- **L1, literal construction is a merge.**
  - Every Open elimination step that joins two empty words (gap-gap) feeds only empty-word final nodes, and
    each creates exactly one: gg steps = literal-only steps = empty final nodes = 14,961.
  - Open's literal bands are exactly the overlay pieces (R-block x J-interval x F-bucket): 15,340.
  - So Open already discovers literal rows by a merge, at one cheap 0+0 step per piece.
- **L2, class-restricted deletion is exact and attributable.** Delete the literal rows of any class set S (7
  subsets) from Open's arena: the domain-gap row and the image-gap I-slot of each. Then eliminate and seal the
  rest, and emit the deleted rows by the overlay law.
  - The full function view (successor slot and word, every retained row) equals Open's sealed table in 56/56
    (block, S) cases.
  - The steps, bands and gap nodes removed equal exactly the steps, bands and gap nodes whose backward-DAG mask
    lies in S's literal bands.
  - For S = all literal rows this is open-prebuild-node-skip R1. It removes exactly the gg steps and the
    literal bands with zero back-splits: steps 88,828 -> 73,867 and bands 26,987 -> 11,647 (`compress.py`).
- **L3, exclusive attribution.** Route the rows of S away from Open and Open still needs every step, band
  and node that also feeds a band of a row outside S.

  | S routed away | steps removable | bands | strips | gap nodes |
  |---|---:|---:|---:|---:|
  | I | 10.6% | 27.2% | 1.6% | 28.7% |
  | N1 ∪ N2 | 78.9% | 55.9% | 81.0% | 43.2% |

  Strip rows crossed by bands of two or more classes are 92.4%.
- **L4, seams cost pieces.**
  - Class boundaries fall inside 41.5% of Open's bands, 51,836 cuts in total.
  - A class-restricted direct decoder emits far more pieces than it removes. For I it emits 19,152 direct
    pieces plus 6,565 back-splits of the Open bands left behind, against 5,936 bands removed. Its discovery
    inputs do not shrink: 19,567 R_I blocks against 18,005 R blocks.
  - Tour seams: 18.0% of visits change thin class. I<->N transitions are 12.6% (113,662, about 3.36M x1).

**Bound.** For every class set S:

> **net(S, decoder) <= removable_S(Open) - cost_S(decoder) - seams_S**

where removable_S(Open) is the exclusive work in L3. The table in Charged budget prices this for every class
subset and every decoder. Only D2, D3 and D5 can be positive for any S, and each one is an existing STOP:

- D2 is open-prebuild-node-skip R1/R1G, a measured STOP;
- D3 is literal-streaks;
- D5 is identifier-core.

Restricting D2 or D3 to a class lowers its removal by more than its cost, because of L4.

## Exactness

- **Seam composition law** (`hybrid-regions/lean/Seams.lean`, checks with lean v4.37.1, core Lean only):
  - `glue_agrees` / `glueW_agrees`: if each routed mechanism agrees with the true first-return map g and word
    map w on the rows routed to it, the glued maps agree with (g, w) on all of S.
  - `iter_eq_on` / `spell_eq_on`: maps that agree on a g-invariant set give the same orbit and the same spelled
    text from any point of it.
  - `hybrid_exact`: the router-glued decoder spells exactly `spell w g n p`.
  - `conj_agrees`: a mechanism in private coordinates, dec ∘ d ∘ enc, is exact whenever dec ∘ enc = id. The
    conversion is the seam's price, not a correctness risk.
- **Class-specific band structures.** A region may tour a finer retained set S' ⊇ S ∩ region (the walk tours
  every row). This reduces to the law above by the tower law: firstReturn_subset_one/two in
  `research/lean-bwt/LeanBwt/FirstReturn.lean`, with words merged by spellTape_merge_two. Renumbering is free
  (orbitOutput_conj), and readout depends only on (m, flip.eval, wordAt) (tourReadout_eq_of_sameFuncView).
- **Direct literal rows.** A literal row z (z ∈ R, psi z ∈ R) occupies one domain-gap unit (row z) and one
  image-gap unit (I-slot I(psi z)) and never lies inside a strip. Its path from D-slot to I-slot is the
  two-step gap path. Deleting both units shrinks one gap on each side, which keeps the interval exchange
  consistent (widths n - |Z_S| on both sides). The induced first return on the rest is unchanged. This was
  checked as the full function-view equality in 56/56 cases (`excl.py`, `compress.py`). Counterexample to
  "free class restriction": the deletion is exact, but it splits the surviving literal bands (back_splits
  6,565-10,809 per subset on 8 blocks).
- **Primary row, periodicity, RLE1 and CRC.**
  - p is always a retained singleton, as in Open. If its run is thick it is classed N1, so p ∈ S, and every
    class decoder starts and ends the tour at p.
  - Periodic blocks follow the R1 Q1 contract: gcd reduction before decoding. Routing is per run and is
    unaffected, and none of the 8 blocks is periodic.
  - The output bytes, and hence the RLE1 seams and the CRC, are identical by `hybrid_exact`. Settle is
    unchanged.
- **Malformed input.** The router reads only run fields already validated by Pass 1.

## Counts

- **Blocks.** Fit 15, 198, 89, 155; held-out 335, 344, 391, 266. All are fresh: none appears in an earlier
  script's id list. n = 7,200,000, m = 899,956 (m/n 0.1250 against 0.1267 x1), r = 515,426. Scale to x1 by
  m: 29.52.
- **Open replay.** It matches block-costs.tsv on m, strips, init and final nodes, steps by kind, bands, short
  and long, on 8/8 blocks.

| class | runs | rows | visits (x1) | literal | inline | long | bytes spelled | streak>=32 visits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| I | 374,349 | 606,514 | 606,514 (17.90M) | 595,918 | 9,402 | 1,194 | 800,981 | 392,359 |
| N1 | 66,521 | 66,521 | 66,521 (1.96M) | 24,574 | 16,232 | 25,715 | 2,785,200 | 759 |
| N2 | 48,612 | 226,921 | 226,921 (6.70M) | 122,621 | 71,872 | 32,428 | 3,613,819 | 7,335 |
| T | 25,944 | 6,300,044 | 0 | 0 | 0 | 0 | 0 | 0 |

**Identifier class and seams.**

- **Coverage.** The I class covers 97.98% of the identifier reference (literal visits in tour streaks
  >= 32, 400,453 = 0.445 m; C233 0.4316). False inclusions are 35.3%, I's literal share is 98.25%, and half
  of I's visits (50.3%) come from width-1 runs.
- **I2.** I2 covers 89.9% with 30.5% false inclusions.
- **Tour seams.** 161,819 visits change thin class (0.180 per visit). I<->N: 113,662. N1<->N2: 48,157.
- **Text-order seams.** Thin<->thick: 313,686.

**Open construction by class** (`excl.py`, backward-DAG masks).

| S routed away | steps | bands | strips | gaps | of which literal-only steps / bands |
|---|---:|---:|---:|---:|---:|
| I | 9,409 (10.6%) | 7,352 (27.2%) | 415 | 10,004 | 5,880 / 5,936 |
| N1 | 7,862 | 2,795 | 581 | 2,474 | 767 / 812 |
| N2 | 16,883 | 5,635 | 2,752 | 4,742 | 1,639 / 1,749 |
| N1 ∪ N2 | 70,056 (78.9%) | 15,086 | 21,020 | 15,057 | 4,743 / 5,045 |
| all | 88,828 | 26,987 | 25,944 | 34,847 | 14,961 / 15,340 |

**Non-literal bands by row-class mask** (I, N1, I+N1, N2, I+N2, N1+N2, all).

| measure | I | N1 | I+N1 | N2 | I+N2 | N1+N2 | all |
|---|---:|---:|---:|---:|---:|---:|---:|
| non-literal bands | 1,416 | 1,983 | 40 | 3,886 | 90 | 4,172 | 60 |
| thick-row sim steps | 20,305 | 67,246 | 112 | 92,733 | 172 | 178,586 | 221 |

Identifier bands are nearly pure. The mixing is N1/N2.

**D2(S) direct, deleting the literal rows of S** (8 blocks; exact in all cases).

| S | steps removed | bands removed | direct pieces | back-splits | R_S blocks | J intervals |
|---|---:|---:|---:|---:|---:|---:|
| I | 5,880 | 5,936 | 19,152 | 6,565 | 19,567 | 16,842 |
| N2 | 1,639 | 1,749 | 14,217 | 8,392 | 26,259 | 16,842 |
| I+N2 | 8,621 | 8,800 | 25,337 | 8,040 | 37,181 | 16,842 |
| all | 14,961 | 15,340 | 15,340 | 0 | 18,005 | 16,842 |

**D3(S) skip-wiring K=2 W0=2** (literal-streaks definitions; the all-class row reproduces skipwire3/4 per
block exactly).

| S | dead rows | j_rows | pre_runs | cand_runs | comp2 |
|---|---:|---:|---:|---:|---:|
| I | 160,473 | 261,345 | 68,155 | 69,515 | 3,826 |
| N2 | 50,888 | 86,425 | 26,958 | 48,612 | 6,030 |
| all | 206,673 | 347,770 | 95,113 | 118,127 | 9,855 |

Raw outputs are `census8.jsonl`, `census8_agg.json`, `agg.out`, `excl8.jsonl`, `compress8.jsonl` and
`price.out`. The scripts are `census.py`, `agg.py`, `excl.py`, `compress.py` and `price.py`. Each takes
under 5 s on 8 blocks.

## Charged budget

All figures are x1 ms pf 10T and positive numbers are savings. The bar is 8.05 (map/prices.md s2).

**Prices.**

- **pf stage prices** (map/prices.md s3, stale or provisional): chase 1.433, wiring 0.338/row, band_ns 3.76,
  elimination 11.00/step, elim_construct 11.69/strip, seal 11.68/band.
- **Literal spell price λ:** 1.121 (s3 split, stale; the VM rejects sizing with it) or 0.48 (word_copy_le16,
  i9p:4975, current).
- **i9 primitives** (map/prices.md s4/s5): pass1_thin_run 0.86 (i9p:5167), psum 0.296, segscan 0.70,
  cmp8 0.175, hop l1/l2/l3 0.67/1.33/4.45 (i9p:4954-4968), put_inline_le16 5.55, wire_row 0.214.
- **Move-structure step:** 3.48 ns at the realised floor (P9 floor2, 17 cycles).
- **Forward band simulation:** P10/P10.2/P10.4 VM decomposition, reject-only.
- **Measured R1G:** open-prebuild-node-skip R1G, reject-only. It is projected onto the i9 by the s6 paired-ratio
  rule:
  - removal: elimination -7.81% (2.29) plus seal -7.04% (0.68), less release (0.14), giving 2.83 ms;
  - discovery: +46.1% of elim_construct, 4.06 ms, which is 3.95 ns per merge item over 1.03M items.
  - These ratios make a literal-only step cost 0.466x an average step, and a literal seal 0.127x an average
    seal.

| decoder on class set S | removal (cited prices) | added cost | best net | realised net |
|---|---|---|---:|---:|
| D1 walk, S = I | chase + wire + exclusive construction 37.59 | 23.65M steps x 3.48 + 11.0M runs x 0.86 + 3.36M seams x L1 0.67 = 93.99 | -56.40 | worse |
| D1 walk, N1/N2 | | walks 82-189M thick rows (F4) | <= -282 | |
| D4 sim, S = I / N2 / N1∪N2 / all (VM) | <= 8.45 / 9.84 / 38.45 / 54.99 | >= 22.88 / 28.73 / 50.86 / 55.10: fixed Mv32+pieces+balance 19.6, literal 6.1, start 15, lookup 6 | -14.4 / -18.9 / -12.4 / -0.1 VM | reject |
| D2 direct, S = all | stale 10.28 (x1 exact; 10.44 by 8-block scaling); R1G-ratio 2.83 | 1.03M merge items x 0.70 = 0.72 | +2.11 (R1G removal); +9.56 at stale | -1.23 (R1G merge) |
| D2 direct, S = I | R1G 1.11 | 1.07M items + 607K seam pieces x 3.76 | -1.93 | -5.42 |
| D3 skip, S = all, λ 1.121 / 0.48 | 5.98M dead x 2.554 / 1.913 | literal-streaks Q2 items 10.37 | +4.90 / +1.07 | -9.03 / -12.87 |
| D3 skip, S = I, λ 1.121 / 0.48 | 4.64M dead | 2.08M candidates; class test cmp8 per candidate | +4.82 / +1.85 | -4.39 / -7.36 |
| D5 identifier-core (R2), λ 1.121 / 0.48 | R2 line items | R2 line items, stitches included | +18.96 / +6.42 (opt) | +2.17 / -9.59 (meas) |

Notes on the table:

- The D2 stale removal is 447K gg steps x 11.00 plus 459K literal bands x 11.68.
- The D3 realised merge is the R1G merge price, 3.95 ns per item over 4.29M candidates and strips.

**Conditional allowances (labelled).**

| id | allowance | evidence |
|---|---|---|
| C1 | D5's opt column: A1 LRU hop model, A2 branch-free refill/select at 0.10 ns/hop over 26.57M hops | A2 has no catalogue row. Identifier-core's own estimate is ~5 uops/hop, about 0.256 ns at 4 uops/cycle, which gives D5 = +2.27. |
| C2 | The overlay or candidate merge at segscan 0.70 ns/item | The realisation evidence is R1G's measured discovery, about 3.95 ns/item projected, and P10.2's 15-20 ns per data-dependent control event on the VM. |
| C3 | D2's removal at the R1G paired ratio, 2.83 | A V6 elimination reprice would lower it. |
| C4 | Stale stage prices for removed Open work | These rank ideas and do not size savings (s3). |

The P9/P10 realisation rule is applied in four places:

- the walk at 3.48 ns, not a 1.33 hop;
- the simulation at the measured 6/15/6.1 ns, not stores;
- D5's refill at control prices (its meas column);
- merges at R1G's measured realisation.

**Assignment.** Every class picks a tour decoder: Open, D3, D1, or D5 for I only. D2 may additionally take any
subset of the remaining literal rows. T stays Open (F4, P10), and D4 is screened out. That gives 175
combinations (`price.py`).

| scenario | best assignment | net |
|---|---|---:|
| realised: λ 0.48, D5 meas, D2/D3 at the R1G merge | all Open | **0.00** |
| realisation on D2/D3 only (D5 opt) | I -> D5 | +6.42 |
| realisation on D5 only (merge at segscan) | I -> D3, plus D2 on all literal rows | +3.96 |
| paper-current: λ 0.48, D5 opt, merge 0.70 (C1 + C2 + C3) | I -> D5, plus D2 on all literal rows | +8.53 |
| stale split λ 1.121 with stale removal (C4; sizing rejected) | I -> D5, plus D2 on all literal rows | +28.68 |

The single corner above the bar is **identifier-core D2 (opt) + class-free R1G-type literal construction
removal**, at +8.53.

- It is not a routing effect: D2 is class-free, and restricting it to a class makes it negative (L4). The
  corner is the sum of two STOPped mechanisms on disjoint stages.
- It clears only if both of these hold:
  - the overlay merge costs <= 1.17 ns/item, against 3.95 realised;
  - D5's branch-free refill costs <= 0.118 ns/hop, below A2's own 5-uop count (0.256).
- At A2's own count the corner is +4.38.
- There are no extra seams (D5's stitches are already in R2's line items).

**Hole view.** Runs->Output replaced 188.90 against a budget of 180.85. The realised body is 188.90, and the
10 GB/s cap of 119.16 is missed by 69.74 ms in every scenario.

## Verdict

**STOP** for run-level hybrid routing, under the prices this document uses.

**Scope.**

- 4 run classes (byte class of the run and its F-ends, neighbours, width) on 8 fresh fit and held-out blocks.
- Routing among Open, the move-structure walk, the forward band simulation, literal skip-wiring, direct literal
  rows and identifier-core.
- Seams are charged.

**Results.**

- With the P9/P10 realisation rule applied, the best assignment saves 0.00 ms: every alternative is negative
  for every class subset.
- With D5's unrealised opt column kept, it saves at most 6.42 ms.
- The only on-paper clearance is +8.53 ms, the conditional corner C1 + C2 + C3:
  - it needs two allowances, each contradicted by a measurement: identifier-core's meas column (-9.59), and
    R1G's measured merge (about 3.95 ns/item projected);
  - it is not a routing effect, so the task's reduction clause applies. Once the class-free D2 is set aside, the
    best routed assignment is identifier-core (I -> D5) or literal-streaks (I -> D3), with no new premise.

**Why routing cannot pay** (laws L1-L4):

- **Literal rows.** Open already discovers literal rows by a merge, at one cheap 0+0 step per overlay piece
  (L1). The literal-only work is only about 7% of elimination + seal when realised.
- **Identifier rows.** These are the class worth routing, yet only 10.6% of steps, 27.2% of bands and 1.6%
  of strips are exclusive to them. The thick work they share with N1/N2 stays in Open (L3).
- **Seams.** Class boundaries cut 41.5% of bands. A class-restricted literal decoder therefore emits about 3x
  more pieces than it removes, without shrinking its discovery merge (L4).
- **Simulation.** The forward simulation's fixed costs (Mv32, pieces, balancing, 19.6-24.2 ms VM) are
  class-independent, so any proper subset scores below the all-class ~1-bar break-even.
- **Walk.** The walk loses on every class.

**Reopen** only if both of these are measured natively:

- a branch-free gap-overlay merge at <= 1.17 ns/item;
- identifier-core's refill at <= 0.12 ns/hop.

The first is the cheaper test. It also decides open-prebuild-node-skip's R1G rescue and the literal-streaks
merge item, which is priced at 0.70 there and realised at 3.95.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/hybrid-regions
python3 census.py 15 198 89 155 335 344 391 266 > census8.jsonl    # ~2 s: classes, seams, Open replay, skip subsets
python3 agg.py census8.jsonl > agg.out                             # writes census8_agg.json
python3 compress.py 15 198 89 155 335 344 391 266 > compress8.jsonl  # ~1 s: literal deletion = R1, FuncView exact
python3 excl.py 15 198 89 155 335 344 391 266 > excl8.jsonl        # ~4 s: masks, D2(S) for 7 subsets, exact
python3 price.py > price.out                                       # cost table + 175-way assignment
cd lean && ~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean Seams.lean   # seam composition law
```
