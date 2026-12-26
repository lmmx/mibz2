# W2 inventor, angle "literal-construction-share" (seed S2): the literal share of construction is a tenth of the pool

Status: FINAL for W2 (inventor). The forecast section (s6) is **FROZEN**. HELD splits were never read: x1 TRAIN is
`ord < 117`. Every script takes `B.split('x1')[0]` or `out/train_ids.txt`, and `export.py` asserts each id is TRAIN.

Evidence classes:
- **E0** (exact capture counts): `lit_replay.py`, exact on 117/117 TRAIN.
- **E1** (deterministic Cachegrind at i9 geometry): a safe-Rust kernel `kernel/`. It reproduces Open's construction
  after Pass 1 and the literal pre-merge body. Exactness is checked per queue rank on 117/117 TRAIN.
- No E2 or E3 timings were taken, and no wall time is used as evidence.

Prices come from the frozen `model/MODEL.md`, including its Corrections. Scripts and outputs are in
`waves/W2/literal-construction-share/`, and every number has a witness command (s8).

## 0. Verdicts

| key | body | x1 net (ms x1), central [lo, hi] | verdict |
|---|---|---:|---|
| CEIL | literal share of arena + eliminate + seal + wire, with the literal bands handed to the eliminator pre-merged for free (the angle's question) | **+6.71 [+6.16, +7.27]** (uncalibrated corner +9.02) | **stop** (family): the ceiling is < 9.80 |
| LBM | literal pre-merge body: O(strips) d-gap x i-gap merge -> contracted arena -> unchanged eliminator -> un-contraction + interleaved seal | **-0.81 [-8.18, +4.51]** | **sub-bar**, killed by its constructor |

**Family-level result.**
- **Overall share.** Literal rows are 82.0% of m, Open's literal bands 56.0% of bands and literal steps 16.8% of
  steps. Yet the literal-attributable share of the shipped construction pool (arena 9.8 + eliminate 18.2-24.6 +
  seal 10.8 + wire 20.42 = 59.2-65.6 ms x1) is only **9.4-12.3% (6.2-7.3 ms x1)**.
- **Eliminator.** Its literal share is its step share (15.6% of E1 cost against 16.8% of steps). Literal steps
  carry no join copy but are mispredict-heavy, so they cost 94% of an average step.
- **Arena.** Removing 35.6% of the arena's nodes removes only 11.3% of the arena. The vanished nodes are gap nodes,
  and the strip-side work (scatter, strip emission, image links) stays.
- **Seal and wire.** Literal bands were never the cost there (1.4 + 0.8 ms x1).
- **Decision.** By the angle's rule, the family is closed. I6 and the literal-step identity (s3) stay composition
  facts.

## 1. Inputs read, and the prior closures this angle touches (exact assumptions)

Inputs:
- **Campaign.** `README.md` (rules 1-9, evidence classes) and `model/MODEL.md`:
  - s1 stage table: arena 9.8 = 11.54 ns a strip x 755,021; eliminate 18.2-24.6 = 6.8-9.2 ns a step x 2,668,970;
    seal 10.8 = 13.0 ns a band x 827,858; wiring 20.42.
  - s2 prices: L2 gather 1.33, L3 gather 4.45 (MLP-inclusive, already ~3.15 lanes), mispredict 3.65, wire marginal
    for a removable literal band 3.5-4.0 ns.
  - s3 charging rules, s6 atlas, s7 form, and the Corrections.
- **W1.** `model/CLOSURES.md`, `waves/W1/RANKING.md` (seed S2), `waves/W1/interval-maps.md` (I6) and
  `waves/W1/short-context-blocks.md` (its replay, s2).
- **Source map.** `map/open-route.md`.
- **Model inputs.** `model/inputs/pic-vocab_prices.md`: construction IPC is 136.1 Ir a step at IPC 2.37; the clocks
  are 5.294 GHz for one worker and 4.881 GHz for ten.
- **Shipped source (read only).**
  - `src/open/endpoint/out_scratch_flat/retained.rs:59` (`rank_nodes_from_edges`).
  - `out_scratch_flat.rs`: 2065-2195 (BM8 eliminator), 2688 (`put_cold_bm8`), 1449 (`assign_bottom`), 720-866 (seal
    loop), 147 (`long_hash`).
  - `interval_rle.rs:97/114` and `open.rs:3209`.
- **Prior campaign.** `ph:research/inversion-discovery/principal/notes.md` P10.4 and P8-P12.
- **Prior evidence.**
  - `docs/journal/2026-11-27-explore/a6b-v2-dissection.md`: both-empty joins 447,386 = 16.76% of steps; one-byte
    literal bands 458,991 = 55.44%.
  - `frontier/dead-ends.tsv` rows 251-252.

Closure rows, each with its exact assumption and its relation to this angle:

1. **MODEL s6 "literal contraction / pairs / streaks", 1.5-1.9 ms net.**
   - Assumption: it removes literal **visits** on the consumer side (links, chase, spelling) and keeps the
     construction.
   - Relation: this angle removes **construction** work and leaves every visit, link and spelled byte unchanged.
     It is not a duplicate. The removed costs are disjoint and both are sub-bar.
2. **dead-ends 252, "coalesce adjacent literal bands at the seal" (STOP).**
   - Assumption: the shipped `wire_fwd_edges` kernel, timed with and without merged continuations, gives 3.5-4.0 ns
     per removed band. That covers 918 of 3,553 bands a block, about 0.3-0.55 ms wall gross, *before* the seal-side
     detection cost. Reopen only "if a producer yields the continuation for free".
   - Relation: the I6 merge is exactly such a producer. Its maximal bands remove 917.7 bands a block, the same
     population. So the row's credit is **included** in CEIL (0.78-0.89 ms x1), and it does not lift CEIL over the
     bar.
3. **dead-ends 251, "plain wiring from literal-pair monotonicity" (STOP).**
   - Assumption: the per-row wiring step is already one contiguous fill per band.
   - Relation: this angle leaves per-row wiring unchanged. Only the band count changes, priced by row 2.
4. **CLOSURES "Total-order greedy literal pairs" and the alphabet-DAG literal-contraction STOP (atlas 2026-12-23).**
   - Assumption: both contract literal links (fused finality certificate, or a post-pass) after or inside wiring.
   - Relation: neither is touched. No pair or link is contracted here. The arena is contracted before elimination.
5. **P10.4, the literal-band fast path, "literal bands were never the cost".**
   - Assumption: the forward band-walk family on the VM. There the literal path cost ~12 us/blk for 1,970 bands, and
     the walk was bound by non-literal dependent steps.
   - Relation: **confirmed for the shipped construction.** The seal-side literal share is 1.4 ms x1, about 3 ns a
     literal band. The larger literal share sits in the eliminator (2.8-3.8 ms x1), which P10.4 did not measure.
6. **MODEL s6 "right-end elimination order >= d_2 = 1,831,217 compositions (Open 1.4575x)".**
   - Assumption: any right-end order in model M. The reopen condition is "a construction outside model M".
   - Relation: the contracted arena is outside M (rows removed before elimination), yet the bound still holds.
     Contracted steps are ~2,221,636 x1, above d_2. The only steps removed are the 447,334 x1 steps whose two words
     are both empty. The joins (1,663,139 x1) and the tape are unchanged. Contraction removes no composition work,
     only non-composing steps.
7. **CLOSURES "Band-granular exact contraction (band splice)" and "Front-fused construction".**
   - Band splice is a different operation (rows removed inside bands, split-piece floor) and is not duplicated.
   - Front-fused construction bears on a free producer for this body. Its **C-blindness** finding (0.024% of literal
     links are decidable before 90% of the stream) applies.
   - Here the i-gaps need the F-order scatter of **all** strips, so no front stage can emit the per-gap literal counts
     early (s7).
8. **W1 I6's own ceiling sketch.** It was "literal-band seal 13.0 plus wire 8.65 ns x 236 K = 5.1 ms x1, plus any
   elimination steps attributable to literal nodes (not measured)". It is **superseded**:
   - At measured prices the seal credit is 1.4 (not 3.1) and the wire credit 0.8 (not 2.0). Maximal literal bands
     must still be sealed and wired; only the 223 K removable bands leave.
   - The unmeasured elimination term is 2.8-3.8.

## 2. Instruments

### 2.1 E0: `lit_replay.py` (exact counts, oracle-checked)

The script imports the W1 replay `waves/W1/short-context-blocks/elim_replay.py` unchanged. That replay is
validated exact on 13 counters against `research/cost-map/results/block-costs.tsv`.

- **Arena and eliminator.** It rebuilds Open's arena and runs the same right-end Rauzy step:
  - Top list: img_gaps (queue ranks [0, m)) followed by dom_items (L rows: d-gaps and strips).
  - Bottom list: dom_gaps (R-ranks [0, m)) followed by img_items (F rows: i-gaps and strip images).
  - Each step composes word(bottom tail y) ++ word(top tail x).
- **Per-step record.** A rolling word hash (modulus 2^31-1, base 1,000,003) and the step class. A step is
  **literal** when both tail words are empty.
- **Literal rows from L only, by counting.** frow = C[L] + occ, and `lit = R & frow[R]`, which is R ∩ LF(R).
- **Contracted arena.** It builds the "pre-merged" arena by deleting the literal rows from all coordinates, using
  positions `pos - cumlit[pos]` and ranks `rk - cumlq[rk]`. It eliminates that arena to m' = m - lit and un-contracts
  the result.
- **Checks on every block** (any failure raises):
  - C1: baseline counters equal `elim_replay.replay`.
  - C2: the baseline final map equals an LF oracle on image R-rank, word length and word hash for every queue rank.
  - C3: literal steps == literal final nodes == nonempty (d-gap ∩ i-gap) intersections.
  - C4: contracted steps == baseline steps - literal steps, and contracted joins and tape equal the baseline.
  - C5: every contracted final node un-contracts to a hole-free interval in both coordinates. The I6 maximal literal
    bands plus the un-contracted nodes reproduce the oracle map exactly.
- **Oracle use.** LF, psi and T are used only as oracles, in C2 and C5.

Result: **117/117 TRAIN, C1-C5 all pass** (`out/lit-x1-train.jsonl`, `out/lit-x1-train.agg.txt`).

### 2.2 E1: `kernel/` (safe Rust, `#![forbid(unsafe_code)]`, release, LTO, no target features, no PGO)

- **Inputs.** `export.py` writes Open's own inputs, computed from the L runs and the primary row only:
  - n, m, the thin and thick per-byte counts, and `edges[..3ns]` = [from, thin_before, (w << 8) | byte].
  - These follow the Pass-1 split rule with LIMIT 16 and the primary split.
  - An oracle file is written alongside: per queue rank, dst, word length and word hash via `b.lf()`. It is read
    only by `check`.
- **Pipelines.** Every phase is `#[inline(never)]`, so Cachegrind attributes cost by function.
  - `base`: a replica of `rank_nodes_from_edges`, the BM8 eliminator (with the `put_cold` escape; safe 32 B array
    copies), `assign_bottom`, and the seal loop with `collect_meta` on. The seal covers raw mass, suffix bands, the
    interior-quartet SWAR, and long dedup through the 1,024-entry hash.
  - `pre2` / `pre3`: the LBM body (s6).
  - `ceil`: the merge outputs are turned into a contracted strip list *outside* the measured functions
    (`make_contracted`). The **unchanged** `arena_base`, `eliminate`, `assign_bottom_pre` and `seal_pre` then run on
    it. This is the free pre-merge.
  - `setup`: loads the inputs only.
- **`check`.** Runs all pipelines and compares:
  - per queue rank (dst, code, spelled word length and hash) of every path against `base`;
  - `base` and the first-form `pre` against the oracle (dst, word length, word hash);
  - step, node, band and dictionary counts against the E0 replay.

Result: **117/117 TRAIN, zero mismatches.**
- Base counts equal the replay, and so the cost map. Block 0 has nodes 7,786, steps 11,215 (bot 2,502, top 4,085,
  eq 4,628), joins 7,334 and bands 3,204.
- Every pre-merge path (`pre`, `pre2`, `pre3`, `ceil`) reproduces base exactly, per queue rank, in dst, code,
  spelled word length and word hash. The dictionary size is identical (1,580.0 entries a block).
- Output: `out/kernel-check-x1-train.jsonl`.

## 3. New invariants (E0, exact on 117/117 TRAIN)

Per-block means. x1 values are TRAIN totals scaled by the matching x1 unit (steps 2,668,970; strips 755,021; bands
827,858).

| invariant | count | witness |
|---|---|---|
| **L1 literal-step identity**: literal steps (both tail words empty) = literal final nodes = nonempty d-gap ∩ i-gap row intersections; each literal step yields its final literal node at once | 1,861.2 = 1,861.2 = 1,861.2 a block; **0.1676 of steps** (13.3%-23.6% per block); x1 447,334, matching the cost map's 447,386 both-empty joins | C3; `out/lit-x1-train.agg.txt` |
| literal step classes | eq 67.7%, bot 22.7%, top 9.5% (eq is 38.0% of all steps) | agg |
| **L2 contraction exactness**: deleting R ∩ LF(R) from both coordinates gives contracted steps = steps - literal steps, with identical joins (6,919.8) and tape (137,778.8 B a block) | 9,243.6 = 11,104.8 - 1,861.2 (0.8324); 428.4 top/bot steps a block become eq | C4 |
| **L3 zero holes**: every non-literal final node un-contracts to one interval in both coordinates; the literal map is strictly monotone in queue rank and R-rank | 1,496.7 non-literal final nodes a block (0.4457 of Nf); 0 holes | C5 and the monotonicity asserts |
| arena shrink | N0 7,576.6 -> 4,883.0 (-35.55%): 2,693.6 gap nodes vanish (68.24% of d-gaps, 54.61% of i-gaps); x1 633,633 | agg |
| bands | 3,405.9 -> 2,488.1 (0.7305). Open's 1,908.5 literal bands become 990.7 maximal ones (I6, = W1's 115,917), so 917.7 a block are removed, the coalesce row's 918; x1 223,071 removed | agg, C5 |
| merge size (E1) | 3,114.7 two-pointer iterations a block (0.970 a strip); 1,861.2 pieces (= L1); 1,371.9 seal interleave switches | `out/kernel-check-x1-train.jsonl` |

L2 is not obvious. It means the Rauzy right-end elimination never "uses" a literal row except in the single step
that emits it.

**Proof sketch.** A d-gap's top region and an i-gap's bottom region are never reassigned. They are consumed from
the right, so each intersection is cut in exactly one step, and that step has both tails gap-typed with empty words.
Removing the intersection's width from both tails at once changes only that comparison. Its result becomes eq
exactly when the two widths differed by that intersection. Every other step compares widths that contain the same
non-literal rows. This sketch is checked exhaustively by C4 and C5 on 117/117.

## 4. E1 measurement: what the literal rows cost in each stage

### 4.1 Method

- **Cachegrind runs.** `valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64
  --D1=32768,8,64`, run with `--LL=262144,4,64` (i9 L2) and again with `--LL=2097152,16,64` (ten-worker L3 share).
  Each mode is a separate process over all 117 TRAIN blocks.
- **Per-function sums.** `cgsum.py` sums them, across inlined source files.
- **Groups.**
  - arena = `arena_base`, or for the body `p1..p4` + `arena_pre2`;
  - eliminate = `eliminate` + `put_cold` + (memcpy - setup memcpy), which are the join copies;
  - seal = `assign_bottom(_pre)` + `seal_base` / `seal_pre`.
- **Conversion** (`price.py`, ten-worker clock 4.881 GHz = 0.2049 ns a cycle):

  `ns = 0.2049 x Ir/4 + 1.33 x D1miss + 4.45 x (LLmiss@256K - LLmiss@2M) + 3.65 x mispredict`

  - D1 misses are priced at the s2 L2 gather.
  - L2 misses that hit the L3 share are priced at the s2 L3 gather. It is MLP-inclusive and is not divided again.
  - Misses beyond 2 MiB are the first touch of the input file, which the kernel reads from disk. They are equal on
    both paths (base `arena_base` 77.6 K; body `p1` 75.8 K) and are priced 0 on both.
- **x1 scaling.** Arena groups scale by strips (x 2.0106), eliminate by steps (x 2.0542) and seal by bands
  (x 2.0775).

Bias directions:
- The eliminator is latency-bound, not 4-wide. Shipped BM8 runs at IPC 2.37, so Ir/4 underprices issue.
- Cachegrind's branch predictor is simpler than the core's and overcounts mispredicts.
- Neither MLP nor hardware prefetch is modelled. Sequential-stream misses are overpriced, and the body's new arrays
  are all sequential streams except `node_of` and the per-byte image scatter (which Open already does).
- The L2-miss component moves by ±0.1 ms x1 a group between builds (heap layout against a 4-way 256 KiB cache).

**Calibration.** Each base group's formula cost is set against the MODEL stage price, giving k = MODEL / formula. The
body's deltas are multiplied by the stage k.

| group | base formula x1 ms (issue + D1 + L2 + mispredict) | MODEL | k |
|---|---:|---:|---:|
| arena | 8.544 = 4.091 + 1.715 + 1.076 + 1.662 | 9.8 | 1.147 |
| eliminate | 35.979 = 20.128 + 3.719 + 2.593 + 9.540 (147.2 Ir a step all in; `eliminate` alone 139.4, against shipped 136.1) | 18.2-24.6 | 0.506-0.684 |
| seal | 11.645 = 5.998 + 1.641 + 1.524 + 2.481 | 10.8 | 0.927 |

### 4.2 The literal share (`ceil` against `base`)

| stage | removed, formula x1 ms | removed, calibrated | share of the stage | per unit |
|---|---:|---:|---:|---|
| arena | 0.965 | 1.107 | 11.3% | 1.52 ns (1.75 calibrated) per vanished gap node, against the 5.44 ns average node: the strip-side work does not vanish |
| eliminate | 5.627 | 2.846-3.847 | 15.6% | per removed literal step 98.5 Ir, 0.956 D1 misses, **1.643 mispredicts** (average step 0.979); 12.66 formula ns against 13.48 average; 6.40-8.66 ns calibrated |
| seal (including un-contraction and the interleave) | 1.536 | 1.425 | 13.2% | ~3 ns a literal band (Open's 458,991 x1): literal bands take the code = a fast path |
| wire (removable bands, dead-ends 252 marginal 3.5-4.0 ns) | - | 0.781-0.892 | 3.8-4.4% | 223,071 bands x1 |
| **total CEIL** | **9.02** (generous) | **6.16-7.27, central 6.71** | **9.4-12.3% of the 59.2-65.6 pool** | |

## 5. Ceiling and decision

CEIL = 6.71 [6.16, 7.27] ms x1 at calibrated prices, below the bar of 9.80.

**The uncalibrated corner (9.02).** It assumes that Cachegrind's mispredict overcount falls only on non-literal
steps, so that literal steps keep their full formula price. It is still below 9.80.

**Stacking corners crosses the bar but is rejected.** Two corners do cross 9.80 when stacked: the generous
eliminator, and the MODEL-average arena price (5.44 ns for each vanished node gives 3.45 instead of 1.11). Both are
rejected.
- The measured arena delta comes from a replica that matches the MODEL's arena total within k = 1.147. A vanished gap
  node is cheaper than an average node, which includes strip work.
- The eliminator delta is bounded by the measured stage total, since its k is below 1.
- The s3 rule 3 realisation upside (1.16-1.29x) applies to measured checked savings, not to a ceiling forecast.

**Decision (angle rule).** The ceiling is < 9.80, so the family is closed. I6, L1, L2 and L3 are kept as composition
facts: a body that already computes the d-gap ∩ i-gap structure for another reason gets 6.2-7.3 ms x1 of
construction credit from it. The body below was priced anyway, constructor first, to record where a non-free
producer lands.

## 6. Forecast (MODEL s7 form) — FROZEN

### Body LBM: literal pre-merge (sub-bar)

1. **Signature.**
   - Input: Open's strip list `edges[..3ns]` and the thin/thick counts.
   - Intermediate (new types):
     - d-gap list (lo, hi, strip rows before), 12 B;
     - i-gap list in F rows, 12 B;
     - F-order images (rank, L index, w), 12 B;
     - pieces (q, r, w), 12 B;
     - per-gap cumulative literal counts, 4 B;
     - maximal literal bands (q, r, w, hole), 16 B;
     - `node_of`, 4 B a strip;
     - contracted thin counts.
   - Then: contracted arena -> **unchanged** BM8 eliminator -> `assign_bottom` with un-contraction (two monotone
     hole pointers) -> seal with the literal bands interleaved in queue order -> unchanged wiring and everything
     downstream. Wiring gets 917.7 fewer bands a block.
   - Replaces: parts of arena, eliminate, seal and wire. Nothing else.
2. **Constructor price (first).** As built, it is measured over the ceiling's contracted arena (`pre3` minus `ceil`
   arena group): **12.50 ms x1 raw** = issue 6.73 + D1 1.82 + L2 3.15 + mispredict 0.79. That is 174.1 Ir a strip
   over the ceiling, and 14.34 calibrated.

   Per function (x1 ms raw, arena scale):

   | function | x1 ms raw | Ir a strip | note |
   |---|---:|---:|---|
   | `p1_dgaps_scatter` | 3.25 | 43.5 | includes the image scatter that moved out of Open's domain loop |
   | `p2_igaps` | 1.56 | 22.0 | |
   | `p3_merge_m` | 3.28 | 51.5 | 53.0 Ir an iteration; branch-free; masked safe indices |
   | `p4_coalesce` | 2.62 | 36.4 | 0.285 mispredicts a strip |
   | `arena_pre2` | 9.37 | 107.2 | against 7.58 for `arena_base` on the free contracted list: gap counters, two dependent per-gap loads, `node_of` |

   - **Structural floor** (ideal code, streaming misses fully prefetched): 17.85 cycles a strip = **2.76 ms x1**.
     - p1: +1.5 cycles (one extra 16 B store and the advance).
     - p2: 1.75 cycles (one load, one store).
     - p3: 6.8 cycles, latency-bound. The chain is load a[i] -> compare -> index advance, about 7 cycles an
       iteration, x 0.970 iterations a strip.
     - p4: 5.3 cycles (0.58 pieces a strip, plus ~0.1 mispredicts a strip with a branch-free byte advance).
     - Arena extras: 2.5 cycles.
     - At least four passes over strips or images remain, against Open's two. The merge needs the F-order scatter of
       all strips before any contracted position is known.
   - **Central: 7.52** (the as-built issue + mispredict terms, with misses taken as prefetched). **Range:
     [2.76, 14.34].**
3. **Consumer price.** The seal-side additions are measured inside the seal group and are net of the removed
   literal-band handling:
   - `assign_bottom_pre` costs +1.55 M Ir and +62 K mispredicts (TRAIN) for un-contraction.
   - `seal_pre` interleaves the literal bands.
   - Spelling, tape (identical, 137,778.8 B a block), dictionary (identical), edited_length, RLE1, CRC tiling, chase
     and visits are all unchanged, because the per-queue-rank (dst, code) map is identical.
   - Consumer delta 0 beyond the seal group.
4. **Removed shipped cost.** Eliminate 2.85-3.85 + arena 1.11 + seal (net) 1.43 + wire 0.78-0.89 = **6.16-7.27,
   central 6.71**.
   - **Net = removed - constructor = -0.81 central, [6.16 - 14.34, 7.27 - 2.76] = [-8.18, +4.51] ms x1.**
   - The as-built kernel: raw -4.39 + 0.84 wire = -3.55; calibrated -8.0 to -9.0 + 0.84.
   - Even at the floor constructor and the generous corner (9.02 - 2.76 = 6.26), the body stays below the bar.
5. **Traffic and working set.**
   - New per-block scratch (touched): d-gaps 27.2 + i-gaps 25.2 + images +12.8 (12 B against Open's 8 B a strip) +
     pieces 22.3 + cumulative counts 17.5 + literal bands 15.9 + `node_of` 12.8 = **133.7 KiB**.
   - The arena shrinks by 2,693.6 nodes x 16 B = 43.1 KiB, so the net is **+90.6 KiB a worker**, beside a 256 KiB L2.
   - Measured: constructor-group L2 misses rise from 120.3 K to 518.9 K on TRAIN at the 256 KiB geometry. At the
     2 MiB geometry everything is resident.
   - DRAM traffic delta **0 B/B**. The scratch is per worker and reused per block (10 x 134 KiB within L3), and no
     output-side structure changes.
   - Credited cliff misses: none.
6. **Exactness and malformed input.**
   - **Exactness.** The I6 law (W1, 117/117), L1, L2 and L3 (s3), with the proof sketch. Verified on 117/117 TRAIN
     twice:
     - E0 C1-C5, against an LF oracle;
     - E1 per-queue-rank (dst, code) equality with the shipped-construction replica, plus base-against-oracle word
       length and hash, plus equal dictionaries.
   - **Malformed input.** The body runs after Pass 1 on Open's own strip list, so every upstream refusal is unchanged
     (non-single-cycle, invalid primary, over-cap). The constructor guards are Open's conditions in contracted form,
     and each maps to Open's existing error path:
     - from ≥ x and from + w ≤ n (p1);
     - image ranks monotone and ≤ m (p2);
     - masked indices provably < na + nb + 1 < 65,536, so they never change a value (p3);
     - contracted positions monotone, ≤ n', ≤ m', and node ids in range (arena);
     - `most` ≤ 65,536;
     - the tape escape as in Open;
     - a queue-byte cursor ≤ 255 in p4, an explicit refusal (the kernel's assert or bounds panic becomes Open's error
       in a port).
   - **Detected inconsistency.** `seal_pre` returns refusal on a piece with w = 0 or an empty word, a piece that
     overruns the next literal band, or a literal band that overruns its bucket. The block then **falls back to Open's
     own construction**. The fallback cost is the full Open construction plus the wasted body work (≤ 12.5 ms x1 x the
     refused fraction). It is 0 of 117 on TRAIN and unreachable on valid input by L2 and L3.
   - **Memory safety.** Safe Rust, `#![forbid(unsafe_code)]`, no unchecked indexing.
     - Buffers are fixed per worker, so there is no per-block zero fill.
     - Every slot read is first written in the same block: pieces[0..np], cum[0..=na], cum[0..=nb], lits[0..nl] with
       the sentinel lits[0].
     - Stale slots from a previous block lie beyond this block's counts and are never read.
7. **Closure rows.** s1, items 1-8. The body escapes coalesce (row 2) by producing the continuation for free. It
   does not escape construction-first, which is MODEL s3 rule 5: the producer costs more than it removes.
8. **Witness.** s8.

## 7. Counterevidence, and what would reopen the family

- **Real mispredicts on literal steps.** If literal steps' mispredicts (1.643 a step, mostly eq) are as frequent on
  the core as in Cachegrind, the eliminator's literal share is nearer its formula 5.63 than its calibrated
  2.85-3.85. The family is still capped at 9.02 with a free producer.
- **The cheapest exploitation of that.** A branch-light literal-step path inside the shipped eliminator needs no
  contraction: a literal step is recognisable at the step, since both words are 0. Its ceiling is the mispredict
  part of literal steps, 1.643 x 3.65 ns x 447 K = 2.7 ms raw (calibrated ~1.4-1.8). That is sub-bar and is
  recorded as a next question, not a body.
- **A free producer of per-gap literal counts** would turn LBM into CEIL. It would come from the front, or from
  a fused domain loop. It is closed by front C-blindness: the i-gaps need the F-order positions of all strips.
  Even granted, CEIL is < 9.80.
- **Held-out regimes.** The held-out and distinct regimes differ (m/n 0.2247 against 0.1267; LONG share).
  A checker may test them after this freeze. The literal-step share per TRAIN block is 13.3%-23.6%, so no block-level
  selection lifts the ceiling past its 9.4-12.3% pool share by more than ~2x on a few blocks.

## 8. Witness commands

All from `research/uc-intermediate/waves/W2/literal-construction-share/`, at most 2 processes:

```sh
# E0: replay + C1-C5 on all TRAIN (77 s of CPU over 2 processes), then pool
sh run_train.sh && python3 agg.py out/lit-x1-train.jsonl > out/lit-x1-train.agg.txt
# E1 inputs (scratch, ~135 MB, delete after use; TRAIN ids asserted)
E=${SCRATCH:-/tmp}/lcs-e1; python3 export.py $E x1 $(cat out/train_ids.txt)
(cd kernel && CARGO_TARGET_DIR=$PWD/target cargo build --release)
./kernel/target/release/lcs-kernel check $E $(cat out/train_ids.txt) > out/kernel-check-x1-train.jsonl
# E1 Cachegrind at both geometries for base, pre2, pre3, ceil, setup (~40 s); per-function sums kept
E=$E ./run_cg.sh
python3 price.py > out/price.txt
```

Files:
- `lit_replay.py` (E0 instrument), `run_train.sh`, `agg.py`.
- `export.py` (E1 inputs and oracle).
- `kernel/src/main.rs` (E1 kernel; modes `check`, `base`, `pre`, `pre2`, `pre3`, `ceil`, `setup`).
- `run_cg.sh`, `cgsum.py` and `price.py` (formula, calibration, deltas, ceiling and body summary).
- Outputs: `out/lit-x1-train.jsonl`, `out/lit-x1-train.agg.txt`, `out/kernel-check-x1-train.jsonl`,
  `out/cg.{l2,l3}.{base,pre2,pre3,ceil,setup}.fn.json` (+ logs), `out/price.txt` and `out/price.json`.

## 9. Next questions

1. **Literal-step mispredicts in the shipped eliminator.** Literal steps are 16.8% of steps but carry 28.1% of
   Cachegrind's eliminator mispredicts (358.0 K of 1,272.4 K on TRAIN, at 1.643 a step).
   - Does a branch-light literal-step path recover ~1.4-2.7 ms x1? It would need no contraction: both tails are
     gaps, so the step emits the intersection and advances one or both.
   - This is sub-bar alone. It is a composition element for an eliminator rewrite, and needs a core-predictor
     measurement (E3), which this angle cannot take.
2. **Composition with consumer-side literal bodies.** L1-L3 say construction and consumption of literal rows are
   separable. A body that removes literal **visits** (MODEL s6 row, 1.5-1.9) and this construction share are
   disjoint. Is there a single representation that gets both? Its ceiling would be at most ~8-9 ms x1 before its
   own constructor.
3. **Distinct and held-out.** A checker should reproduce the E0 shares and the E1 deltas on HELD and distinct DEV
   after this freeze. There literal bands are a different share (LONG 61.49% of bytes against 81.29%).
