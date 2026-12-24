# Check of C2 `chase-drain-huff-fill`: a compact drain kernel plus next-block Huffman in the chase's terminal drain

Independent adversarial check of candidate 2 of [b-seed-sys-chase-huff-coschedule.md](b-seed-sys-chase-huff-coschedule.md)
(task seed-sys-chase-huff-coschedule, climb instance b), investigation `explore--paid-inversion-climb`.

- Build-free: Python 3 and numpy on the shared captures; nothing compiled, no capture rebuilt.
- Pins:
  - decoder origin/master `10ffe9de12b6` (shipped source `/home/user/scratch/pic/base/src`);
  - captures per `../../captures/MANIFEST.json`;
  - `corpora/wikidata.bz2` (sha256 `82f65ace0731962d...`) and `corpora/pic-distinct-dev.bz2` (`ee08edee33420801...`);
  - `research/cost-map/results/block-costs.tsv`;
  - repository HEAD at writing `93666760df`.
- The checker's own scripts are in `scripts/`:
  - `drainchk_replay.py` replays the shipped kernel independently from `out_tail_tour.rs:967-1058, 1606-1713` and
    imports no inventor code;
  - `drainchk_bound.py` uses its own program order and its own stack-distance LRU. It reads the inventor's npz only
    to cross-check;
  - `drainchk_model.py` uses the inventor's window model `cosched_ooo.py` as a black box, with the checker's
    scenarios;
  - `drainchk_price.py` computes the ledger.
- Search effort (about three minutes of Python CPU) is never charged. No body here has a wall time.

**Verdict: STOP.** The inventor said marginal, kept for composition.

- **Counts reproduce exactly with independent code.**
  - Drain: 30.50% of quanta x1, 26.91% dev; 129 of 399 quanta (x1-b325), 214 of 687 (dev-b25).
  - Lane-steps per useful hop: 1.286 x1, 1.238 dev. Mean live lanes in the drain: 1.57-5.56.
  - Changes of k: 10.25 a block, 2,388 x1, inside the inventor's bound of 2,563.
  - The inventor's window-model rows reproduce cycle for cycle: 82,272 cycles (13.33% of the chase) on x1-b325 and
    221,659 (18.26%) on dev-b25.
- **No exactness counterexample.** Stable compaction is bit-identical to the shipped kernel on 16 of 16 captures and
  49 synthetic tours.
  - The synthetic cases include two-cycle links and a binding page limit, where both kernels fail identically.
  - A swap-remove compaction keeps every segment but renumbers the tape pages on 14 of 16 blocks. "Compaction only
    permutes lane registers" therefore needs a *stable* order if the tape is to stay identical. The output is exact
    either way.
- **The whole drain-filler family is bounded below the bar.** This bound is PRICED and model-free.
  - A body that places work only in block i's drain ends no earlier than max(T_drain, T_partner).
  - Its saving is therefore at most T_drain of the shipped kernel.
  - That is at most **8.9 ms x1**: 30.5% of quanta x 29.2. A drain quantum runs the same 12-lane loop on the same
    links with a subset of the lanes live (the rest self-loop on L1-hot sentinels), so in expectation it is no
    longer than a full quantum. On x1-b325 the model puts a drain quantum at 0.65x of a full one, and the critical
    path at 0.68x.
  - The critical-path estimate is **6.9 ms**. The bar is 10.58.
  - Held out: at most 15.1 ms x1-eq against a 17.7 bar.
  - The family reaches the bar only if the chase costs at least 34.7 ms x1.
- **The body itself.** The pooled model gross is 4.01 ms x1 (13.7% of the chase over 8 x1 blocks; x1-b325 alone gives
  3.89).
  - **Ceiling 3.2**, after 0.79 ms of floors.
  - **Realistic -0.7 ms x1** (range -5.6 to +1.0).
  - The inventor left three costs uncharged: the code footprint of eleven monomorphs, the pool claim inside plan(i),
    and the rewarm of block j's LUT when plan(j) resumes. Together they are about 0.6 ms realistic.
  - The re-read is 14.1 MB x1 pooled by m, not 17.9 MB.
  - The closest measured control is k_l14's scalar partner, a light GPR partner inside a 4-lane chase. At the x1
    drain's 41.6% L3 share it hides 0.4-4.9% of the partner, against the model's 24.0% (net of the compaction's own
    saving).
- **Short drains lose in the model itself.** On x1-b106 and x1-b216, fill plus compaction saves 1.67% and 1.11% of the
  chase. Compaction alone saves 1.43% and 1.33%, so the Huffman fill there is worth +0.24 and -0.22 points.
- **Novelty: a recombination.**
  - It fuses two shipped kernels in one stream.
  - The compaction re-parameterises the shipped kernel's generic `L` at run time.
  - In mechanism it duplicates pool b4 (C1, same partner, `HuffCursor`, SymBuf handoff and pairing), restricted to
    the drain.

## 1. Reproduction of the candidate's counts and prices

| claim (b-seed-sys-chase-huff-coschedule.md section 3-5) | checker's value | status |
|---|---|---|
| drain 30.5% of quanta x1, 26.9% dev (exact) | 0.30497 x1, 0.26913 dev (`drainchk_replay.py`, own kernel replay) | reproduced |
| x1-b325: 129 of 399 quanta drain; dev-b25: 214 of 687 | 129/399; 214/687 | reproduced |
| lane-steps a useful hop 1.286 x1, 1.238 dev | 1.2861; 1.2378 | reproduced |
| mean live lanes in the drain 1.57-5.56 | 1.57 (x1-b1) .. 5.56 (dev-b126) | reproduced |
| useful hops in the drain 5.5-20.9% | 5.5% (x1-b106) .. 20.9% (x1-b51); pooled x1 11.6% | reproduced |
| at most 2,563 dispatches x1 (11 x 233) | 10.25 k-changes a block x1 (max 11), 2,388 x1 | reproduced (bound holds) |
| shipped kernel issues all 12 lanes in the drain | `for lane in 0..L` is unconditional; an ended lane self-loops on its anchor's sentinel `links[a] = (stop<<bits)|a` (`out_tail_tour.rs:979-983, 1639-1646`) | confirmed |
| chase cache levels x1-b325 L1/L2/L3 11.45/56.30/32.26% | own stack-distance LRU 11.44/56.31/32.24%; level agreement with the inventor's npz 99.96% (dev-b25 99.98%) | reproduced |
| drain 23.8% of chase cycles (model, x1-b325), 26.1% dev | model reproduced; critical-path share (model-free) 24.6% x1-b325, **24.0% pooled x1** (L3 61), 23.5% at atlas 10T latencies; dev 27.4% (b25), 23.1-23.3% pooled | reproduced |
| compaction alone 1.95% of chase x1-b325 (1.14% dev-b25) | 1.95%, 1.14%; pooled x1 **1.76%** (0.51 ms), dev 0.93% | reproduced |
| fill at rate 2 with compaction 13.3% x1-b325, 18.3% dev-b25 | 82,272 cycles, 13.33%; 221,659, 18.26%; **pooled x1 13.72%** (8 blocks), dev 14.85% | reproduced; pooled slightly higher |
| 8,256 batches in the drain (x1-b325), 13,696 (dev-b25) | 8,256; 13,696 (= drain quanta x 32 x 2) | reproduced |
| "71.8% of block i+1's batches", "about 2.01M batches x1" | 71.8% is 8,256 / 11,491, and 11,491 is 399 x 32 x 0.9, the model's C1 batch count, not a block's. It happens to match b325's real partner (block 327: 92,844 syms, about 11,420 batches). Pooled by m over the 8 x1 hosts: **1.74M batches, 14.1 MB of SymBuf (0.566 of Syms)** | **not reproduced as stated**: 13.6% fewer batches than 2.01M, 21% fewer bytes than the 17.9 MB that 71.8% implies |
| ceiling 3.89 - 0.54 - 0.3 = 3.0 | 3.05 with the inventor's terms; **3.2** with the pooled gross and the checker's floors | reproduced (close) |
| realistic 3.89 x 0.27-0.44 - 1.22 - 0.3 = -0.5..+0.2, about -0.1 | -0.47..+0.19 (mid -0.14) with the inventor's terms; **-0.7** (-5.6..+1.0) with the costs below | arithmetic reproduced; **value not reproduced** |

The model is robust to the checker's perturbations (`drainchk_model.py`, x1-b325, shares of the chase):

| scenario | saving, share of chase | change |
|---|---:|---:|
| A: the inventor's (L3 61, a boundary every 18 batches, spill-free at k <= 4) | 13.33% | - |
| B: boundaries every 14 batches (x1 has 2.80M batches in 196.6k runs) | 13.37% | +0.4% |
| C: spill-free only at k <= 3. At k = 4 the 15-GPR budget is full with zero slack: 4 lanes, links, step, 5 live Huffman values and 4 shared temporaries | 13.31% | -0.1% |
| D: park at every k | 13.10% | -1.7% |
| E: L3 90 (chase alone 1.52 ns a hop, against the calibrated 1.10) | 12.77% | -4% |
| F: L3 104 (`rand_hop_l3_1m` at 10T) | 11.49% | -14% |

The spill-free regime covers 72.4% of x1 drain quanta: 63.6% have k <= 3 and 8.7% have exactly k = 4. Neither the
register floor nor the latency moves the verdict.

## 2. Exactness: counterexample search

`drainchk_replay.py` replays `run_out_u16_const_bits::<BITS, 12>` statement by statement. It plants the anchors with
`chase_pages`, then runs 32 hops for each of the 12 lanes. The lane-order epilogue follows: the done test on
`state >> BITS == stop`, `len` as the first stop in the batch, `taken > m || len == 0` refusals, and page allocation
in epilogue order with `max_pages = m/256 + N + 2`. Then come `follower`, the hand-out of the next anchor and
`trace_cycle`.

- **Inputs.** Real links are built from each capture's tour: `links[rank(S[i])] = code_i << BITS | rank(S[i+1])`,
  with BITS 17 or 18 by m as shipped. The stop code is the largest a u32 link holds.
- **Variants.** Each is compared with the shipped replay on every observable: per-segment code sequences, page
  allocation order, `follower`, `taken`, `num_pages` and the return value.
  - **stable**: once the anchors are out, issue only the live lanes, in lane order.
  - **swap**: compaction by swap-remove.
- **16 capture blocks** (8 x1 and 8 dev, BITS 17 and 18, m 89,874-231,906).
  - **stable**: bit-identical on 16 of 16.
  - **swap**: segments, `follower`, `taken` and `num_pages` are identical on 16 of 16. The page allocation order
    differs on 14 of 16, so the u16 tape layout differs. The output is still exact, because spelling follows
    `seg_head` and `next_page`.
- **49 synthetic cases**:
  - m in {96, 97, 100, 127, 128, 191, 192, 383, 384, 385, 500, 769, 1000, 1536, 2000};
  - random, periodic-stride and identity tours;
  - malformed two-cycle links: the shipped kernel refuses, and both variants refuse;
  - a binding `max_pages = N/2`: both refuse.

  Stable compaction is identical or fails identically in 49 of 49 cases. Swap keeps every segment in 49 of 49.
- **The primary row, the LIMIT cut and RLE1 do not interact.**
  - The anchors `(root + i*m/N) % m` and the stop sentinels are planted before the kernel and do not depend on lane
    placement.
  - The LIMIT cut shapes the tour, not the chase.
  - RLE1's dictionary edits change only the code half of a link (`out_tail_tour.rs:987-992`), and compaction never
    reads codes.
  - Compaction starts only after `next == N` (no hand-out in the drain), so no anchor is assigned to a different
    lane.
- **The Huffman side is UNKNOWN until a replay, but argued exact.**
  - The cursor runs the shipped `decode_runs_inner` and `decode_run` suspended between batches. It must keep the
    per-run `take` and `check_overran` logic, the early `Ok(true)` stop, the chunk and patch flush, and `pos256`.
  - Nothing reads `SymBuf_j` until block j's Huffman has finished. The front-joint FJ1 counterexample
    (`synth/INV1/front-joint--1--check.md:152`: symbol 256 is staged as 0 in the 1 KiB chunk, and a consumer one
    batch behind reads it) therefore does not apply.
  - Block i's `SymBuf` is dead once `front_compact` (`runs.rs:925`) has consumed it, before the chase, so block j
    can decode into the decoder's single `SymBuf` and `ScanScratch` without new pages.
  - A latched error in block j surfaces in plan(j), which returns None and cancels the attempt. The production
    decoder then reports it, as now.
  - Block j is claimed once, inside plan(i). If plan(i) fails after the claim, the attempt is cancelled anyway.

## 3. Prior STOPs it meets

| record | binding cost | does C2 remove it? |
|---|---|---|
| L271 `chase-lane-drain` (stops-c.md:507; probe README:94-110) | BOOK, about 270 cycles an anchor. Removing all drain waste for free is worth at most 3.0% of record+emit and 1.3% of the call, about 4.6 ms x1 | it avoids the anchor cost (none added), but the compaction is a subset of that lever (0.51 ms model) |
| b4 = C1 (pool, pruned) | window and ROB span coupling, HuffCursor parking, the SymBuf handoff, pairing | **no**: same partner, cursor, handoff and pairing, restricted to the drain |
| big-leaps `k_l14` (docs/journal/2026-12-20-big-leaps.md:204) | a light GPR partner inside a 4-lane chase hid -13.2% / -8.7% (L2-warm) to +19.4% / +24.1% (L3-cold) of the partner | **no**: the drain fill is that shape (k <= 4 lanes, a scalar GPR partner) at 41.6% L3 |
| big-leaps `k_l14_r` (:288-299) | a partner heavier than the chase saturates the ROB, predictor, store buffer and L1d; 1.152-1.450x slower | partly: in the drain the chase is the light stream, but Huffman (148 uops a step) outweighs the compacted step (5k + 2 uops) about 7-21x at k <= 4 |
| L275 `chase-prefetch-under-spelling` | not enough latency left to hide (0.98 ns a hop) | the drain has more: 11.5 model cycles, 2.35 ns, a useful hop on x1-b325, against 5.36 cycles over the whole chase. That slack is the whole of C2's modelled gain |
| law-aware L1 law (docs/journal/2026-12-20-law-aware-mathematics.md, quoted in the inventor's §5) | latency hiding pays on huffman_scan only "if it does not spill registers or L1d/L2" | **no**: the batches park at k > 4 (27.6% of drain quanta), and the LUT's L1 hit rate falls to 58-76% (inventor's fused replay) |

## 4. Charges, the inventor's and the missing ones (x1 ms; `drainchk_price.py`)

**The cap on any drain filler (BOUND and PRICED).**
- T_drain generous: 0.3050 of quanta x 29.2 = **8.905**.
- Critical path: per quantum, the longest lane's 32 dependent loads, from the checker's LRU.
  - At the atlas 10T latencies (5/19/104 cycles): 0.2355 x 29.2 = **6.876**.
  - At L3 61: 7.006.
- The critical path is 0.887 of the model's own drain time on x1-b325 (0.932 dev-b25). The shipped drain is latency
  bound, as both say.

**The body's gross (UNKNOWN, model).**
- Pooled 8 x1 blocks: 0.1372 x 29.2 = **4.007**.
- Of which compaction alone: 0.514.
- x1-b325 alone: 3.892.

| charge | floor | realistic | class | derivation |
|---|---:|---:|---|---|
| SymBuf_j re-read: written in the drain, then evicted from L2 by the drain's own L3 link fills | 0.410 | 0.897 | PRICED | 14.12 MB x (0.035 - 0.006) or (0.0695 - 0.006) ns/B. The L3 stream price is 4.45 ns x 0.5 / 64 B or 4.45 / 64 B, as in CAL/C3-review.md:100. The atlas has none |
| ... if a Finish job runs between plan(i) and plan(j) | | 4.202 (worst) | PRICED | `Pool::take` gives a ready Finish precedence (contiguous.rs:309-330), so the planner of i usually spells some block, 0.9 MB of fresh output, before plan(j), unless plan(j) is forced to follow; DRAM 0.3035 ns/B |
| unpaired ends: each worker's last Open block | 0.172 | 0.172 | PRICED | 10/233 x 4.007 |
| dispatch on each change of k, and compaction moves | 0.015 | 0.015 | PRICED | 2,388 x (3.65 ns + 11 moves) |
| claim-ahead inside plan(i) (pool mutex, `next`, the window of 40) | 0.023 | 0.117 | PRICED / UNKNOWN | 233 x 0.1-0.5 us. **Not charged by the inventor** |
| code footprint: 11 k-lane monomorphs a BITS, each with an inline batch, boundary and epilogue; cold once a block | 0.078 | 0.313 | UNKNOWN | 328 i-lines a block x 5-20 cycles. **Not charged** |
| block j's LUT rewarmed on the serial chain when plan(j) resumes (it is built at drain entry, not just before decoding) | 0.092 | 0.165 | UNKNOWN | 384 root lines x 5-9 cycles. **Not charged** |
| parking at k > 4, LUT pollution, ROB coupling, run-end flushes | inside the model | inside the model | UNKNOWN | as the inventor |
| first touch, CRC, RLE1, fallback | 0 | 0 | argued | SymBuf and ScanScratch of block i are dead after `front_compact` and are reused, so no new pages; output and CRC are unchanged; fallback as now |
| **sum** | **0.790** | **1.679** | | |

**Realistic transfer of the model's gross.**
- L112, the inventor's control (two Huffman chains; measured over model): 0.27-0.44.
- k_l14 scalar, interpolated at the pooled x1 live-hop L3 share of 0.416: it hides 0.4-4.9% of the partner. Net of
  the compaction's own saving (105,227 of 820,984 cycles), the model hides 24.0% of the placed Huffman time, so the
  transfer is 0.02-0.21.
- The mean of the two midpoints (0.355 and 0.111) is 0.233.

**Results.**
- **Ceiling** = 4.007 - 0.790 = **3.2 ms x1**.
  - The ceiling for any filler is 8.905 - 0.790 = 8.1.
  - Both are below the bar.
- **Realistic** = 4.007 x 0.233 - 1.679 = **-0.7 ms x1**.
  - Best case: 4.007 x 0.44 - 0.790 = +1.0.
  - Worst case: low transfer with the DRAM re-read, -5.6.
- **Replaced stages:** none is removed. The body overlaps part of block j's huffman_scan decode loop with block i's
  drain inside the chase stage, so the saving is overlap of huffman_scan under the chase. Neither stage's work goes
  away.

## 5. The held-out regime (m/n 0.2247, 4.45 B a visit)

The held-out chase is 47.12M visits per x1 of bytes x 1.099 ns x 1.086 = **56.2 ms x1-eq**. The factor 1.086 is the
model's dev/x1 cycles-a-hop ratio, 5.785 / 5.328.

- T_drain generous on held-out: 0.2691 x 56.2 = **15.1**.
- The model's gross: 0.1485 x 56.2 = 8.4.
- The held-out bar is 3% of about 590 ms x1-eq (w-feed-w-distinct.md:243), which is **17.7**.

The body is below the bar on both regimes, and so is the whole family.

## 6. Novelty, duplicate, plausibility, uncertainty

- **Recombination: true.**
  - The fill fuses the shipped chase and the shipped Huffman batch in one instruction stream.
  - Drain compaction switches at run time between instances of the already-generic
    `run_out_u16_const_bits::<BITS, L>`, after a stable permutation of the lane registers.
  - `HuffCursor` is the suspended state of an existing loop. It is not an artefact defined from reference artefacts.
  - The fact that makes it cheaper is true, but it is a scheduling fact: the drain issues 12 lanes for 1.6-5.6 live
    ones.
- **duplicate_of: b4** (the inventor's C1). It is the same co-schedule, with the same partner, cursor, SymBuf
  handoff and pairing. The placement parameter is changed: in the inventor's own model, C2 is C1's `build()` with
  `drain_only=True, compact_drain=True`, at rate 2. The compaction alone (0.51 ms model) is new against L271 and b4,
  but it is a sub-lever bounded by L271's 4.6 ms.
- **Plausibility 0.002** that a body of this shape saves 10.58 ms on x1 and held-out. Even the model-free cap for any
  drain filler is 8.9 ms x1. That cap reaches the bar only at a chase price of at least 34.7 ms x1, against the
  corrected 29.2, and with perfect overlap at zero cost.
- **Uncertainty 0.3.** The realistic value spans -5.6 to +1.0, dominated by the transfer (0.01-0.44) and the SymBuf
  re-read level (L3 or DRAM). No combination reaches the bar.
- **The inventor's composition note is weak on this route.** It suggested "a CRC or a prefetch for the block's own
  spelling" as a lighter partner.
  - Block i's output does not exist during its chase.
  - Its spelling is a separate Finish job, usually on another core.
  - Any partner is capped at T_drain, 6.9-8.9 ms x1.

## 7. Witness

All commands run from `research/explorations/paid-inversion-climb/synth/C/scripts`, with the pins above. They are
deterministic.

| command | inputs | key output |
|---|---|---|
| `python3 drainchk_replay.py` (3 s) | 16 captures | `out/drainchk_replay.json`: pooled x1 drain 0.30497 of quanta, exec/m 1.2861, 10.25 k-changes a block (max 11); dev 0.26913, 1.2378; stable compaction identical on 16/16 and on 49/49 synthetic cases (shipped refusals: two-cycles and page limit, m 192 and 1000, mirrored); swap renumbers pages on 14/16 |
| `python3 drainchk_bound.py` (14 s) | 16 captures; inventor npz for x1-b325 and dev-b25 (cross-check only) | `out/drainchk_bound.json`, `out/drainchk_levels_*.npz` (regenerated): x1-b325 L1/L2/L3 0.1144/0.5631/0.3224, agreement 0.9996; critical-path drain share pooled x1 0.2399 (L3 61), 0.2355 (5/19/104); dev 0.2330 / 0.2309; ideal-overlap caps 8.905 (quanta), 6.876 (critical path), 6.567 (model share scaled) ms x1 |
| `python3 drainchk_model.py A B C D E F G` (1 min) | inventor's levels npz, `cosched_ooo.py`, wikidata.bz2 / pic-distinct-dev.bz2 selectors | `out/drainchk_model.json`: A fused 870,823, saving 82,272 (0.1333); B 0.1337; C 0.1331; D 0.1310; E (L3 90) 0.1277; F (L3 104) 0.1149; G dev-b25 221,659 (0.1826) |
| `python3 drainchk_bound.py && python3 drainchk_model.py pool` (4 min) | checker's levels for all 16 blocks | `pool_x1`: saving 0.13722 of chase, compaction 0.01759, 9,176 batches a host; `pool_dev`: 0.14854, 0.00934; per-block x1 shares 0.1887, 0.2117, 0.0167, 0.1962, 0.0111, 0.1095, 0.1332, 0.1247 |
| `python3 drainchk_price.py` (0.1 s) | the four JSON outputs | `out/drainchk_price.json`: gross 4.007; floors 0.790; realistic costs 1.679; ceiling 3.217; any-filler cap 8.115; transfer net of compaction 0.02-0.21, mean 0.233; realistic -0.746 (best +0.973, worst -5.567); held-out cap 15.135 and gross 8.353 against a 17.7 bar |

Script SHA-256 prefixes at writing:
- `drainchk_replay.py` eb43c5afc1bee8aa
- `drainchk_bound.py` 7f94779fdbdd8a7f
- `drainchk_model.py` c0403640ca2ff1b4
- `drainchk_price.py` 1d2a4fd0f3d50032
- `cosched_ooo.py` 4d1f99128fb7ec77
- `cosched_run.py` 10495b1f56299440

A second run of `drainchk_bound.py`, `drainchk_model.py pool` (now always recomputed from scratch) and
`drainchk_price.py` reproduced every pooled row exactly (`out/log_drainchk_bound.txt`, `out/log_drainchk_pool.txt`,
`out/log_drainchk_price.txt`). The last `drainchk_price.py` change computes the k_l14 transfer net of the compaction
saving. The inventor's levels npz are `cosched_levels_x1-b325.npz` 883cc3385db1507d and `cosched_levels_dev-b25.npz`
ee42abe6fbb6b858.

## 8. Next action and refinement

- **This body: none.** STOP.
- **The family:**
  - A drain filler of any kind is capped at T_drain, 6.9 ms x1 (at most 8.9 generous). Removing the drain with
    anchors is capped by L271 at 4.6.
  - Either belongs only in a composition, and only with a partner that needs no handoff.
  - The cheapest falsifier for the cap is a native per-quantum cycle readback of the shipped chase on x1-b51 and
    x1-b325, which gives the drain's real share of chase time.
  - The cap reaches the bar only if the chase is re-priced at 34.7 ms x1 or more.
- **If C2 is ever built, two changes are needed:**
  - Gate the fill to k <= 4. x1-b216, with 56% of its 52 drain quanta at k > 4, loses in the model.
  - Force plan(j) to follow plan(i), so that SymBuf_j stays in L3.
