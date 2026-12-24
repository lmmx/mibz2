# R1 ranking 1 of 2 (independent ranker, wave 1)

Status: FINAL (2026-12-24 ~18:45Z). Build-free. Scripts and raw outputs are in rounds/R1/ranking-1/.
RANKING-2 was not read, to keep the two rankings independent. Source pin: master worktree HEAD
e9054fd7e66e464549b8e51e0f4b84daf2a94aef. The candidate files and checks are read as they are on disk.

## Question

- Rank the 13 R1 candidates (rounds/R1/*.md) and their checks (rounds/R1/checks/*.md) by plausible
  whole-call saving, paid construction cost and uncertainty.
- Recompute the decisive arithmetic of at least the top three.
- Choose at most two mechanisms for the narrow native lane, or none, with the evidence that would change
  that.
- List untested premises and distinct wave-2 seeds.

Lens: optimistic but rigorous. Which upside survives full charging?

**Conventions.**
- Figures are ms x1 on par_fused (pf) over the 233 Open blocks.
- Plausible saving is the net whole-call saving: replaced span minus the body, with construction charged.
  It uses the most defensible cited prices and my corrections. A negative value means the mechanism is
  slower than Open.
- Paid construction is the added cost the body pays on top of what it keeps from Open.
- Bars: 8.05 ms pf, 10.58 ms direct.
- **Direct-only margins give no whole-call saving.** Direct Runs->Output replaces 271.57 ms against pf's
  188.90 (map/prices.md s0; BRIEF s2), so a direct-only gain below 82.7 ms leaves pf the faster route.

## Verdict

**Native lane: none.**
- No R1 mechanism's upside survives full charging.
- The four best are all Open-frame complements on the same thin co-travel rows:
  - C-thin via R4's forest DP;
  - literal-streaks skip-wiring;
  - group-motion V5-D;
  - orbit-ruling lazy claims.
- Each sits at 0.3-0.75 of a bar at its best defensible realisation. Each depends on an unmeasured i9
  micro-price, and the owner direction (BRIEF s0) excludes both "another optimisation of the shipped Open
  pipeline" and "dependent on new i9 measurements".
- They are not additive. Literal-streaks and lazy claims overlap on 0.087 m rows, and their union nets
  +4.1 ms even with costs simply added and no interaction penalty.
- The direction-aligned classes have no mechanism that clears the bar at admissible prices. These are the
  full copy parse from runs (oracle-price-list row 1), the jump walk (kempa-lz) and phrase-rank
  constructors. Each is either a priced allowance (a target) or a STOP.

**Three of my recomputations change wave-1 verdicts.**
1. Lazy claims, CONDITIONAL to STOP.
   - The candidate's price.py assumed that 10% of lazily skipped visits are long. The whole-233 measured
     share is 4.65%, which removes 3.5 ms.
   - The whole-233 U/m is 0.2592.
   - The hot-scratch saving at c_t = 0 falls from 13.46 to 9.50 ms. Break-even c_t falls from 0.276 to
     **0.074 ns** per walked visit, against R4 M3's 0.18-0.36.
   - At the candidate's own honest DRAM scratch price the saving is 6.63 ms at c_t = 0, below the bar at
     any c_t.
   - Under the literal pairwise-claim semantics ("row +1 or -1"), the realised skip is 0.634 of the
     strand-sum U, because 94% of U sits in twin groups of width >= 3. The saving is then 4.67 at c_t = 0.
2. kempa-lz's narrow open point (an L2-resident Psi^4 at <= 1.76 ns per step, about 158 ms) is closed by
   the labels. The check's 236 KiB working set counts cuts and destinations only.
   - Every Psi^tau step must emit tau bytes.
   - Wikidata blocks have D4 = 35-39K distinct 4-grams, about 81-92 KiB front-coded (dtau4.jsonl).
   - With labels, the tau = 4 working set is at least 329 KiB, above the i9's 256 KiB L2.
   - The label-free alternative, a bucket rank on the landing row, adds a second dependent L2 access per
     step (2 x 1.33 > 1.76).
   - At tau = 3 the set is about 252 KiB, so it nominally fits. But even at one bare L2-MLP hop per step
     (1.33) the body is 178.7 against 180.85, with zero headroom: free labels, nothing else resident, and an
     output stream through the same L2. At 1.76 it is 208. Not admissible.
3. C-thin is now settled by R4: STOP for predictors. The family's best realisation is the forest DP, at
   6.06 / 4.58 ms (s = 0 / 11) with its topological order free, below the bar. The UB of 8.22-8.65 needs
   four free premises.

## Recomputations (decisive arithmetic)

All rows reproduce: `cd rounds/R1/ranking-1 && python3 -B arith.py` (arith.out).

**Prices** (map/prices.md s3):
- chase 1.433 ns per visit;
- per-visit spell share 0.493 x 60.427 / m = 1.1213;
- long-visit spell 0.267 x 60.427 / 1,707,792 = 9.447;
- honest lazy claim 37.57 ns (2 x 3.91 + 4 x 4.45 + 3 x 3.65 + 1.0; orbit-ruling-sets price.py);
- scratch bytes: n x 0.017 = 3.56 (hot, i9p:4989) or n x 0.0307 = 6.44 (DRAM, i9p:4897).

### 1. orbit-ruling-sets, lazy claims (L = 8)

Independent recount (recount.py, which reuses the candidate's ors.prep read-only; whole 233 blocks in 15 s,
recount233.jsonl). It reproduces the candidate exactly on the shared blocks: block 1 has U 24,616 and
claims 762; block 240 has U 20,732 and claims 702.

| quantity | candidate (13 blocks) | mine (233; fit / held) |
|---|---:|---:|
| U/m | 0.2622 | 0.2592 (0.2460 / 0.2720) |
| claims/m | 0.00736 | 0.00756 |
| long share of U | 0.10 **assumed** | **0.0465** measured (0.0444 / 0.0483) |
| U in groups of width >= 3 (nested) | not counted | 0.944 |
| pairwise-claim realisation (random-greedy MIS on group paths, mis.py) | 1.0 implied | 0.634 |

Saving (ms x1; bar 8.05):

| case | c_t = 0 | 0.179 | 0.359 |
|---|---:|---:|---:|
| S0 candidate (long share 10%) | 13.46 | 9.95 | 6.42 |
| S1 = S0 with measured long share | 9.94 | 6.43 | 2.90 |
| S2 whole 233, measured long share | **9.50** | 5.98 | 2.44 |
| S3 = S2 with pairwise claims | 4.67 | 0.70 | -3.30 |
| S2 with DRAM scratch (the candidate's honest price) | 6.63 | 3.11 | -0.43 |

- L = 4 gives 5.92 and L = 16 gives 8.02 at c_t = 0 hot, so L = 8 is the optimum.
- S2 break-even is c_t = **0.074 ns per walked visit** (19.68M walked visits), against R4 M3's estimate
  of about 7 uops: 0.359 exposed, 0.179 if half hidden.
- The pairwise model is the candidate's literal design: a walker claims its +1 or -1 partner, and claimed
  partners do not walk.
  - In a co-travelling group of g paths arriving in random order, the walked set is the random greedy
    maximal independent set of the path graph.
  - The skipped share of the g-1 strand-sum is 1.0 at g = 2, 0.667 at g = 3-4 and 0.59 at g = 16.
  - A whole-group carrier, as in the candidate's structural variant, realises more. Its member skip is
    min-lambda over the intermediate pairs, so it is still at most the strand-sum, and it needs more
    per-step tracking.
- **Verdict: STOP at honest prices.**
  - The upside (9.50) clears the bar only with hot scratch, c_t <= 0.074 ns and full strand-sum
    realisation, all three together.
  - Plausible central +1.5: realisation about 0.8, c_t 0.179, hot-to-DRAM. The range is -6.2 to +9.5.

### 2. literal-streaks, skip-wiring K = 2, W0 = 2

- **Recount.** My own walk-parity recount on all 233 blocks gives 5,983,653 dead rows against the
  candidate's 5,980,130 (ratio 1.00059; the difference is the 96 lane anchors, which I did not exclude).
  J rows are 9,994,596 (0.376 m). Literal visits are **0.816 of m**.
- **Credit sensitivity per removed row** (chase 1.433 plus a spell reading):

| spell reading | ns/row | saving | net at 10.36 (cited opt.) | net at 4.0 (CA4) | construction allowed |
|---|---:|---:|---:|---:|---:|
| stale stage split 1.121 | 2.554 | 15.28 | +4.92 | +11.28 | 7.23 |
| le16 copy 0.52 (i9p:4975) | 1.953 | 11.68 | +1.32 | +7.68 | 3.63 |
| VM band 0.466 / 0.667 (reject-only) | 1.90 / 2.10 | 11.36 / 12.56 | +1.00 / +2.20 | +7.36 / +8.56 | 3.31 / 4.51 |
| stale split, chase reuse 0.887 | 2.392 | 14.31 | +3.95 | +10.31 | 6.26 |

- **Verdict: STOP at cited prices.** CA4 is unmeasured.
  - The bar needs construction <= 3.3-7.2 ms, depending on a spell credit no one has measured for a
    removed visit, against 10.36 at cited optimistic prices.
  - It passes only at CA4 with spell credit >= about 0.58 ns.
  - Plausible central +3.0, range -15.5 to +11.3. This is the best R1-proposed body at cited prices, and
    it is sub-bar.

### 3. lyndon-cycle-splitting, C-thin

- **Check greedy4** (oracle selection; PC 1.43, copies 9.4 ns):
  - V 3.38 gives 12.02 ms and V 1.65 gives 3.45.
  - V 3.38 carries holes.py's average long-spell share (0.607 ns). At the measured co-travel long share
    (0.0465, item 1), V is about 3.21, giving about 11.2 by linear interpolation. Removing the long share
    entirely (V 2.768) gives about 9.0.
  - Either way, at the unrealised chain-step price PC 1.43.
- **R4 (COMPLETE, cited).**
  - Realised run-only predictors give <= 0 ms: precision <= 4.9%, against the >= 8.2% needed.
  - The forest DP over sealed bands gives 6.06 / 4.58 (s = 0 / 11), with its topological order and D->run
    table free.
  - The merge-join UB of 8.22-8.65 needs four free premises.
- **Verdict: STOP.** Plausible central +4.0, range about 0 to 6.1. The realisation is R4's forest DP,
  Open-frame.

### 4. Composition of 1 and 2 (the optimistic escape for Open-frame complements)

overlap.py on 8 blocks (12 52 65 225 263 289 1 240):
- A (skip-wiring dead) = 0.2185 m;
- B (lazy U, strand-sum) = 0.2410 m;
- A∩B = 0.0871 m (0.40 of A, 0.36 of B);
- the corpus union is about 0.391 m.

Gross 28.45 ms, minus costs simply added (10.36 + claims 7.55 + hot bytes 3.56 + c_t 0.179 x walked), gives
**+4.07 ms**. That is below the bar before any interaction penalty: the carrier's twin counting on
skip-wired links is unsimulated. C-thin targets the same rows, since twin groups are thin runs of width
>= 2. Composition is not an escape.

### 5. Rechecked bounds and allowances

| item | recomputation | result |
|---|---|---|
| oracle-price-list | V = 188.90 - 47.15 = 141.75; A_max = 180.85 - 47.15 = **133.70** = 8.83 ns/run = 22.96 ns/phrase; A_10 = 119.16 - 47.15 = **72.01** = 4.76 ns/run | the check's corrections confirmed; direct A_10 about 2 ms: no 10 GB/s on direct |
| phrase-end-ranks 10 GB/s | 13.07M forced selects x 1.33 = 17.38 vs 28.92 - 17.85 = 11.07 | exclusion holds |
| phrase-end-ranks direct | F1a FULL 94.2 vs 83.32 + 10.58: net -0.3 on direct | no whole-call value (direct is slower) |
| visit-lower-bound | 121.56M visits x (0.9326 + 0.2151) = 139.5 vs 82.87 | holds |
| orbit-ruling translation ceiling | 0.4635 m x 2.554 + 0.667 x 1,707,792 x 9.45 = 42.21 vs 69.74 | holds |
| periodicity Q2 | 0.5391% m x 6.807 = 0.975 vs 8.05 | holds |
| group-motion V5-D | pf +6.83 even with A1 free (bar 8.05); direct +11.21 - 10.58 = +0.63 with A1 <= 0.62 ms (17 ns x 36,642 groups); the census estimate of about 2 ms gives 9.2 < 10.58 | STOP on both routes; direct also has no whole-call value |

## Ranking (all 13)

| # | slug | plausible net (pf) | range | paid construction | uncertainty | lane |
|---:|---|---:|---|---:|---|---|
| 1 | lyndon-cycle-splitting (C-thin, via R4 forest DP) | +4.0 | 0 to +6.1 | ~8-9 (greedy4 costs: seal + chain walk + copies) | medium: R4 realised at the P9.3 event price, topological order free; nested-group mechanics unsettled | no |
| 2 | literal-streaks (skip-wiring K=2 W0=2) | +3.0 | -15.5 to +11.3 | 10.36 (4.0 CA4 to 26.89) | high: price-assignment stop; spell credit 0.47-1.12 ns and pre-pass primitives unmeasured (i9) | no |
| 3 | group-motion-lcp (V5-D, pf) | +2.4 | 0 to +6.8 | 8.39 + A1 (~2, unbuilt) | high: A1 needs leader D-ranks (central obstruction); pf fails even with A1 free | no |
| 4 | orbit-ruling-sets (lazy claims L=8) | +1.5 | -6.2 to +9.5 | ~16 (claims 6-7.6 + scratch 3.6-6.4 + carry 3.5) | high: claim semantics (0.634-1.0 of U), c_t (need <= 0.074 ns) | no |
| 5 | periodicity-cyclic (Q2; Q1 contract) | +0.3 | 0 to +0.98 | 0.001 (Q1) | low: ceiling is exact; Q1 is a mandatory exactness wrapper, not a saving | no (adopt Q1 as contract) |
| 6 | oracle-price-list (full copy parse, row 1) | 0 (no mechanism) | allowance 133.70 pf; gross up to 141.75 if free | <= 133.70 allowed (8.83 ns/run) | target only; conditions: walk-exact on multi-cycle psi, text-order delivery, periodic fallback | no |
| 7 | visit-lower-bound | 0 (bounds) | best in-scope mechanism -46 direct | >= 139.5 (per-run local tours) | low: floors 13.85 pf / 55.19 direct are rigorous; open window: non-tour, non-walk rank constructor <= 9.6 ns/phrase pf | no |
| 8 | cylinder-copies | -4.1 | -4.1 to -0.2 | 102.74 body (vs 98.66) | low | no |
| 9 | compressed-permutation-ops (G2) | -6.3 | -6.3 (pf); direct +5.86 with oracle < 10.58 | 116.31 body | low | no |
| 10 | cut-orbit-copy-lengths | -10 | -44 to +6.1 (pure floor, no lane loss) | 142.8 nominal body | low: price stop with rigorous covering bound P_1 | no |
| 11 | phrase-end-ranks | -28 | -28 pf; -0.3 direct | 94.2 (F1a FULL) | low on pf; the direct exclusion rests on a 26 ms analog table charge | no |
| 12 | sadic-grammar | -29 | -29 (pir) to -465 (psi real, 654 vs 188.90) | 128 body (pir) | low | no |
| 13 | kempa-lz | -48 | -48 (W_16 at 236.6) | 236.6 body | low after the label objection (the L2 point is closed) | no |

## Lane decision and what would change it

**None enters.** Evidence that would change this, by family:
- **Literal-streaks.** An i9-measured J_side pre-pass of at most 3.6 ms (le16 credit) to 7.2 ms (stale
  credit) x1, together with a measured marginal spell credit per removed literal visit. Or a shipped-kernel
  marginal saving of at least 3.08 ns per removed visit. Both are i9 measurements, so outside the owner
  direction; a VM run could only reject.
- **Lazy claims.** All of:
  - a faithful execution-order simulation (12 lanes, 96 anchors, group carriers, orphans) realising at
    least 0.95 of the strand-sum U;
  - c_t <= 0.074 ns;
  - an in-place emission design that removes the n-byte scratch copy.
- **C-thin.** R4's four merge-join premises realised for free. Even then it is about 1 bar with no margin.
- **Direction-aligned (the evidence that matters).** Any one of these, with a build-free count and a cited
  price, would justify a minimal constructor-and-replay harness:
  - a full copy-parse acquisition from runs + primary at <= 8.83 ns/run (<= 4.76 for 10 GB/s), walk-exact
    on multi-cycle psi;
  - a non-tour, non-walk phrase-start rank constructor at <= 9.6 ns/phrase pf;
  - a parse with <= 8.3M forced crossings (0.55 r) at about z phrases;
  - a jump-walk structure that fits 256 KiB including labels and steps in <= 1.76 ns.

## Untested premises

1. **Lazy-claim realisation.** The strand-sum U is an upper bound. My pairwise realisation is 0.634; the
   group-carrier realisation and the orphan rate under the real 12-lane schedule are unsimulated.
   (Measured here: the long share is 4.65%, against price.py's assumed 10%.)
2. **Per-removed-visit spell credit.** The candidates' 1.121 is a stale stage split; le16 gives 0.52 and the
   VM band is 0.466-0.667. It moves every Open-frame complement by up to 0.6 ns per row (3.6 ms at 5.98M
   rows).
3. **Literal-streaks CA4 assignment** (merge at cmp8 0.175, psum-only per-run work, a 1.5 ns allocator).
   None of these is measured for these operations.
4. **Composition interaction** of skip-wired links with twin counting or claim bits. The overlap is
   measured here (A∩B 0.087 m); the interaction is not.
5. **Jump-walk label layout.** Whether a piece layout that co-locates labels with entropy-coded cuts can
   decode in <= 1.76 ns per step. Very unlikely: it needs 2+ dependent accesses.
6. **Forced crossings minimised over parses.** Only the greedy LZ77 parse was measured. The escape needs
   <= 8.3M crossings (a 36% cut).
7. **Oracle-price-list consumer K.** The check gives 47.15, the candidate 34.09; the range is 4-20 ms on
   the settle and T-buffer charges.
8. **Acquisition walk-exactness.** Any acquisition must reproduce the n-step walk output on multi-cycle
   psi, where a crafted CRC makes today's decoder succeed. The cost of certifying a single cycle without a
   walk is unknown.
9. **Coordinate dependence of the piece-count floors** (cut-orbit P_1, compressed-permutation L1). No cheap
   low-piece relabelling of R is known; none has been searched for directly.
10. **Two-coordinate D->I object and elimination-harvested rules** (sadic seeds). R5
    two-coordinate-induction covers the first; the second may be uncovered.
11. **Direct-only claims.** Group-motion, phrase-end-ranks and compressed-permutation report direct
    margins, but direct replaces 271.57 against pf's 188.90. These margins are not whole-call savings
    unless a caller is forced onto direct.

## Wave-2 seeds (distinct, changed premises; avoiding R2-R6 topic names)

1. **Single-cycle certificate from bands.** Derive psi's cycle count, including thick-only cycles, from
   Open's sealed bands or the first-return map on R at O(bands) cost. This turns rule 5's walk-exactness
   condition into a charged contract of about 1 ms for every non-walk route.
   - Changed premise: certify instead of walking.
   - It enables oracle-price-list row 1, which has the campaign's largest allowance (133.7 ms).
2. **Parse with minimum forced crossings.** Choose the parse (not greedy LZ77) to minimise forced
   crossings, using sa/isa as an oracle census first. The threshold is <= 8.3M at <= 1.1 z phrases.
   - Changed premise: the parse is free.
   - Check overlap with R5 parse-vs-ranks before launching.
3. **Label-inclusive jump-walk closure.** A formal statement over all tau: the cuts + destinations + labels
   working set (D_tau-sized), the step count n/tau and decode accesses per step, against the i9's 256 KiB
   L2. It either closes kempa-lz completely or finds a label-implicit layout, since tau-gram labels are
   sorted by row (a monotone bucket structure).
   - Changed premise: labels are charged.
4. **Unified thin-row complement (Open-frame fallback, low priority).**
   - One sequential I-order pre-pass, literal-streaks law (i), emits both J links for literals and co-travel
     claims for width >= 2 groups, sharing streams.
   - Changed premise: shared, not additive, construction.
   - The union is about 0.39 m. It must cut combined costs by more than 4 ms to reach 1 bar, so pursue it
     only if the direction-aligned classes all close.
5. **Literal-visit floor.** 81.6% of Open's visits spell exactly one byte (21.7M literal visits), so Open is
   a byte-at-a-time walk over thin contexts. Bound the dependent work any runs-only route must spend per
   thin-context output byte. Do any of R6's identifier-io-bound and completeness-audit already cover this?
   - Changed premise: count per thin output byte, not per visit.
   - This tells the campaign whether the thin region is compressible work at all.

## Replay (all build-free; numpy; under 1 minute each)

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/ranking-1
python3 -B mis.py > mis.json                                   # pairwise-claim realisation per group width
python3 -B recount.py $(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; f,h=B.split(); print(*f,*h)") > recount233.jsonl
python3 -B overlap.py 12 52 65 225 263 289 1 240 > overlap8.jsonl
python3 -B dtau.py 12 225 289 1 > dtau4.jsonl
python3 -B arith.py > arith.out
```

Inputs, read-only:
- tools/blocks.py captures;
- rounds/R1/orbit-ruling-sets/ors.py and r12.jsonl;
- rounds/R1/literal-streaks/skipwire4_K2_W2_all.jsonl;
- rounds/R1/checks/lyndon-cycle-splitting/greedy4.txt;
- rounds/R4/lyndon-thin-predictor.md;
- rounds/R4/simd-realisation (M3 c_t);
- map/prices.md.
