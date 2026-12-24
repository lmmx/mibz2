# C/b seed-words-chainfold-nodebuild: the exact-chain strip fold in four placements

Inventor worker of `explore--paid-inversion-climb` (climb instance b), seed pick 1 of
[../W00/seed-seed-words.md](../W00/seed-seed-words.md). Build-free: Python 3 + numpy on the shared captures
only; no compile, no corpus rebuild. Pins: decoder origin/master `10ffe9de12b6`
(`/home/user/scratch/pic/base/src`), #3940 head `3e28f5db`, captures per
[../../captures/MANIFEST.json](../../captures/MANIFEST.json). Units: x1 CPU ms over the 233 Open blocks,
route `10t_direct`, release 0.5.35; bar 10.58.

**Status: complete.** Verdict in section 5. Short form: the fold is exact and positive, but no placement
clears the bar. Even with every bookkeeping term free, the fold alone saves at most 9.36 ms x1 at
realistic prices (gross, 1b), and 6.95 in the dev regime. The best placement found is a branch-free
fused node build (1a-bf), at **5.74 realistic / 12.64 ceiling x1** and 4.06 / 9.08 dev. With P0 it reaches
7.32 / 15.68 (1c). Every ceiling above the bar depends on the stale eliminate stage price (12.24 ns a step).
Keep the fold for composition only.

Evidence classes: **PROVED** (Lean file:line, exhaustive check), **PRICED** (counts × cited prices,
derivation in `scripts/price_chainfold.py`), **UNKNOWN**. No new body has a wall time.

## 0. Target, budget, holds

- **Roots.**
  - Main root: `Strips+ThinQ -> Links`, budget 55.98 ms x1. It replaces arena 9.819, eliminate 32.666,
    seal 10.766 and wire 13.312, which total 66.563.
  - Narrower root: `Strips -> Bands`, budget 42.67. It replaces 53.251.
  - The fold changes no Links value. Every retained row keeps its (k, d, word) (section 2), so chase,
    spell and CRC are untouched.
- **Live holds.** There are none on arena, eliminate, seal or wire (map/live.md section 0.2). Two facts
  bear on `ret_start`, which #3940 holds:
  - **On master** the shipped node build fills `rle_meta.ret_start` inside its domain pass
    (out_scratch_flat.rs:559-604, `collect_meta`).
    - 1a and 1a-bf keep that loop where it is: the domain pass still visits every strip in original
      coordinates.
    - 1b would move the same loop into its compaction pass. That relocates the producer; it does not
      add a second one.
  - **On #3940 head 3e28f5db** the direct route builds the arena with
    `retained::rank_nodes_from_edges` (out_scratch_flat/retained.rs:59), and its `Starts` produces
    `ret_start` (diff out_scratch_flat.rs:538-543). The stock build never runs there. Placing the fold
    on that head therefore means editing `rank_nodes_from_edges`. That is priced in section 4.5 and
    builds no second producer.
- **Owner card.** The unheld card `hot-loop-chain-induction-setup` (#3922) owns this code: strip setup,
  gap nodes, bands and bottoms in out_scratch_flat.rs. A native lane must name it.

## 1. Prior records that bind

| record | what it found | binding cost | what this file changes |
|---|---|---|---|
| M1 precollapse (frontier/deltas/2026-12-17-open-strip-chain-precollapse.md; research/composition-probes/open-strip-chain-precollapse/README.md:13-19,65-67) | exact on 233 blocks: 272,487 / 755,021 strips absorbed (36.09%); nodes -37.1%, steps -20.4%, puts -22.0%. W=1 x4 VM: elim -40.6, seal -11.7, wire -19.0 ms, build flat. W=4 api 0.9967 neutral, STOP | discovery +85.28 VM ms x4 (two-pointer scan, about 28 ns VM a strip); "dead strips still branch" in the build | tile directory instead of the scan (no merge branch); skips as selects (1a-bf), so +0.14 build mispredicts a strip instead of +0.758 |
| open-prebuild-node-skip (2026-12-17) | excising E0 and pure strips removes 32.7-37.8% of nodes, yet slows the call; R1G gap-only fused two-pointer merge +43.9 VM ms x4 | unpredictable merge branches and interleaved loads | no merge at all |
| tile-chain-zip #3914 (head 0e2c27d2) | a tile directory on from>>4 reproduces the 272,487 joins and 545,245 fewer steps | even free acquisition misses the frozen 3% overlap-adjusted #3772 gate; at zero overlap all added work must fit 1.706 ns a strip; seal and wire not credited | seal and wire credited (1.24 + 0.70 realistic); still sub-bar |
| theory-structure C3 | STOP below the bar even free, at 4.2 ms | undercounted steps | the free-fold gross is 8.62-9.36 realistic: C3 is low, but its verdict holds |
| INV1/bands.md C2 `bands-ppl-cf` (recombination PPL + fold) | x1 realistic 4.76 / ceiling 11.68; fold alone 4.22 / 9.96; removed bands are all literal (-18.2%) | merged walk K1 2.27, chain words 0.60 | not duplicated: this file prices the fold's placements, not PPL |
| P0 #3449/#3629 paired gap, hoisted v | VM W=1 induction -28.7 ms x4 (build -25.1, elim -13.2, seal +9.5); W=4 api 0.9483, caveated | no i9 verdict (unrunnable at its pin, 2026-12-18 delta) | used only in 1c, labelled recombination |
| dead-ends.tsv:251 psi-closure-decay | literal-band coalescing in wire is 3.5-4.0 ns a removed band, measured | wire share small | used as the realistic wire price |

## 2. Counts (exact replay; exhaustive check)

The independent replay is `scripts/chainfold_place.py`. It runs node build, BM8 right-end elimination
(out_scratch_flat.rs:2060, with kinds and `put` classes) and seal, stock and folded.

- **Stock check.** The stock replay equals production (research/cost-map/results/block-costs.tsv) on
  8/8 x1 blocks for all 12 counters: init/final nodes, steps, sc/bw/tw/eq, puts, put bytes, bands,
  short and long.
- **Exactness.** Stock and folded bands reproduce the tour reference per retained row (k, d, word) on
  16/16 blocks. **PROVED** (exhaustive on the captures).

| 8 blocks each | x1 stock | x1 fold | change | dev stock | dev fold | change |
|---|---:|---:|---:|---:|---:|---:|
| strips / absorbed | 21,957 | 7,033 absorbed | 32.03% | 24,469 | 5,760 absorbed | 23.54% |
| chains >= 2 (longest) | | 3,119 (41) | | | 2,874 | |
| init nodes | 53,584 | 35,987 | -32.84% | 65,321 | 49,210 | -24.66% |
| domain / image gaps | 16,638 / 14,989 | 11,437 / 9,626 | | 21,759 / 19,093 | 16,609 / 13,892 | |
| steps | 84,488 | 69,602 | -17.62% | 110,758 | 97,310 | -12.14% |
| eq / tw / bw | 26,766 / 35,669 / 22,053 | 14,146 / 33,187 / 22,269 | | 24,480 / 52,034 / 34,244 | 13,369 / 49,692 / 34,249 | |
| puts (bytes) | 50,676 (948,218) | 40,662 (920,855) | -19.76% | 59,636 (905,840) | 50,940 (864,329) | -14.58% |
| final nodes | 26,818 | 21,841 | -18.56% | 40,841 | 35,841 | -12.24% |
| bands (literal) | 27,235 (13,939) | 22,291 (8,995) | -18.15% | 41,440 (18,085) | 36,460 (13,105) | -12.02% |
| short / long bands | 9,609 / 3,687 | unchanged | 0 | 18,695 / 4,660 | unchanged | 0 |
| elim mispredicts, bimodal / gshare proxy | 74,645 / 55,308 | 64,390 / 48,677 | -13.7% / -12.0% | 101,682 / 68,450 | 88,076 / 61,585 | |
| build mispredicts, bimodal, branchy fold | 11,429 | 28,078 | +0.758 a strip | 8,376 | 24,428 | +0.656 a strip |
| of which: skip sites 101 / 103, head walk 105 | | 6,808 / 6,766 / 6,341 | | | 6,222 / 5,721 / 5,370 | |
| gap sites 102 + 104 | 11,429 | 8,163 | -0.149 a strip | 8,376 | 7,115 | |

**Kill test of the seed.**

1. *Removed node emissions.*
   - x1 captures: -32.84%. The captures under-represent the absorbed rate (32.0% against 36.09%).
   - All-block record: -37.1% (669,031 = 272,487 strip nodes + 194,533 domain gaps + 202,011 image gaps).
   - Dev: -24.66%. The held-out-like regime folds about two-thirds as much.
2. *Does the BM8 eliminate keep its per-step saving?* Partly.
   - 85% of the removed steps are `equal` steps (-12,620 of -14,886).
   - Their puts are 1.12x the average step's share, but tiny: 2.73 B against 18.7 B. The inline 32 B
     AVX2 put costs the same per put whatever its bytes, so those puts still cost.
   - Their mispredicts are 0.68x (gshare) to 0.78x (bimodal) of the average step's.
   - The component model therefore credits a removed step at 0.95x an average step. M1's one
     measurement (pre-BM8) credits 0.76x.
   - **PRICED** 0.76-0.95x. **UNKNOWN** until a kernel replay of BM8 on folded strips.

Predictor proxies (gshare with 2^14 counters, per-site bimodal) are used only as ratios. Bimodal sits at
the base rate on uncorrelated outcomes (site 101: 31.0% against p = 0.32), so it serves as realistic and
floor. Gshare is the pessimistic arm (+1.29 ms for 1a). Callgrind's FlatSliceElim on b1 shows 9,718
simulated mispredicts; the proxy shows 9,141 bimodal and 7,487 gshare.

**Exhaustive information check.** `scripts/fold_possible.py` runs on 4,476 small blocks with 6,195 strips,
207 absorbed, 1,975 strips in closed exact cycles and a longest chain of 3:
- `T.possible(["FoldedStrips"], ["Bands"]) = True` and `(["FoldedStrips"], ["Induced"]) = True`;
- the lossy controls, word replaced by its length and word replaced by its head byte, both give False.
- **PROVED.**

Closed cycles never occur on the 16 captures. On small periodic blocks, however, they are a third of all
strips. A fold that dropped every strip with a predecessor would therefore be wrong on valid input. The
cycle guard below is mandatory.

**Law.** Strips are constant runs of L, so LF acts on each by a single translation:
`lf_const_run_translate`, research/lean-bwt/LeanBwt/BWT.lean:140. An exact link y -> x is therefore a
unary node of the run graph, and dropping x while y carries the two-byte word loses nothing.

## 3. Prices (vocab/prices.md and corrections; derivations in `scripts/price_chainfold.py`)

| item | realistic | ceiling / floor | source |
|---|---|---|---|
| node emission (create + 2 appends) | 4.12 ns a removed node, x 0.854 (stock build mispredict share 14.6% removed) | 4.12; 7.29 per absorbed strip when its loop work goes too (1b) | INV1 split of arena 9.819 by Ir (115 / 65) |
| eliminate step | puts 5.55 ns each + link work 2.16 ns a step + removed mispredicts x 3.65 | 12.24 ns a step (stage 32.666, 0.5.33-era, stale) | put_inline_le16; BM8-era eliminate 22.4 ms derived (21.6-23.2, UNKNOWN; 28.9 if 10.83 ns a step) |
| seal literal band | 6.6 ns (M1: seal -11.5% for -22.7% bands) | 13.0 ns (stage / bands) | stage price; M1 W=1 ratio |
| wire literal band | 3.75 ns (measured 3.5-4.0) | M1 W=1 wire -16.4% of 13.312 = 2.18 ms (above 8.65 x bands = 1.63) | dead-ends.tsv:251; wire_band 8.65 |
| branch miss | 3.65 ns | | branch_miss |
| dependent hop, L1 | 1.5 ns realistic | 1.024 ns | rand_hop_l1_32k (per-block succ array, about 13 KB) |
| tile fill / probe / select | 0.40 / 1.0 / 0.40 ns a strip | 0.20 / 0.5 / 0.20 | about 3 / 10 / 6 Ir at IPC about 3, 5.3 GHz, L1/L2 working set (estimate) |
| chain word | one tape append (5.55 ns) a chain >= 2 | byte stores 0.095 ns a byte + 0.3 ns a handle | put_inline_le16, put_byte |

**x1 counts.**
- Taken from the all-block record: absorbed 272,487; removed nodes 669,031; steps 545,245; puts 362,561.
- Derived from capture ratios:
  - removed bands, 187,969 (22.7% of 827,858), via removed final nodes = removed init - removed eq;
  - chains >= 2, 120,843;
  - removed elimination mispredicts, 309,251.

**Dev counts.** The 8 dev captures, scaled by bytes to 209,697,662 B (x29.13).

## 4. Candidates

All placements share one body:

- **Identification.** A u16 `StripTileDir`. Strips are runs of more than 16 rows, so at most one domain
  start falls in a 16-row tile.
  - Fill: `tile[from_i >> 4] = i`.
  - Probe: c = `tile[to_y >> 4]`; it is a hit iff `c < ns && from_c == to_y && w_c == w_y`.
  - The table is stale-tolerant because every probe is validated, so it is never cleared: 112 KiB for
    a 900k block, L2-resident.
- **Fold.** A hit marks x absorbed and y -> x as succ. A head is a strip with no predecessor.
  - Walking succ from the head reaches the tail.
  - The chain becomes one node of width w, with domain = the head's domain and image = the tail's image.
  - Its word is the chain's bytes, tail byte first, as one tape append.
- **Gaps and interior.** Domain gaps merge across absorbed strips, and image gaps across images that are
  absorbed strips. The interior width becomes n minus the absorbed widths; it is the eliminate's
  starting `left`.
- **Cycle guard.** Per block, compare hits with the strips reached from heads. If they differ, the block
  holds a closed cycle: rebuild it with the stock build.
- **What stays as shipped.** Elimination, seal and wire are unchanged. Links are identical.
  - Bands become a coarser partition of the same literal rows.
  - `rle_meta.raw_mass` is partition-invariant.
  - `aa_bands` gets fewer, merged literal entries. Its consumer (`interval_rle.rs:498-516`, binary search
    on monotone y_last, then per-row `emit_band_range_hits`) reads per row, so it should be invariant.
    **UNKNOWN until checked** (section 6).

### 4.1 `chainfold-nodebuild` (1a): fused into the node build

- **Signature.** `Strips + image_order -> Arena`, with the stock list structure up to node ids.
  - Fixed ids: chain node = tail strip id + 1; absorbed slots are never written.
  - Then BM8 eliminate -> seal -> wire unchanged. Root `Strips+ThinQ -> Links`.
- **Replaces.** The node build part of arena 9.819, which is modified, not removed. It shrinks the work of
  eliminate 32.666, seal 10.766 and wire 13.312.
- **Mechanism.**
  1. The strip-node creation loop becomes the tile fill.
  2. The image pass runs first. Each probe is fused into it; a strip whose image is absorbed is skipped
     and its image gap carried. A tail appends its own id.
  3. The domain pass skips absorbed strips while still feeding `ret_start` with every strip. At each
     survivor it walks succ to the tail, writes the tail's node (w, chain word) and appends it.
- **Two variants.**
  - Branchy skips (as seeded): **1a**.
  - Skips as selects, a cmov on the list tail plus the gap carry: **1a-bf**.

| x1 ms | 1a branchy R / floor | 1a-bf R / floor |
|---|---:|---:|
| tile fill (replaces creation loop) | 0.30 / 0.15 | 0.30 / 0.15 |
| probe + validate fused in image pass | 0.76 / 0.38 | 0.76 / 0.38 |
| select skips (about 6 Ir a strip) | n/a | 0.30 / 0.15 |
| net build mispredicts | 2.35 / 2.09 (+0.758 a strip x 1.127 for the all-block rate) | 0.43 / 0.39 (+0.140: site 105 minus gap sites) |
| head-walk hops, 272,487 | 0.41 / 0.28 | 0.41 / 0.28 |
| chain words, 120,843 | 0.67 / 0.07 | 0.67 / 0.07 |
| cycle guard | 0 / 0 | 0 / 0 |
| **cost** | **4.49 / 2.97** | **2.87 / 1.42** |
| saving: arena emissions (669,031 nodes) | 2.35 / 2.76 | 2.35 / 2.76 |
| saving: eliminate (545,245 steps) | 4.32 / 6.67 | 4.32 / 6.67 |
| saving: seal (187,969 literal bands) | 1.24 / 2.44 | 1.24 / 2.44 |
| saving: wire (same bands) | 0.70 / 2.18 | 0.70 / 2.18 |
| **gross** | **8.62 / 14.06** | **8.62 / 14.06** |
| **net: realistic / ceiling** | **4.13 / 11.09** | **5.74 / 12.64** |
| dev regime net | 3.07 / 7.95 | 4.06 / 9.08 |

**State bookkeeping.** Each item lists who produces it, who consumes it, and where it is charged.
- Tile directory: produced for every strip (fill), consumed for every strip (probe).
- succ / absorbed flags: u16 / u8 a strip, produced in the image pass for every strip.
  - Consumed by the domain pass for every strip, and by the head walk for every survivor.
  - The table is stale-tolerant by validation.
- Merged gap carries: arithmetic in both passes, every strip.
- Chain words: one tape append per chain >= 2. Tape bytes still fall (M1: 32.91 -> 31.87 MB).
- Interior width: one subtraction per hit.
- Cycle guard: one compare per block. The fallback costs a stock rebuild only on cyclic blocks, and
  there are none in either regime.
- `ret_start`: unchanged, every strip.
- Charged on every strip, including the 64% where nothing is saved: fill, probe, selects, the skip branch
  (1a) and the head-walk test (one per survivor plus one per hop).

- **Uncertainty.** About ±1.5 ms on the net.
  - S2: the BM8 per-step price is UNKNOWN. With M1's 0.76x ratio, S2 = 3.47 and 1a-bf = 4.89; with the
    10.83 ns a step reading, 1a-bf is about 7.1.
  - Seal and wire per literal band: ±0.6.
  - The three per-strip build prices are estimates: ±0.6.
- **Plausibility** that it clears the bar alone: 0.02. Clearing needs every ceiling price at once.
  Plausibility of a positive saving: 0.75.
- **Novelty.** Recombination: M1's collapse, #3914's tile directory, and a pass reorder with selects.
  - Fact that makes it cheaper than M1: identification is one sequential store and one validated probe
    per strip, with no merge branch. M1's scan paid +85.3 VM ms; a branchy merge mispredicts 36-50% of
    1.51M items (proxy 15,884 / 22,016 on the x1 captures).
  - The skip becomes a select, so the dead-strip branches that kept M1's build flat are gone.
- **Verdict.** 1a branchy: **stop**, dominated by 1a-bf, since its skips cost 2.35 ms of mispredicts.
  1a-bf: **marginal**, kept for composition.

### 4.2 `chainfold-merge-pass` (1b): separate branch-free merge and compaction pass

- **Signature.** `Strips + image_order -> FoldedStream`, then the stock node build on the folded stream
  -> Arena.
- **Mechanism.** Three passes, then the build:
  1. Tile fill, in L order.
  2. Probe pass in image order. It writes succ/absorbed and a compacted image stream of tails with merged
     image gaps, branch-free.
  3. Compaction pass in L order. It writes survivors with merged domain gaps, runs the head walk and the
     words, and must also run the shipped `ret_start` loop over every strip (relocated producer).
  4. The build then iterates only the 482,534 survivors.
- **Cost (R / floor).** Total 3.70 / 1.87:
  - fill 0.30 / 0.15
  - probe pass 0.98 / 0.53
  - compaction 0.91 / 0.45
  - hops 0.41 / 0.28
  - net mispredicts 0.43 / 0.39
  - words 0.67 / 0.07
- **Saving.** 9.36 / 14.92. It adds the absorbed strips' loop work (arena 3.09 / 3.62).
- **Net.** **5.65 realistic / 13.05 ceiling x1**; dev 3.73 / 9.18.
- **Verdict.** **stop**, redundant.
  - It equals 1a-bf at realistic prices (5.65 against 5.74), at the price of two extra passes.
  - It relocates the `ret_start` producer that #3940 holds and replaces.
  - It is kept only as 1d's best ceiling.

### 4.3 `chainfold-pairedgap` (1c): 1a-bf plus the P0 paired-gap layout (recombination)

- **Mechanism.** P0 (#3449/#3629) pairs domain and image gaps that share a common predecessor J, with
  hoisted v.
  - The fold removes 37.8% of gap nodes (396,544 of 1,047,953) by merging them.
  - P0 acts on the 62% that are left.
- **P0 value.** Its VM ratios on the stage prices are:
  - build -24.5% x 9.819 = 2.41;
  - elim -5.0% x 22.4 (32.666) = 1.12 (1.63);
  - seal +9.3% x 10.766 = -1.00.
  - That gives P0 2.53 realistic / 3.04 ceiling, and 1.57 realistic on top of the fold.
- **Net.** **7.32 realistic / 15.68 ceiling x1** on 1a-bf; 7.22 / 16.09 on 1b.
- **Free-fold bound.** With all bookkeeping free: 10.19 on 1a-bf, below the bar; 10.93 on 1b, just
  above it.
- **Dev.** 5.95 / 12.12, but P0 has no dev record; this is x1 P0 applied as-is, so UNKNOWN.
- **Uncertainty.** P0 is VM-only, with W=4 api 0.9483 caveated and no i9 verdict. P0's bookkeeping lies
  inside its measured VM ratios.
- **Plausibility** that it clears the bar: 0.08.
- **Verdict.** **marginal**. Its realistic net is 3.3 ms short of the bar even with bookkeeping at floor
  (8.77).

### 4.4 `Strips -> Bands` (1d): the fold without the wire share

- **Body.** The same body, on the narrower root (budget 42.67, replaces 53.251). Only the wire saving
  (0.70 / 2.18) is dropped.
- **Net.**
  - On 1a-bf: **5.04 / 10.46**. The ceiling is below the bar, so it is not refined.
  - On 1b: 4.95 / 10.87.
  - Dev: 3.51 / 7.39 and 3.18 / 7.50.
- **Free-fold realistic.** 7.91 (1a-bf), 8.65 (1b).
- **Verdict.** **stop** on 1a-bf, because its ceiling is below the bar. On 1b its ceiling clears the bar
  by only 0.29, and only at the stale eliminate price.

### 4.5 Priced on #3940 head 3e28f5db (derived)

- **Where the fold goes.** `rank_nodes_from_edges` has two passes:
  - one L-order domain pass that emits gap and strip nodes, writes the bucketed `image` pairs
    (thin_rank, node_id) and feeds `Starts`;
  - an image-gap pass over the pairs. Closure takes six link updates.
- **What it needs.** The domain pass must skip absorbed strips, so identification has to come before it:
  - a fill pass;
  - a probe pass in L order that computes to_y from the bucket bases, giving random tile probes in L2,
    about +0.3 ms;
  - per-byte tail counts, so the image pairs of absorbed images are never placed (fused in the probe
    pass).
- **Cost.** About 3.3 ms realistic.
- **Savings.**
  - Eliminate, seal and wire are unchanged, since the lists are the same (Invariant I asserted).
  - The emission saving under that builder is UNKNOWN: assume 0.8x, about 1.9.
- **Net.** About 5.0 realistic / 12 ceiling, so the verdict is the same as on master.
- **Holds.** No second producer: `Starts` still sees every strip.

## 5. Verdict and the bound that kills the target

- **STOP for the fold alone at realistic prices (PRICED).** Zero all bookkeeping: identification,
  selects, head walk, words and guard. The removed work is then worth only:
  - 8.62 ms x1 when absorbed strips are still visited (1a, 1a-bf);
  - 9.36 when they are not (1b).
  - The bar is 10.58.
  - The terms: arena 2.35-3.09, eliminate 4.32 (0.95x of an average BM8 step, which is optimistic
    against M1's measured 0.76x), seal 1.24, wire 0.70.
  - Dev: 6.49-6.95.
- **What a clearing ceiling needs.** It needs the stale eliminate price (12.24 ns a step: 6.67 against
  4.32), seal at the average-band price, and M1's VM wire ratio. A BM8 kernel measurement at or below
  0.76x of an average step (S2 <= 3.47) pulls the 1a-bf ceiling to 9.44 < 10.58.
- **Best kept body.** 1a-bf (**marginal**, 5.74 / 12.64 x1, 4.06 / 9.08 dev) for composition. It is
  disjoint from front and output-memory bodies. Its overlap with INV1 C2 (PPL) is unpriced: both remove
  literal-run nodes.
- **1c** (with P0) is the only form whose free-fold bound reaches the bar (10.93 on 1b). It rests on an
  unshipped, VM-only P0.
- **Map conclusion confirmed for this target.** Exact-chain folding is construction compute worth about
  6-7 ms x1 at most realistically. It does not open the gap.

## 6. Witness and next action

- **Replay** (3.3 s):
  `cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts && python3 chainfold_place.py && python3 price_chainfold.py`
  - Inputs: the 16 captures (captures/load.py, MANIFEST.json) and block-costs.tsv for the production
    check. Pin 10ffe9de12b6.
  - Outputs: out/chainfold_place.{txt,json}, out/price_chainfold.{txt,json}.
  - Key numbers:
    - `TOTAL x1 stock_exact=8 fold_exact=8 prod_check=8`;
    - init 53,584 -> 35,987; steps 84,488 -> 69,602; bands 27,235 -> 22,291;
    - fold_build_miss_b 28,078, of which fold_bsite105_mb 6,341;
    - pricing `1a-bf gross 8.62 / 14.06 cost 2.87 / 1.42 NET realistic 5.74 ceiling 12.64`.
- **Exhaustive check** (0.6 s):
  `cd /home/user/mibz2 && python3 research/explorations/paid-inversion-climb/synth/C/scripts/fold_possible.py`
  prints `True True False False`.
- **Next action, cheapest first.**
  1. Build-free: read `interval_rle::edited_length` and prove the `aa_bands` intersection is
     partition-invariant, or replay it per row on folded against stock bands. A dependence on band
     boundaries would make every placement inexact on the RLE1 path.
  2. Native lane (#3922 owner card): put 1a-bf behind a feature in the node build only. Run the frozen
     kernel harness (map/harness-kit, tier R) paired on the x1 and dev captures and read the eliminate
     saving per removed step.
     - Kill the fold for composition if that saving is below 0.6 of an average step.
     - Kill it also if the build adds more than 1.5 ns a strip in context.
     - Above 0.95, re-price 1c against an i9 P0 verdict.
