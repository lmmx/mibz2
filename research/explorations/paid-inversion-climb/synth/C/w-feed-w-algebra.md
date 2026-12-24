# w-feed-w-algebra: alternative exact inversion algebras priced against the whole route they replace

Climb instance w, task feed-w-algebra. This is the principal feed item "cell algebra, run early", with root RawRuns->Output and prior free; INV1/algebra.md points here. It is an internal inventor worker of `explore--paid-inversion-climb`.

The work is build-free: Python 3 + numpy on the 16 shared captures, nothing compiled. Pins: decoder 10ffe9de12b6 (`/home/user/scratch/pic/base/src`), #3940 head 3e28f5db (holds only), captures per `../../captures/MANIFEST.json`, prices from `synth/tools.py` `T.atlas()` (i9, ten threads) and the corrections in `vocab/prices.md:95-110`.

Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (bar 10.58). No body here has a wall time.

**Status: COMPLETE. Verdict: STOP for the cell.** Each of the five named algebras was built as a concrete exact body and charged against the shipped stages it replaces. None clears the bar:

- The largest charged ceiling is the selective second-level (S-adic) renormalisation, at **7.16 ms x1 (9.26 held-out)**. Every new band is free there, and its realistic saving is -14.6.
- Next come the exit-map factorisation (5.06) and cycle leaders (4.6, already recorded).
- Lyndon/bijective is 0.
- Sorting/batch inversion is -151, and the nibble-radix factorisation -199.
- The "cut m in identifier streaks" lever, run through the same algebras, is at most 4.93 for one level and 1.73 at full depth.

The bound that kills the target is in section 3.

## 0. Inputs, pool, holds

- **Read:**
  - map/stops-a, stops-b and stops-c (sections 4-7 and 12, plus their lessons);
  - map/live.md (sections 0-1.4 and 5.2);
  - map/prices.md, code.md (sections 5-10 and 13), oracles.md;
  - map/theory-structure.md (C1, C6, the laws) and theory-data.md (C1, C3), literature.md;
  - vocab/prices.md (corrections);
  - captures/ (load.py, derive.py), synth/tools.py and types.md;
  - INV1/mtf.md, INV1/induction.md (IND-STOP class bounds), the INV1/bands.md candidates, INV1/wiring.md;
  - W00/seed-seed-dynamics.md;
  - the alphabet-DAG deltas (frontier/deltas/2026-12-23-alphabet-dag-literal-contraction.md, 2026-12-24-alphabet-dag-checked.md);
  - research/lean-bwt NestedRef.lean :238 and :299, TwoStepSelection.lean :117, Inversion.lean :463, BWT.lean :140.
- **Pool:** empty. `synth/RANK.md` and `synth/RANK-w.md` did not exist when this file was written.
- **Holds:** decoder-composition--program-retained-ranks (#3940, head 3e28f5db) owns MTF->Pass 1, ret_start and the run records.
  - Only body A3b replaces Pass 1. It is priced on master. On #3940 head the Pass 1 share it would replace is smaller (retained ranks), so its saving can only fall further.
  - Every other body acts on Links, Tour or Output, after Pass 1 and wiring. Those bounds hold unchanged on #3940 head, whose changes stop at Pass 1.
  - No body builds a second producer of ThinQ, the records or ret_start.

## 1. What any exact inversion of a bzip2 block must keep (the reference)

| invariant | statement | evidence |
|---|---|---|
| one cycle | psi (LF^-1) is a single n-cycle on every captured block: the walk from p visits all n rows once and ends at p | **PROVED** by exhaustive check, 16/16 blocks (`alg_census.py`, `one_cycle_all = true` x1 and dev) |
| any subset tour | the tour of any S containing p is exact | TwoStepSelection.lean:117 `subsetTour_bwt` |
| bytes per tour | for a single cycle, the first-return times over any non-empty T sum to n: every tour spells n bytes, so per-byte floors stay | NestedRef.lean:238 `sum_firstReturnTime_eq_card_of_singleCycle` |
| reference conservation | nested first-return induction can remove level-1 hops, but the level-1 references dereferenced and the level-1 dictionary lookups at emission stay at m | NestedRef.lean:299 `nestedRef_chases_eq_m1` |
| runs translate | LF sends an L-run to consecutive rows | BWT.lean:140 `lf_const_run_translate` |

Shipped prices per retained row (corrected, vocab/prices.md:97-104):

- chase 1.10 ns a hop, already 8-lane MLP: 29.2 ms in total;
- wire_row 0.214, record about 0.22, visit work 0.557;
- a removed visit saves 2.17 realistic, 2.6 optimistic, 1.93 as the one measured value;
- a band costs 8.65 in wiring;
- an Output writer pays per-byte floors of 61.28 (first touch 41.34, CRC 12.75, stores 3.56, RLE1 3.63).

The front pays per symbol and is format-fixed: Huffman 2.03 symbols a lookup, and the MTF cell is a STOP at a ceiling of 8.53.

## 2. The five algebras as exact bodies

Every body is exact: either it is a subset tour (TwoStepSelection.lean:117) or it evaluates the same Psi_S. The question is only price.

The table gives ceilings (floors, optimistic) and realistic savings in ms x1, x1 first and held-out (dev captures scaled to the x1 byte volume) second.

| id | body | signature (root_sig) | replaces | ceiling x1 / held-out | realistic x1 / held-out | binding cost |
|---|---|---|---|---:|---:|---|
| A1 | Lyndon / bijective (BWTS) inversion, one cycle per Lyndon factor | RawRuns->Output | whole route | 0 / 0 | 0 / 0 | bzip2 sends the BWT of rotations, which is one cycle (PROVED, 16/16); BWTS is not transmitted, and converting needs the inversion |
| A2 | cycle leaders (anchor choice for lanes, known-position leaders) | Links->Tour | chase | 4.6 / 4.6 | 0 / 0 | hop count is invariant (NestedRef.lean:238, :299); only the lane drain moves (L271, <= 4.6); p is the only row with a known position |
| A3a | exit-map factorisation Psi_S = X o psi (`ExitLinks`) | Bands+ThinQ->Links (and Links->Tour) | band wiring (wire_band per band, wire_row per non-literal row) | 5.06 / 8.02 | -9.65 / -17.15 | a second dependent lookup per non-literal hop, plus the literal/non-literal type branch, whose Bayes floor is 15.5% (H=8) a hop |
| A3b | nibble-radix factorisation LF = sigma_hi o sigma_lo | Runs->Tour | pass1 + wire + chase (77.0) | -199.3 / -366.6 | same | two 16-ary rank ops a hop (5.2 ns each) against one link load |
| A4 | S-adic / IET renormalisation, level 2: selective labelled-piece elimination on Psi_S (`PsiPieces`) | Links->Links' (post-wiring) | chase hops, records and visit work of removed rows | **7.16 / 9.26** (bands free) | -14.65 / -35.26 | pieces are 86% singletons (1.49 rows a piece); identifying, selecting and deduplicating on the whole piece set eats half the gross 14.3 |
| A5 | sorting-network / batch inversion (ruling-set list ranking, then a radix scatter; Wyllie doubling) | Links->Tour | chase + record (35.0) | -150.9 / -277.7 | same | ruler walks still make all m hops (A2's invariant), plus at least two 4 B radix passes (2.9 ns each); Wyllie is 636 ms |
| A6 | identifier-streak m-cut through the same algebras (one-level DAG pull on hex ascents; full streak contraction) | Links->Links' | chase, records and visit work of the removed identifier visits | 4.93 / 5.92 (one level); 1.73 / 1.17 (full) | negative (constructor records, below) | identifier bytes are uniform hex at the ascent level (0.468; 15/32 = 0.469); one dependent access per removed visit per level; unique LONG words per streak |

### A1. Lyndon / bijective structure

- **Body.** Factor the text into Lyndon words and invert each factor's cycle independently, which is BWTS/eBWT inversion. That needs the BWTS last column, and bzip2 transmits the BWT of the rotations, whose standard permutation is one n-cycle.
- **Measured.** `one_cycle = true` on 16/16 blocks: the Gessel-Reutenauer multiset has one necklace. The transmitted L yields no per-factor cycles, and turning it into BWTS needs the walk itself.
- **Charged.** Saving 0. Any body that first computes a Lyndon factorisation of the output pays that pass in addition.
- **Ceiling 0, realistic 0. STOP (PROVED for the captured blocks; format argument for all bzip2 input except a periodic block, which Wikidata never produces).**

### A2. Cycle structure and leaders

- **Body.** Choose cycle leaders, which are the lane anchors (96 segments a block), to cut the single cycle into lanes, or pick leaders with known output positions so that segment offsets need no tour.
- **Exactness and count.** By NestedRef.lean:238 every tour over S spells n bytes. By :299 the level-1 dereferences stay at m for any nesting, so a leader scheme makes exactly m - 1 hops. The chase already overlaps 8 lanes (rand_hop_mlp_open_l3 4.45 ns against 1.10 achieved).
- **Known-position leaders.** The only row with a known text position is p, so the tour (Tour, 2 B a row) cannot be deleted this way.
- **Ceiling 4.6** (the recorded lane-drain bound L271), **realistic 0. STOP** (recorded).

### A3. Permutation factorisations

**A3a `ExitLinks` (new representation of Links, registered in types.md).**

- **Representation.** Store the raw forward successor psi(x) for every thin row, plus an exit table X for the band domains, so that Psi_S(x) = X(psi(x)), with X the identity on thin rows. Wiring then no longer writes band exits row by row or dispatches bands.
- **Replaced.** wire_band 8.65 x 827,858 + wire_row 0.214 x 4.61M non-literal rows = **8.15 ms x1**, the most it can delete. The exit table is still produced by seal.
- **Costs.** One extra dependent lookup per non-literal hop: 4.61M x 0.67 (L1, the floor) = 3.09.
- **Type branch.** The decision is "is psi(x) a strip row?". Its Bayes-optimal mispredict rate given the previous H visit types along the tour is 17.0% (H=1), 15.5% (H=8) and 12.7% (H=12) on x1, and 23.1%, 21.2% and 18.3% held-out. That is a lower bound for any predictor that only sees that history. At H=8 it costs 15.03 ms x1.
- **Branch-free alternative.** Doing the exit lookup on every hop costs 14.71 ms instead.
- **Ceiling 5.06** (branch free of charge), **realistic -9.65** x1. Held-out: 8.02 and -17.15.
- **Measured wiring.** It is 20.42 ms x1, of which 7.63 is backend stall (9.22 ns a band) from the cold Links tail (vocab/prices.md, 2026-12-24). That does not lift the ceiling: `ExitLinks` still writes one link per thin row into the same tail, so the stall stays.
- The structural pre-filter (vocab/prices.md, calibration) stops this body even before bookkeeping: its net with free bookkeeping is 5.06.
- **STOP.**

**A3b nibble-radix factorisation (sigma_hi o sigma_lo, LSD radix by nibbles).**

- Each factor is a 16-way stable partition, streaming to apply to all rows. Walking the cycle, though, needs both factors per hop: two 16-ary rank ops (rank_wavefront_op 5.2) instead of one link load.
- Cost 2 x 5.2 x 26.57M = 276.3 against the pass1 + wire + chase it replaces (34.53 + 13.31 + 29.2 = 77.0): **-199.3** (held-out -366.6).
- With the measured wiring of 20.42 the replaced cost is 84.2 and the saving -192.2.
- **STOP.**

### A4. S-adic / IET renormalisation: a selective second level on Psi_S

**Representation, `PsiPieces` (registered in types.md).** These are the maximal labelled translation pieces of Psi_S in S-rank (row) order: [a, a+l) with one return word and succ(a+k) = succ(a)+k.

| capture set | pieces | singletons | rows a piece | unlabelled pieces |
|---|---:|---:|---:|---:|
| x1 | 754,591 = 0.672 m | 86.0% | 1.49 | 0.590 m |
| held-out | 0.664 m | 78.9% | 1.51 | |

The map's 233-block count is 14,438,638 = 0.544 m. The 8 x1 captures are identifier-heavy: block 270 alone has 195k pieces for 199k rows.

**Body.** For a selected piece, remove its image rows from S: every source row k absorbs its image row's word, and its link becomes the image row's link. That is one elimination step a piece, and it is exact because S \ (removed) still contains p (TwoStepSelection.lean:117).

**Merged words.** Each merged word (source word, image word) is put into the dictionary once and shared. The puts are charged amortised over every piece in the block that needs the same merged word. That is a lower bound on the puts of any selection.

**Counts, for the charged body (bands free, x1 scaled; held-out in brackets):**

- 1.31M pieces selected [2.96M];
- 8.30M rows removed, 31.2% of m [14.81M, 30.3%];
- amortised puts 196k inline and 9.8k cold [250k and 11.0k];
- 24 merged words crossing 16 B [58].

Benefit per piece = l x 2.6 - 4.5 (elim_step_l2_v6) - puts x 5.55/13.8 - put bytes x 0.095 - LONG crossings x 13.59. The charged costs, in ms x1 (the held-out regime in brackets):

| term | ceiling (floors) | realistic |
|---|---:|---:|
| gross saving, selected pieces (removed visits x 2.6 less steps, puts, LONG) | +14.29 [+23.41] | (2.17 a visit, steps at L3 18.0, bands 8.65) |
| identify pieces: adjacent-link compare over all m rows (bookkeeping rule) | -2.66 [-4.89] | -5.69 (0.214 a row) |
| select profitable pieces, branch-free, over **all** 17.85M pieces (0.15 ns) | -2.68 [-4.87] | selection branch at the minority rate (14%) x 3.65 |
| dedupe probe of each new merged band against the dictionary (1 ns) | -1.80 [-4.40] | included |
| new level-2 bands | 0 (free) [0] | 8.65 each |
| **total** | **7.16 [9.26]** | **-14.65 [-35.26]** |

**Sensitivity.**

| new level-2 band price (ns) | x1 ceiling | held-out ceiling |
|---:|---:|---:|
| 0 | 7.16 | 9.26 |
| 0.72 | 5.94 | 6.34 |
| 3.65 (one mispredict) | 2.52 | -1.01 |
| 8.65 (currency law) | -0.76 | -5.93 |

- **Nested-reference variant.** Level-2 words kept as sequences of level-1 codes, with no puts. Emission keeps m level-1 lookups by NestedRef.lean:299, so only the hop and the record are saved (1.32 ns): ceiling 0.27 (-2.59 held-out), realistic -5.69 (-10.46).
- **Unselective form (C6, every piece).** -57.8 (-98.2).
- **Where it would cross the bar.** The bands-free ceiling reaches 10.58 only if a removed visit is worth at least **3.00 ns** x1 (2.70 held-out), or 3.75 ns (3.65 held-out) with one mispredict a band. The corrected prices are 2.17 / 2.6, and the one direct measurement is 1.93 (theory-data.md:116).
- **Prior records.** theory-structure C6 (all-piece form, <= 0); C1 wide exact towers (8.48 optimistic, -4.2 realistic); L94 return bands (B ~ r); L104 Open^2 (coalescence <= 0.50% of m1, spelling 1.63-3.10x). A4 is the selective general form of C1: any labelled piece rather than exact towers, priced on the captures.
- **Novelty.** Recombination (selective induction on known pieces). The new fact is where its cost binds. The step price (C6's 14.44M x 4.5) is not the binding term. Once pieces are selected, what binds is the whole-set identification, selection and dedupe, 7.1 ms, against a gross saving of 14.3.
- **Verdict.** **STOP** (ceiling below the bar; not refined further; realistic negative, so not kept for composition).

### A5. Sorting-network / batch inversion

- **Ruling-set list ranking.** Choose rulers, walk from each to the next (the walks cover all m rows: A2's invariant, 29.2), assign positions in one sequential pass (0.1 ns a row, 2.66), then scatter (position, code) records by two 11-bit radix passes (17-18-bit positions; radix_pass_4b 2.9 a pass: 154.1). That is 185.95 against the chase + record (35.04) it replaces: **-150.9 x1** (-277.7 held-out).
- **Wyllie doubling.** 18 rounds x m x 1.33 (L2 MLP gather) = 636 ms.
- **Bitonic or odd-even networks.** m log^2 m compare-exchanges, worse again.
- The literature records agree: list ranking at 12.19 VM ns a row against the 1.10 ns hop (map/literature.md).
- **STOP.**

### A6. "Cut m" in identifier streaks, through the same algebras

- **Census** (literal streaks of 33-64 visits, the map's definition). On the x1 captures identifier visits are 47.4% of m (the map's 233-block value is 42.59%), and 36.7% held-out. 89.5% of their bytes are hex (90.3% held-out).
- **Ascents.** In streak order, b_j < b_(j+1) holds for 46.8% of identifier visits on x1 and 46.9% held-out. That matches uniform hex, (1 - 1/16)/2 = 0.469, so no byte order (alphabet-DAG pi) does better than about 47% a level.
- **One level.** This is a DAG pull of each ascent visit into its predecessor, inside or after wiring, so the removed row is still wired and a removal is worth 2.39 ns.
  - It removes 5.90M visits x1 (8.40M held-out).
  - Each removal pays one dependent access at the chase-hop price (1.10), plus a test over all m rows (0.1 ns).
  - Ceiling **4.93** x1 (5.92 held-out); with the access at the L2 MLP floor (1.33), 3.57 (3.98).
  - This comes before encoding: at most three hex digits fit a 14-bit code field, so 4 B links survive.
  - It would reach the bar only at a removed-visit price of 3.56 ns (3.16 held-out).
- **Full depth.** Every streak becomes one visit after 5.8 levels. The terms, in ms x1:

  | term | ms x1 |
  |---|---:|
  | gross, 12.28M removed x 2.39 | +29.30 |
  | accesses | -13.51 |
  | test on all m rows at level 1 | -2.66 |
  | tests at later levels | -1.43 |
  | one cold LONG put per streak (identifiers are unique words) | -5.62 |
  | the head spell moving from inline to LONG | -4.36 |
  | **ceiling** | **1.73** |

  Held-out: 1.17.
- **Prior records.** alphabet-DAG literal contraction (45% of m; measured constructors 1.30-2.32x its 0.872 ns/m ceiling; reopen conditions m cut before Pass 1, gather < 0.35 ns/m, <= 4 B encoding); theory-data C3 (needs a constructor <= 0.34 ns/m).
- **What A6 adds.** A <= 4 B hex-chain code removes reopen condition (3) for the hex sector. Even so, the sector's ceiling is 4.93, because one level removes at most 47% of hex visits and the hops do not disappear: by NestedRef.lean:299 they move to the constructor.
- **STOP.**

## 3. Candidate: the cell STOP (the bound that kills the target)

- **Key.** `alg-five-families-stop`. **Signature.** RawRuns->Output (every body above, each against the shipped stages it replaces). root_sig RawRuns->Output.
- **Mechanism (the bound).** Any exact inversion of a bzip2 block keeps three costs:
  1. one n-cycle (PROVED 16/16), so Lyndon/BWTS parallelism is 0 and any leader scheme makes m - 1 hops (NestedRef.lean:238);
  2. level-1 reference conservation under any renormalisation (NestedRef.lean:299), so a level-2 body saves only the hop, record and visit work of removed rows;
  3. n bytes spelled, CRC'd and first-touched per tour.

  An alternative algebra can therefore save only per-row work above the chase's MLP hop, and per-band dispatch. Each family pays at least one new per-row, per-piece or per-hop term that matches or exceeds what it removes. Leaders and Lyndon remove nothing. The best charged ceiling among all bodies is A4's 7.16 ms x1 (9.26 held-out) with every new band free, below 10.58. The best realistic saving is 0.
- **Exactness.** Every body is exact by TwoStepSelection.lean:117 (subset tours) or because it evaluates the same Psi_S (A3, A5). This is not the reason for the STOP.
- **Counts.**
  - x1 captures: m 1,122,942; pieces 754,591; non-literal visits 194,834; identifier visits 532,502 in 13,545 streaks.
  - Scaled to x1: m 26.57M; pieces 17.85M; non-literal 4.61M.
  - Held-out: m/n 0.233; pieces 0.664 m.
- **Cost items** (best bodies): A4 bookkeeping 7.14 (identify 2.66, select 2.68, dedupe 1.80); A3a type branch 15.03 or branch-free lookups 14.71; A5 sort passes 154.1; A3b rank ops 276.3; A6 accesses 13.51 plus puts 5.62 plus LONG heads 4.36.
- **Ceiling 7.16 ms x1** (max over bodies). **Realistic 0** (A1 and A2; every other body is negative).
- **Uncertainty.**
  - The stage split is stale on chase (42.6 against 29.2 corrected) and on arena and seal; A4 is unaffected because it is priced per row and per piece.
  - The capture sample over-represents identifiers (47.4% against 42.59% of m).
  - Scaling the held-out bands is UNKNOWN (A3a scales the x1 bands by m).
  - The dedupe probe price (1 ns) and the selection price (0.15 ns) are argued floors.
  - The calibration (vocab/prices.md, rule 8) says a single pricer underprices copy and skip bookkeeping by about 2.4x, so these ceilings lean high. With the recommended 1.3x margin, A4's bookkeeping is 9.28 and its ceiling 5.0. The structural pre-filter (free bookkeeping first) stops A3a (5.06) and A6 at one level (7.58) outright.
- **Plausibility 0.03** that any body in this cell clears the bar after a measurement. That would need a removed visit worth at least 3.0 ns, against 1.93 measured.
- **Prior records:**
  - theory-structure C1 and C6;
  - L94, L104, L117, L119/L134/L141/L142 (Phi/r-index), L145, L271, L283;
  - literature list ranking and doubling;
  - alphabet-DAG (D:2026-12-23, D:2026-12-24) and theory-data C3;
  - INV1/induction IND-STOP (fewer steps <= 5.7-7.7);
  - INV1/mtf (STOP 8.53).
- **Novelty.** New representations priced (`ExitLinks`, `PsiPieces`), plus three new facts:
  - the literal/non-literal type sequence has a Bayes mispredict floor of 12.7-15.5% a hop (x1) given 8-12 visits of history;
  - selective renormalisation binds on whole-set identification, selection and dedupe (7.1 ms), not on the step price;
  - identifier bytes are uniform hex at the ascent level (0.468), which caps any byte-order contraction at about 47% a level.
- **Witness.** Section 5.
- **Next action.** None in this cell. What would raise it is an i9 measurement at 0.5.35 of the removed-visit price on the direct route. A4 crosses the bar at >= 3.00 ns (bands free) or >= 3.75 ns (one mispredict a band); A6 crosses at >= 3.56 ns. What would kill it further is that the 1.93 ns measurement (dead-ends.tsv:249) stands.
- **Verdict: stop.**

## 4. What the map's conclusion missed, for this target

For the algebra families the conclusion holds. At corrected prices no alternative inversion algebra clears the bar, and none deletes Syms, Runs, Strips, Arena, Bands or Tour. Each family keeps the m level-1 dereferences, or moves them into a constructor.

This cell adds four refinements:

1. **IET renormalisation binds on whole-set bookkeeping.** C6 bound it by 14.44M pieces x 4.5. Selecting only profitable pieces leaves a gross of 14.3 ms x1. Identifying pieces, selecting them and deduplicating merged words over the whole set then take 7.1 of it.
2. **Factorisations bind on the type branch.** A body that splits literal from non-literal hops pays a type branch whose Bayes floor (15.5% a hop at H=8) costs more than the band wiring it can delete.
3. **Identifier streaks are incompressible at the ascent level.** Their 42-47% of m is uniform hex, so contraction removes at most 47% a level, and the conservation law moves the hops instead of removing them.

4. **These bodies do not move the measured-traffic bound.** The bound is E2 (vocab/prices.md: 4.121 B per output byte, capping any body that leaves B/B unchanged at 8.23 GB/s). By NestedRef.lean:238 none of these bodies changes per-byte output traffic. Only A4's post-wiring cut shrinks an intermediate, the tape:
   - 8.30M visits x 2 B = 0.079 B/B each way, at most 0.16 B/B if the tape round-trips through DRAM;
   - its residency is UNKNOWN here;
   - that is under a quarter of the >= 0.73 B/B a 10 GB/s composition must remove.

   Its value belongs to the scratch-residency feed. It is kept here as a traffic quantity, not converted into CPU ms.

The remaining gap is where the map put it: the front (format-fixed per symbol), construction compute (INV1/induction, INV1/bands) and output memory behaviour (per-byte floors, and the induced scratch traffic of E2).

## 5. Witnesses

1. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/alg_census.py`. Inputs: the 16 captures (`PIC_CAPTURES` default /home/user/scratch/pic/captures, MANIFEST.json); derived arrays as built by captures/derive.py. Writes `scripts/out/alg_census.json` and, outside the repository (3-11 MB a block), `$ALG_SCRATCH/alg_level2_<tag>-b<idx>.npy` (default `/home/user/scratch/pic/alg-feed-w`; per labelled piece: l, distinct merged words, amortised inline puts, amortised cold puts, amortised put bytes, LONG crossings, merged bands). Key outputs:
   - `one_cycle_all = true` (x1 and dev);
   - x1 pieces_lab 754,591 (singletons 648,918), pieces_unlab 663,102, m 1,122,942;
   - nonliteral_visits 194,834;
   - type_mispredict H1/H4/H8/H12 = 0.170/0.164/0.155/0.127 (dev 0.231/0.225/0.212/0.183);
   - ident_visits 532,502, ident_streaks 13,545, ident_hex_bytes 476,598.
2. `python3 research/explorations/paid-inversion-climb/synth/C/scripts/alg_price.py`, after step 1. Writes `scripts/out/alg_price.json` and prints `scripts/out/alg_price.txt`. It uses `T.atlas()` ns_10t prices, `T.N`, `T.STAGE_MS` and the corrected chase 29.2 / 1.10 ns, removed visit 2.6 / 2.17. Key outputs, x1 (held-out in brackets):

   | body | ceiling | realistic |
   |---|---:|---:|
   | A1 | 0 | 0 |
   | A2 | 4.60 | 0 |
   | A3a | 5.06 [8.02] | -9.65 [-17.15] |
   | A3b | -199.26 [-366.62] | same |
   | A4 | 7.16 [9.26] | -14.65 [-35.26] |
   | A5 | -150.90 [-277.65] | same |

   - A4 charged body: gross 14.29, probe 1.80, identify 2.66, select 2.68;
   - A4 by band price: {0: 7.16, 0.72: 5.94, 3.65: 2.52, 8.65: -0.76};
   - A4 visit_price_crossing_ns: {0: 3.0, 3.65: 3.75} [{2.7, 3.65}];
   - A6: ascent fraction 0.468, ceiling_chase_access 4.93, full_streak_ceiling 1.73 (levels 5.8), one_level_crossing_ns 3.56 [3.16].

## 6. Search effort (not decoder CPU, not wall)

`alg_census.py` about 11 s, `alg_price.py` about 1 s; one machine, no build.
