# Check 2 of `chainfold-pairedgap` (1c): exact-chain fold 1a-bf plus the P0 paired-gap layout

Climb b, independent adversarial checker, 2026-12-24. Candidate: section 4.3 of
[b-seed-words-chainfold-nodebuild.md](b-seed-words-chainfold-nodebuild.md) (committed d2ed71a87d). Build-free:
Python 3 + numpy on the 16 shared captures and #4010's exhaustive small suite. Nothing compiled, no capture rebuilt,
no wall time measured. My code is independent of the inventor's `chainfold_place.py` (not imported).

## Verdict: STOP

| x1 ms (bar 10.58) | inventor realistic / ceiling | mine realistic / ceiling | mine, held-out-like dev |
|---|---:|---:|---:|
| 1c on 1a-bf (headline) | 7.32 / 15.68 | **4.18 / 10.64** | 2.61 / 7.65 |
| 1c on 1b | 7.22 / 16.09 | 5.85 / 12.10 | 3.93 / 9.11 |
| free fold (bookkeeping 0), realistic | 10.19 / 10.93 | 9.06 / 9.79 | 7.14 / 7.59 |

- **Reproduced:** yes. Every count reproduces exactly from my own replay, and the inventor's formulas on my counts
  give 5.80 / 12.64 (1a-bf), 7.37 / 15.68 (1c), free 10.21, dev 5.97 / 12.15 (inventor 5.74 / 12.64, 7.32 / 15.68,
  10.19, 5.95 / 12.12; the 0.06 gap is my gshare proxy and the census chain count). The *prices* do not survive.
- **Exactness: CHECKED, not refuted.** 16/16 captures per row, 4,476/4,476 small blocks in four fold modes,
  cycles, the primary cut, LIMIT 1 and 2, the tile directory under total collision, and RLE1. No counterexample.
- **Why STOP.** (a) The realistic saving is below the bar on every base and regime, and so is the free-fold
  realistic bound (9.06 / 9.79 x1): no bookkeeping improvement can rescue it. (b) Every held-out ceiling is below
  the bar (7.65 / 9.11; at most 10.07 with the most optimistic P0 reading). (c) The x1 ceiling of the headline sits
  at the bar (10.64) only if P0's elimination ratio, measured on the pre-BM8 generic kernel, transfers to BM8.
  Without that it is 9.66. (d) The composition has been measured. M1P (M1 fold + P0) ran on the VM at W=4:
  api 0.9740 [0.9109, 1.0647], 6/9 wins, recorded as "slower than P0" (0.9483) (open-strip-chain-precollapse
  README.md:49). The inventor does not cite it.

## 1. Witness

```
cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts
python3 cfpg_check.py     # 4 s: replay A (16 captures) + B (4,476 small blocks); out/cfpg_check.{txt,json}
python3 cfpg_price.py     # repricing; out/cfpg_price.{txt,json}
```

Inputs: captures `/home/user/scratch/pic/captures` via `captures/load.py` (8 x1: b1 b51 b106 b160 b216 b270 b325
b379; 8 dev). Small suite: `synth/tools.py` `T._small()`. Production counters:
`research/cost-map/results/block-costs.tsv`. M1 all-block census and P0/M1P VM diag:
`research/composition-probes/open-strip-chain-precollapse/raw/{census_strip_chain,diag_w1}.txt`. P0 invariant:
`research/composition-probes/paired-gap-endpoint/gaps.py` `trial`. Shipped source pin 10ffe9de12b6
(`/home/user/scratch/pic/base/src`); #3940 head 3e28f5db read with `git show`.

Key output lines:

```
TOTAL x1 ... stock_exact=8 fold_exact=8 prod_ok=8 links=7033 tile_hits=7033 tile_false=0 tile_missed=0
  stock_init=53584 fold_init=35987 stock_steps=84488 fold_steps=69602 stock_eq=26766 fold_eq=14146
  stock_puts=50676 fold_puts=40662 stock_final=26818 fold_final=21841 stock_bands=27235 fold_bands=22291
  stock_lit=13939 fold_lit=8995 nonlit_identical=8 stock_aa_rows=48827 fold_aa_rows=48827 fold_widest=29665
  stock_elim_mb=74606 fold_elim_mb=64354 stock_elim_mg=51384 fold_elim_mg=45198
  fold_b103_mb=9362 fold_b104_mb=8717 fold_b105_mb=6333 stock_b101_mb=4896 stock_b102_mb=6550
  fold_alt106_mb=3146 fold_alt107_mb=5035
TOTAL dev ... stock_exact=8 fold_exact=8 links=5760 ... nonlit_identical=8
SMALL blocks=4476 cycle_strips=1975 cyclic_blocks=1582 raw_ok=4476 del_ok=4476 tile_ok=4476 subset_ok=4476
  (all *_bad=0) tile_false=0 guard_fallback=1582 p0_ok=4395
x1 R (inventor's formulas on my counts): ... 1a-bf NET 5.80 ceiling 12.64; 1c NET 7.37 ceiling 15.68 free 10.21
x1 M 1c NET realistic 4.18  ceiling 10.64  free-fold realistic 9.06; ceiling without P0's elim transfer 9.66;
  with the optimistic M1P-rep P0 ceiling (2.98) 11.94
x1 M 1b fold NET 5.42 ceiling 10.42; 1c/1b NET 5.85 ceiling 12.10 (M1P-rep P0 ceiling 13.40) free-fold 9.79
dev M 1c NET realistic 2.61  ceiling 7.65  free-fold realistic 7.14; M1P-rep 8.61
dev M 1b ... 1c/1b NET 3.93 ceiling 9.11 (M1P-rep P0 ceiling 10.07) free-fold 7.59
```

## 2. Counts (reproduced)

My stock replay ports the shipped classic build (out_scratch_flat.rs:550-627), BM8 elimination (:2060-2172),
assign_bottom and the seal. It equals production on all 8 x1 blocks for 12 counters: init and final nodes, steps,
self-close, equal, puts, put bytes, bands, short, long, bot and top wins. Fold placement is 1a-bf as specified:
image pass first with a validated u16 tile probe, then the domain pass, fixed id tail + 1, chain word tail byte
first, ret_start over every strip.

| 8 x1 captures | stock | fold | inventor |
|---|---:|---:|---|
| absorbed / strips | - | 7,033 / 21,957 (32.03%) | same |
| init nodes | 53,584 | 35,987 | same |
| steps (eq / gt / lt) | 84,488 (26,766 / 35,669 / 22,053) | 69,602 (14,146 / 33,187 / 22,269) | same |
| puts | 50,676 | 40,662 | same |
| final nodes / bands / literal | 26,818 / 27,235 / 13,939 | 21,841 / 22,291 / 8,995 | same |
| short / long bands | 9,609 / 3,687 | unchanged; non-literal bands identical as (k0, k1, dst, word, byte) | same |
| elim mispredicts, bimodal / gshare | 74,606 / 51,384 | 64,354 / 45,198 | 74,645 / 55,308 -> 64,390 / 48,677 |
| build: head walk; survivor-only gap tests | - | 6,333; 8,181 (stock 11,446) | 6,341; 8,163 (11,429) |

All-block x1 counts come from the M1 census (233 blocks): absorbed 272,487; removed nodes 669,031 (gaps 396,544
of 1,047,953), steps 545,245, puts 362,561; removed bands 187,969 by the capture ratio; chains of length >= 2
113,746 (census histogram; the inventor extrapolated 120,843). Dev: absorbed 23.54%, all scaled by bytes.

## 3. Exactness search (CHECKED; no counterexample)

- **Captures, 16/16.** Each row's (k -> dst, word + byte) is compared with an independent reference built from
  `walk`, `thin` and `L` alone (not `S`, `off`, `wlen`). Stock and fold are exact on all 16 blocks.
  - BM8 ends with `left = 0` on every block.
  - ret_start equals the reference on every block, in both arms. The domain pass keeps the producer in place over
    every strip, absorbed ones included, so there is no second producer.
  - The widest node is unchanged (29,665 x1, 27,612 dev), below CERTIFIED_WIDTH 32,768, so the spiral path never
    runs.
  - There are no closed exact cycles, no strips under 17 rows and no tile collisions. The tile directory is filled
    from a garbage-initialised table and finds every link with 0 false hits.
- **RLE1.** Non-literal bands are identical, so the suffix and interior bands of `edited_length` are unchanged.
  - The J(a,1) rows inside flagged aa bands are identical (48,827 x1, 64,062 dev).
  - The fold flags fewer aa bands (1,308 -> 1,091), but more of them are false positives (127 -> 140 x1,
    168 -> 172 dev). These cost extra binary searches and produce no hits.
- **Small suite, 4,476/4,476 in every mode** (via `dsl.split_pieces` and `build_arena_classic_abs`):
  - The suite covers the primary row cut, LIMIT 1 (3,966 blocks) and LIMIT 2 (510), and 751 strips at or below
    LIMIT. 1,582 blocks hold closed exact cycles, 1,975 cycle strips in all, multi-strip cycles included.
  - Modes:
    - raw: every true link, cycles kept unfolded;
    - del: cycles deleted, as in M1;
    - tile: the stale-tolerant u16 directory. With n <= 8 every strip shares tile 0, so the table is in total
      collision: 1,337 of 2,182 links found, 0 false;
    - subset: a random 50% of the links.
  - The fold changes the arena in 198 blocks (raw) and 1,759 (del), and every changed block is exact.
  - 1a-bf's cycle guard (hits == strips reached from heads) falls back on all 1,582 cyclic blocks. Raw cycles are
    exact anyway, and the 16 captures have none.
- **P0 on folded arenas.** The strong per-step invariant of `gaps.py` `trial` (every remote pointer and spelling
  after every change) holds on all 4,395 folded small arenas with at most 7 nodes. This is expected: P0's
  encoding holds for any pair of orders (exhaustive for n <= 6 in gaps.py; 20,908 arrow audits for M1P).
- **Evidence class.** `lf_const_run_translate` (research/lean-bwt/LeanBwt/BWT.lean:140) proves that one strip
  translates. It does not prove the fold at the level of the arena, so the fold is CHECKED, not PROVED.

## 4. Prices

### 4.1 Corrections to the fold (both bases)

1. **Eliminate ceiling at the stale 32.666 (12.24 ns a step).** The corrected stage is 18.2-24.6 ms (prices.md,
   corrections table). The ceiling is therefore 24.6 x the removed step share 20.43% = **5.03**, not 6.67.
   - The realistic figure stays 4.34 at 22.4 (range 3.48-4.78 over 18.2-24.6). Removed steps are 84.8% equal
     steps.
2. **Seal ceiling at 13.0 ns a band** (stage / bands, including per-node and per-row work). M1 measured 6.6 ns a
   removed literal band, and the marginal band price is elim_seal_band 9.3. Ceiling **1.75**, not 2.44.
3. **Wire ceiling at 11.6 ns a band** (M1's VM W=1 -16.4%). The same population, adjacent literal bands, was
   measured on the shipped kernel at 3.5-4.0 ns a removed band (dead-ends.tsv:251). The wire_band price is 8.65.
   Ceiling **1.63**, not 2.18.
4. **Build mispredicts: the 1a-bf model is inconsistent. This is the largest cost correction.**
   - 1a-bf makes the skip a select, but then charges the gap-emission branch only at survivors. That pattern is
     what 1a or 1b gets by skipping or compacting absorbed strips.
   - With a select skip, the loop body runs for every strip. The gap emission (a node and two appends) must then
     be guarded by `survivor && gap > 0` on every strip.
   - Simulated on the 8 x1 captures (my own predictors), that condition costs +0.591 (bimodal) or +0.349 (gshare)
     mispredicts a strip net of stock, not +0.140. I reproduce the inventor's survivor-only model exactly: 8,181
     against 8,163, head walk 6,333 against 6,341.
   - Charged **1.46 realistic / 0.96 floor**, not 0.43 / 0.39.
   - The alternatives cost as much. A branch on the skip is 1a's +2.35 ms. A fully branch-free emission does the
     node work on every strip and erases the arena saving. Compacting first is 1b.
5. **First-touch order (new; the per-worker scratch is a block old, prices.md memory traffic, MEASURED).**
   - The stock creation loop first-touches the strip slots in id order, sequentially. 1a-bf replaces it with
     two things:
     - a 112 KB u16 table (n/16 entries), filled in L order;
     - the survivors' slots, first written scattered in image order by the image pass.
   - Lines per 8 x1 captures: stock 13,405 sequential; fold 11,983 sequential plus 5,265 scattered. Scaled to x1:
     sequential -48,897, scattered +181,044.
   - Line prices:
     - sequential 2.22 ns (W2's arena credit, 1.0 ms over the stock arena's 450,744 lines; synth/INV1/wiring.md);
     - scattered 4.85 ns (wiring's +7.63 ms backend excess over 1.574 M cold Links-tail lines, 3.52 x 0.54 a
       band);
     - floor 0.67 / 2.22.
   - Charged **0.77 / 0.37**. For 1b, survivors are written compactly and sequentially: 0.16 / 0.05, plus
     0.21 / 0.06 for its two 8-byte-a-strip intermediate streams.
   - Net DRAM traffic is about +0.05 B/B of 4.121, so the E2 cap does not move.
6. **Small items not in the inventor's list.**
   - Chain-node writes go to tail + 1, off the sequential stream (L2): 0.15 / 0.06.
   - Invariant I with never-written absorbed slots: node() zeroes the links of every node so that "every link half
     names a node, whatever `a` held before" (out_scratch_flat.rs:1598-1620). Restoring that, or re-proving B5
     for unchanged unsafe elimination, costs 0.10 / 0, or a proof.
   - Cold puts (> 32 B) rise from 4,982 to 5,153 on x1 and from 4,068 to 4,543 on dev, about +0.05 x1 and +0.11
     dev at 13.8 - 5.55 ns. Not added.
   - The census chain count lowers the chain-word cost slightly: 0.63, not 0.67.
7. **Arena saving: possibly overstated, kept.** Each removed node is credited a full gap emission, 4.12 ns. But the
   domain pass still runs the ret_start loops and the gap carry for every original gap and every absorbed strip.
   Only node() and two appends go away. Kept at 2.35 / 2.76 and marked UNKNOWN (down to about 1.7).

### 4.2 Corrections to the P0 increment

- **Strip ordering.** The P0 build ratio (-25.07 of 102.38 VM ms) excludes strip_ord. The arena stage includes
  image order (map/code.md 5.5). The ratio on the arena is 25.07 / 111.44 = 22.5%, not 24.5%.
- **The elimination ratio does not transfer.**
  - P0's -5.03% was measured at 457d32c0, where the default features are `out-scratch-flat` only and only the
    generic `eliminate<SPIRALS>` exists. Master runs `eliminate_narrow_bm8_avx2`, which already removes most of
    that kernel's cost: in situ 0.56-0.75x.
  - No paired-gap BM8 exists. P0 adds "a dependent T then J read" on every B step (paired-gap-endpoint
    README.md:77), and BM8 is chain-bound (L192, L224).
  - Realistic **0**. Ceiling 5.03% x 24.6 x remaining steps 0.796 = 0.98.
- **Overlap by driver.** Each ratio is scaled by the driver it acts on: build by remaining nodes (0.629), seal by
  final nodes (0.814), wire by bands (0.818). The inventor scaled the net by remaining gaps (0.622) and then added
  P0's ceiling in full (3.04), which counts the gaps the fold already removed a second time.
- **P0's measured wire penalty**, +1.38% (115.77 -> 117.37 VM), is charged at -0.15 realistic. The inventor omitted
  it.
- **Result.** P0 on the fold is **0.42 realistic / 1.68 ceiling** x1, against the inventor's 1.57 / 3.04.
- **M1P cross-check** (one rep, disturbed: spell_crc 1631.80 against about 1080). P0's increment on M1 was build
  -28.37, elim -15.32, seal +9.09, wire +8.09 VM ms x4.
  - At stage prices that is 2.50, 1.31, -0.96 and -0.93: 1.92 if elimination transferred, 0.61 if not.
  - The optimistic reading (no shrink, wire ignored, elimination at 24.6) gives 2.98. I report it as the
    upper-bound ceiling only.
- **Other P0 records the inventor did not cite.** #3449's own three-thread rehearsal was adverse: 1098.12 against
  973.19 ms (frontier/deltas/2026-12-18-decoder-composition--paired-gap-endpoint.md). P0 has no i9 verdict and no
  record on the dev regime.

### 4.3 Totals (x1; dev in the summary table)

| item | realistic | ceiling / floor |
|---|---:|---:|
| savings 1a-bf: arena 2.35, elim 4.34, seal 1.24, wire 0.70, RLE1 0 / 0.22 | 8.63 | 11.38 |
| bookkeeping 1a-bf: fill 0.30, probe 0.76, selects 0.30, misp 1.46, hops 0.41, words 0.63, first touch 0.77, chain writes 0.15, invariant I 0.10 | 4.88 | 2.42 |
| fold 1a-bf net | 3.75 | 8.96 |
| P0 increment | 0.42 | 1.68 (2.98 optimistic) |
| **1c on 1a-bf** | **4.18** | **10.64** (9.66 without P0's elimination; 11.94 optimistic) |
| 1c on 1b (arena 3.09 / 3.62; probe 0.98, compaction 0.91, survivor-only misp 0.35, lines 0.16 + 0.21) | 5.85 | 12.10 (13.40 optimistic) |

Dev (held-out regime, captures scaled by bytes):

- **1c on 1a-bf: 2.61 / 7.65.** The fold alone is 1.99 / 5.63. The build mispredicts cost 1.57 / 1.52 ms, since
  gshare does no better on dev.
- **1c on 1b: 3.93 / 9.11.**
- P0 on dev uses x1 ratios (no record). Even with no shrink and P0 at its full stage ratio on dev counts, about
  3.0, the best held-out ceiling is 7.09 + 3.03 = 10.12, below the bar.

On #3940 head 3e28f5db, under the live-hold rule:

- The default features include `front-ranks` (program-ranks, retained-ranks). The Program route therefore builds
  the arena with `retained::rank_nodes_from_edges` (out_scratch_flat/retained.rs:59): one L-order pass, a rotation
  of sequential ids, "six scalar link updates instead of three passes and a random image_order gather". The
  classic loop that 1a-bf fuses into, and that P0's build ratio was measured against, is only the fallback there.
- On #3940, 1c is unpriced by the inventor. The fused image-pass probe has no image pass to live in, and P0's
  build saving (1.39-1.51 here) was taken against the three-pass build that #3940 removes.
- Bound (PRICED, rough): the elimination, seal and wire savings are unchanged, the arena share is smaller and a
  separate probe pass costs at least 0.38-0.53. The ceiling is below the master ceiling, so below the bar.

## 5. STOP matches

- **M1 (frontier/deltas/2026-12-17-open-strip-chain-precollapse.md), decisive stop.** The binding cost was the
  two-pointer discovery pass, +85.28 VM ms against -71.57. The tile directory removes the scan, so 1a-bf does
  address this binding cost.
  - The other costs remain: build mispredicts, first-touch order, and the image pass that must run first.
  - The only measured fold + P0 build (M1P: 159.00 + 9.58 strip_ord against Q's 111.44 VM ms, +51%) shows that
    the composed build was far from free. Its discovery was inline two-pointer, not the tile probe.
- **M1P (README.md:49), "slower than P0".** 1c repeats this composition without removing what made it lose to P0
  alone. Neither the W=4 api nor the W=1 rep shows P0's increment compounding with the fold.
- **L136 (one-sided promises), L168 (descriptor streaming), "stores are not the cost".** P0's elimination lever is
  "updates to the orders" (paired-gap README.md:77-78), a list representation that trades stores for control.
- **L224 / L192, CHAIN.** BM8's critical chain is the next-node address. P0 adds a dependent T -> J read to every
  B step.
- **Not repeated: L246.** The fold removes node writes for absorbed strips, which L246's arena-free producer could
  not.
- **Same family as climb a's c9** (synth/INV1/bands.md C2 `bands-ppl-cf`: fold plus pre-paired literals). There,
  x1 is 4.76 / 11.68 and held-out 2.73 / 8.52. The second component differs (PPL is not P0), so it is not a
  duplicate. The family has the same held-out shortfall.

## 6. Charges the candidate missed (summary)

| missed charge | x1 realistic / floor |
|---|---:|
| build mispredicts under the select skip (4.1.4) | +1.03 / +0.57 |
| first-touch order of the 112 KB table and scattered slots (4.1.5) | +0.77 / +0.37 |
| chain-node writes off-stream; invariant I (4.1.6) | +0.25 / +0.06 |
| stale eliminate, seal and wire ceilings (4.1.1-3) | ceiling -2.88 |
| P0: strip_ord, overlap by driver, no BM8 transfer, wire penalty, no double counting (4.2) | -1.15 / ceiling -1.36 |

No fallback was missed: the cycle guard and narrow width fallbacks never fire on the captures. CRC, first touch of
the output and the chase are unchanged, because the Links are identical.

## 7. Novelty and duplicate

- **Recombination: true.** The parts are M1's exact chain collapse, #3914's tile directory, a pass reorder with
  selects, and #3449/#3629's paired-gap layout. M1P has already measured this composition. There are no new types.
- **duplicate_of: none.** Pool b's b1 (the E2 bound) and b2 (rope-deferred joins) use other mechanisms.

## 8. Plausibility, uncertainty, refinement, next action

- **Plausibility 0.01.** The candidate needs at least 10.58 on x1 *and* held out.
  - The realistic saving is below the bar everywhere, and so is the free-fold realistic bound.
  - The held-out ceilings are 7.65 / 9.11, at most 10.12 with no P0 shrink at all.
- **Uncertainty 0.3.** The open questions are the BM8 price of a removed equal step (18.2-24.6 is derived, not
  measured), P0 on BM8, and the cold-line prices (borrowed from wiring's in-situ excess).
  - None of them moves held out over the bar.
- **Refinement.** Do not refine 1c. The one open lever is P0's paired-gap step inside `eliminate_narrow_bm8_avx2`.
  Without it the x1 ceiling is 9.66 (1a-bf); with it, held out still fails.
  - 1a-bf and 1b stay available as composition inputs only: x1 fold 3.75 / 8.96 and 5.42 / 10.42, dev 1.99 / 5.63
    and 3.31 / 7.09.
- **Next action (kill test).** A tier-L kernel replay (map/harness-kit `kernel_patch.py`) of the folded arena
  through the shipped BM8 on master. If the step time removed is under 7.9 ns a removed step, both bases fall
  further below the bar.
