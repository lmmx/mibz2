# W2 distinct-residency: attributing the distinct-regime residual

Wave W2, angle "distinct-residency" (seed S3 of waves/W1/RANKING.md), 2026-12-26. Inventor. Evidence: E3 (the i9
bundle W1 used, re-read from its raw rows), E0 (exact capture and route counts), and a deterministic LRU replay of
Open's access streams at named i9 geometry (an E1-type simulation: build-free, no decoder code run, no timing).
TRAIN (x1 ord < 117) and DEV (distinct ord % 50 == 0) only. No HELD capture was read. The route census decodes the
first 1,200 blocks of the distinct corpus to their run records, and for HELD ordinals it prints only the ordinal
(s2.3). Scripts and outputs: `waves/W2/distinct-residency/` (s10).

## 0. Result

1. **Most of W1's residual is not a cost.** W1 short-context I4 put 0.48-0.54 ns a byte (2.1-2.4 ns a retained
   row) outside its count model. It got that number by multiplying a measured user-CPU ratio (1.78-1.82) by a count
   model whose per-byte price includes kernel first-touch time. The x1 count model reproduces x4's **user+sys**
   to -0.15%. Compared like for like, the residual is **0.278-0.345 ns/B**, and the model explains 68-73% of the
   distinct excess, not 58-61%.
2. **The like-for-like residual decomposes into four parts** (central, first calls / later calls):

   | part | ns/B |
   |---|---:|
   | composition: 21 refused blocks in the measured corpus run the fallback route (none is in DEV) | 0.093 [0.038, 0.111] |
   | kernel excess over x4 per byte (faults) | 0.049 / 0.016 |
   | **residency** (this replay, at the 2 MiB ten-worker L3 share) | **0.121 [0.028, 0.150]** |
   | unattributed user CPU | 0.083 / 0.099 [-0.03, +0.26] |

3. **What the angle rule says.** Residency explains **22-25%** of W1's residual as stated (5-31% across price ends).
   That is at or below the 30% line, so the residency reading of I4 is **closed**: the residual lives mostly in a
   unit mismatch, the route composition and the kernel. Against the corrected residual, residency is 35-43%, the
   largest single mechanism, but it reaches 70% under no definition at central prices.
4. **The residency excess is a function of m, not of the corpus.** x1's own 12 highest-m TRAIN blocks
   (mean m 200,124) carry +0.094 ns/B of it, against +0.121 on distinct DEV (mean m 199,784). Chase L2 misses per
   retained row are 0.390 on x1, 0.531 on x1-dense and 0.574 on distinct. They follow one capacity law,
   misses = 0.766 m - 42,548 a block, over all 36 replayed blocks. The law does not depend on page colour or on
   the L3 share.
5. **No residency family becomes a body on distinct, and none does on x1** (s6, FROZEN). The whole chase-residency
   value is 1.05 ns a row on distinct and 0.68 on x1. Both are below one radix pass over the links
   (2.9 ns a record). The families come out as follows:

   | family | net | verdict |
   |---|---:|---|
   | compact (bit-packed) links | -8.4 ms x1, -16.3 x1-eq | stop |
   | cliff overlay | ceiling 0.91 ms x1 under the frozen s4 rule | stop |
   | residency-scheduled chase | -10.3 [-59.3, +7.6] ms x1, -20.2 x1-eq | stop |
   | 2 MiB scratch pages | +3.8 ms x1 gross, -2.0 x1-eq | sub-bar, owner lever |

6. **W1 Body A (LIMIT 24 on dense blocks) stays positive on distinct at central: +1.71 x1-eq ms** [-6.35, +7.62].
   The marginal residency premium of an added wired row on dense blocks is 1.20 [0.38, 1.77] ns, and the flip
   point is p* = 1.741 ns. The sign turns negative only at the hi price end (-0.08). On x1 the body is
   +0.19 [-0.54, +0.71] ms: still sub-bar.

## 1. Inputs and the closures this angle touches

Read: README.md rules 1-9; model/MODEL.md (s1-s7 and its Corrections); model/CLOSURES.md; waves/W1/RANKING.md;
waves/W1/short-context-blocks.md with penalty.py, residual.py and ws_delta.py and their outputs;
waves/W1/alternate-factorizations.md (B1, N1-N4); map/open-route.md; model/inputs/{pic-vocab_prices.md,
pic-DECISION.md, pic-map_stops-a.md, pic-map_stops-c.md}; research/composition-probes/shared-cache-residual/README.md
(L261); the prior inversion-discovery principal notes (P9-P11, P10 Cachegrind addendum); src/open.rs:2329-2420,
src/cells_lazy.rs:15-35, src/runs/ranks.rs:84-110, src/open/out_tail_tour.rs:1606-1725.

| closure (source) | exact assumption | binding cost | reopen condition | this file |
|---|---|---|---|---|
| link entropy / residency (MODEL s6) | measured on x1: Open has 0.59 L2-missing events a run | - | - (none) | Same order: with 2 MiB frames (virtual-like indexing) the replay gives 0.354 chase L2 misses a row x m/r 1.65 = 0.584 a run on x1 from the chase alone (wiring adds about 0.1). Not reopened. The new evidence is the regime law (s4.2). |
| wiring variants (MODEL s6; pic-DECISION "aliased Links refuted: fallback liveness") | Links = Q o D^-1 is random on one side; Runs stay live until capture can refuse | band crossings 5.44% of thin runs | a ThinQ under ~128 KB a block (<= 1.1 B a retained row), amended by W1 front-fused | R2 only prices the ceiling. No aliasing is proposed. |
| traffic credit (MODEL s4, frozen) | credit only if new WS + 0.88 MiB < 2 MiB, else proportional; CPU value of a removed line ~3 cycles | - | - | Binds R2 and R4: distinct WS is ~1.84 MiB (W1 ws-delta), so there is no full credit. |
| output residency (MODEL s6) | credits unpriced; the cache model failed out of sample | - | i9 oracle H2 | Untouched (this replay prices scratch, not output eviction). |
| Residency-scheduled chase over contiguous rank slices (CLOSURES W1) | exact grid-DP crossing floor >= 0.80 of hops at 32 KiB, 0.345 at 256 KiB (distinct 0.892 / 0.547); slice-resident hop assumed 0.95 ns (0.67-1.10), park 2.0 (1.0-5.7) | crossings x park | non-contiguous or front-assigned coordinate with local hops at zero renumbering cost | R3: re-priced with the replay's residency value. The value is higher than W1 assumed, but the crossing x park term still binds. |
| Compressed permutation consumed per hop (CLOSURES W1) | >= 2 extra dependent loads, >= 8.22 i9 cycles a hop vs 5.3 | dependent loads | "exact one-dependent-load form below 4 B a row" | R1 meets that form in shape (3.69-3.75 B, one load), and loses on its own constructor. |
| Retained-set width (CLOSURES W1) | oracle per-block LIMIT priced at x1-average visit prices | construction per strip vs visit price | a body that moves w* | s6.5: the residency premium moves w* on dense blocks, toward LIMIT 16. |
| Open admission cap (L261 shared-cache-residual; owner decision 2026-12-24, docs/journal/decisions.md: no cap widening) | refused distinct blocks walk the fallback at 2-3x Open | CONSTR | owner | s2.3 counts the refused blocks. It does not reopen the cap. |
| L261's chase arithmetic | "123,000 vs 28,000 L2-sized read misses a block; at 4.45 ns about 400 of 890 ms, left open" | - | - | Its 28,000 is the first 48 x1 blocks (m about 90-100K). Against the x1 average the per-row ratio is 1.47x (0.574 / 0.390), not 4.4x. 4.45 ns is the 8-lane MLP-inclusive hop: s3.3 prices the 12-lane hop at 1.87. |
| prior inversion-discovery floors (P9.3, P11.1: gather 2.70-2.85, K-T16 1.99-2.08 ns a lookup) | any interval-walk or select price is at or above the K-T16 floor | - | change the operation | No body here adds a lookup, interval walk or select. Every hop stays the shipped single dependent link load. |

## 2. The residual, re-derived (E3)

### 2.1 Source

The source is bundle 4cc6dcbb, `git show origin/evidence:output-reuse/run-20261222T210833Z.tar.gz`, sha256
4cc6dcbb60a7ec96df621a1fb70c209d955d76cc61b716b51ba8affaa562190e. It was run on the i9-10900K at ten workers with
0.5.35 (pin de62367f). Its file is default.jsonl, arm 0, cells wikidata-x4 and wikidata-distinct-1200, with 12
first calls and 60 later calls a cell. Each call row carries user_ms and sys_ms. The script is `residual_fix.py`
and its output `out/residual-fix.txt`. All values are medians in ns per output byte.

| cell | user | sys | user+sys | faults/MB |
|---|---:|---:|---:|---:|
| x4, first calls | 1.2731 | 0.2985 | 1.5716 | 260.4 |
| x4, later calls | 1.2909 | 0.3030 | 1.5939 | 261.7 |
| distinct-1200, first calls | 2.3016 | 0.3472 | 2.6488 | 280.7 |
| distinct-1200, later calls | 2.3143 | 0.3190 | 2.6333 | 265.7 |

### 2.2 The unit mismatch

The W1 count model's x1 price is 1.5693 ns/B against x4's measured user+sys of 1.5716 (-0.15%). Its user-only part
(1.2870) is 1.1% over the measured user time. So the model is a user+sys model: MODEL s1 puts 59.2 of the 70.2 ms
of x1 first touch in the kernel.

W1 residual.py multiplied the user-only ratio (1.808 / 1.793) by this user+sys model, which gives 0.522 / 0.498.
Like for like:

| quantity (vs DEV inside the measured prefix, 19 blocks, model 2.3039) | first calls | later calls |
|---|---:|---:|
| ratio form: measured ratio x x1 model - DEV model | 0.341 | 0.289 |
| absolute: measured distinct - DEV model | 0.345 | 0.329 |
| share of the excess the model explains | 68% | 72% |
| vs all 60 DEV (model 2.3149): ratio / absolute | 0.330 / 0.334 | 0.278 / 0.318 |

The corrected residual is **0.278-0.345 ns/B**. That is 1.23-1.53 ns a retained row (0.1 ns/B = 0.442 ns a row on
the DEV prefix: n 899,932, m 203,560 a block). The DEV-prefix model (2.3039) and the all-DEV model (2.3149) differ by
0.011, so sample composition inside DEV is negligible.

### 2.3 The refused blocks (E0)

`routes/` (dr-routes, safe Rust, built on the checkout's own crate) reads the first 1,200 blocks of
`corpora/wikidata-distinct.bz2`. It classifies each with the shipped admission rules: OpenCellsOf::cap
(open.rs:2398-2420), within_cap's `m <= cap.m && ns <= cap.strips`, and Cap::dense = min(256,000, 0.27 n).

- 908 full blocks are admitted to Open (817,163,616 B).
- **21 full blocks are refused by within_cap** (18,898,744 B), at ords 3, 12, 13, 15, 33, 58, 62, 79, 81, 85, 91,
  102, 114, 254, 257, 271, 276, 277, 294, 793 and 805. On all of them m/n is 0.2701-0.3019 (over 0.27) and
  records/n is 0.156-0.177 (the OPEN_BAND).
- 252 blocks are tiny (n < 100,000; 10,115 B in all).
- 19 HELD ordinals were not analysed.

No refused block is a DEV ordinal, which is why W1 I8 found none. x4 has no refused block (L261: 233/233 take Open).

This agrees with the earlier census at pin 4d84d9448edd (its 3 extra RlePlan blocks are tiny, 1,423 B) (research/explorations/first-call-output-memory/results/
census.md): Program 97.78% of bytes, RlePlan 24 blocks 18,900,167 B (2.215%). The DEV model prices those bytes at
Open's price. Charging them at a Segmented price of 4.0 / 6.5 / 7.32 ns/B (text-x8 arm 0 in the same bundle is 100%
RlePlan at 7.16-7.32) adds **+0.038 / +0.093 / +0.111 ns/B**. L261's VM ratio (2.2% of bytes, 5.9% of one-core
block time) implies about 2.8x Open, so 0.100 ns/B, inside that range.

### 2.4 Kernel

The sys excess over x4 is +0.049 ns/B per byte on first calls and +0.016 on later calls. Faults per MB rise from
260.4 to 280.7 on first calls and from 261.7 to 265.7 on later calls. The count model's kernel term is
byte-proportional, so this excess is not in it.

## 3. The replay

### 3.1 Streams

`streams.py` builds, for each block, one worker's address trace of Open's planning and finishing streams. It uses
the capture (L, runs, C) and the exact W1 replay counts. It asserts m and the strip count against
`W1/short-context-blocks/out/replay-*.jsonl`.

- **Front.** These are SymBuf writes and reads, the literal and one bitmaps, and `q_push`: u16 rank queues in 2 KiB
  chunks of 1,008 used slots (STRIDE 1,024), one 32 B store a thin run. A chunk is taken on demand, so a run's first
  ranks go to the old chunk and the rest to the new chunk base. Strips are 12 B records.
- **Construction.** This is the Narrow arena build (16 B a node, `build`). The elimination's node touches are uniform
  over the arena with a fixed seed (an approximation, s8), and there are tape appends.
- **Seal.** Band words go to inline16 slots, and LONG words to `long`.
- **Wiring.** The queues are read in byte-major order. Targets y are sorted by (L[y], row), and each stores
  edges[rank(pred(y))] (`wire_e`, 4 B) plus a band record per band.
- **Chase.** There are 96 anchors at (root + i·m//96) % m and 12 lanes x 32 steps, step-major. Each turn makes one
  4 B link load. A finished lane keeps hopping its sentinel, as shipped. Each turn also writes a code into its
  lane's 64 B quantum batch. Each quantum end writes the page tape, 512 B pages laid backwards from the end of
  `pre`.
- **Emit.** Segments are emitted in tour order. Each code reads its u16 page entry, widths[w] and a 16 B slots[w]
  entry, LONG codes copy from `long`, and the output is written fresh with CRC tiles of 32 KiB.

Each region (input, Buffer, output) is fresh for each block. Worker scratch is reused. Pages map to pseudo-random
4 KiB frames by splitmix64, since the i9's L2 and L3 are physically indexed and the L1 index lies inside the page.
`DR_FRAMES=huge` maps 2 MiB frames instead, and `DR_FRAMES=virtual` is the identity.

### 3.2 Simulator and runs

`lru/` is a safe Rust (`#![forbid(unsafe_code)]`) three-level true-LRU simulator: write-allocate, write-back with
dirty tracking at L3, and inclusive back-invalidation (or a non-inclusive flag). Its geometries are:

- L1D 32 KiB/8 and L2 256 KiB/4 in every case;
- an L3 share of 2 MiB/16 (ten workers, MODEL s4), 4 MiB/16 or 16 MiB/16 (inclusive);
- 2 MiB non-inclusive.

`DR_TLB=1` replays the 4 KiB virtual pages through a 64-entry 4-way dTLB and a 1,536-entry 12-way STLB.

Each run replays its 12 blocks twice and discards the first pass as warm-up. There are two orders: `imm` (a block's
plan, then its finish) and `lag` (the next block's plan comes between a block's plan and its finish).

Samples:

- x1 spread: TRAIN 0, 10, ..., 110;
- x1 dense: the 12 highest-m TRAIN blocks, 24, 33, 90, 23, 94, 86, 29, 89, 93, 22, 30 and 31 (m 173,355-231,600);
- distinct: DEV 0, 150, ..., 1650.

Each run takes 18-31 s.

### 3.3 Prices (ns, ten workers; price.py)

Cycles are converted at the atlas's 4.881 GHz ten-thread clock (0.205 ns a cycle).

- **Chase turn.** The issue cost is 0.255 ns (5 instructions at 4-wide = 1.25 cycles). L2 hits are hidden under 12
  lanes: rand_hop_l2_128k 10T 3.91 / 12 = 0.33 ns, about the issue cost. An L3-hit turn adds Δ_L3 = 21.27 / 10 -
  0.255 = **1.87** [lo 0.82, hi 3.12], where rand_hop_l3_1m is a 10T single-lane latency over 10 fill buffers.
  - The lo end is (4.45 - 1.33) x 3.15 / 12: MODEL's 8-lane MLP-inclusive primitives re-spread over 12 lanes.
  - The hi end is 4.45 - 1.33 taken literally. It over-prices the x1 chase 1.4x.
  - A DRAM turn costs 8.53.
  - The 1 MiB primitive already includes dTLB misses on about 3/4 of its hops (256 pages against 64 entries).
- **Stores** (wiring, pushes, arena build, seal, pages). An L2-missing line costs 2.13 at L3 and 8.78 at DRAM
  [lo 0.61, the s4 CPU value of a line].
- **Sequential reads.** An L3 hit costs 0 and a DRAM line 0.61 [0.31, 2.13 at the hi end].
- **Dictionary reads.** These are 0 / 2.13 / 8.78 at L2 hit / L3 hit / DRAM [lo 0 / 0.61 / 2.13; hi 1.33 / 4.45 /
  8.78].
- **Arena and tape** (dependent). These are 1.02 / 4.45 / 8.78 [hi 3.91 / 21.27 / 87.83].

**Calibration (x1 sample, central):** the chase costs **1.056 ns a retained row** against MODEL s1's 1.10. Wiring
store misses cost **7.91 ms x1** against MODEL s1's "+7.63 ms backend stall on the cold links tail". Both are within
5%, and they come from two independent prices (raw latency over MLP, and the stage table).

**Validation.**

- x1 ord 0 (block 1 of the corpus, the film block) gives m 89,874, 309 rounds and 118,656 turns. That is exactly
  docs/site/stages/chase.md.
- The same block's chase makes 27,412 L2 misses (0.305 a row). The real-code Cachegrind model of L261
  (`results/cache-model.txt`, LL = 256 KiB/4, first 48 x1 blocks) gives about 28,000 a block.
- Its distinct blocks give about 123,000 a block (about 0.6 a row at m about 200K), against 0.574-0.603 here.

## 4. Measurements

### 4.1 Event densities (exact; events-*.jsonl)

| | x1 spread | x1 dense | distinct DEV |
|---|---:|---:|---:|
| mean m | 112,694 | 200,124 | 199,784 |
| m/n, r/n, S/n | 0.1252, 0.0759, 0.1214 | 0.2224, 0.1306, 0.1945 | 0.2220, 0.1316, 0.1982 |
| turns a row | 1.277 | 1.234 | 1.185 |
| steps a row | 0.102 | 0.061 | 0.070 |
| LONG visits a row | 0.0652 | 0.0521 | 0.0512 |
| links KiB (4 B a row) | 440 | 782 | 780 |

### 4.2 Misses (L3 2 MiB share, imm; out/summary.txt)

| stream (event) | x1 | x1 dense | distinct |
|---|---:|---:|---:|
| chase L1 / L2 misses a turn | 0.685 / 0.306 | 0.729 / 0.430 | 0.755 / 0.484 |
| chase L2 misses a retained row | **0.390** | **0.531** | **0.574** |
| chase L3 misses (any L3 size) | ~0 | ~0 | ~0 |
| wire_e L2 / DRAM a row | 0.0595 / 0.0263 | 0.0637 / 0.0450 | 0.0646 / 0.0439 |
| q_push DRAM a push | 0.0347 | 0.0497 | 0.0496 |
| page_r DRAM a row (imm; lag) | 0.0020; 0.0285 | 0.0063 | 0.0067; 0.0308 |
| slots L1 / L2 a code | 0.056 / 0.0077 | 0.044 / 0.0065 | 0.060 / 0.0087 |

**Per-block law (marginal.py, 36 blocks, m 78,264-231,600).** Chase L2 misses a block are 0.766 m - 42,548, or a
rate of 0.766 - 161.3 / S a row with S the links table in KiB.

- Every x1 spread block below 440 KiB is at 0.24-0.39.
- Every block above 680 KiB is at 0.47-0.60, x1-dense and distinct alike.
- Distinct sits 0.01-0.07 (mean about 0.04) above x1-dense at equal S.

**Invariances.**

- With the L3 share at 2, 4 or 16 MiB, the chase misses are unchanged. The wire_e and q_push DRAM deltas vanish
  at 4 and 16 MiB: they are the ten-worker cliff.
- With 2 MiB frames, chase L2 misses a row go from 0.390 to 0.354 on x1 (9% page-colour conflict) and from 0.574 to
  0.570 on distinct (capacity only).
- Inclusive and non-inclusive 2 MiB L3 give identical counts: no back-invalidated line was reused.

**TLB (out/tlb-summary.txt).**

- STLB misses are about 0 in both regimes (0.00036 / 0.00043 a byte, mostly the fresh output). The 6 MiB STLB
  reach covers the working set.
- Chase dTLB misses a row are 0.372 on x1 and 0.606 on distinct. They fall on the same hops as the L2 misses.

### 4.3 Priced residency excess (price.py)

The excess is (distinct miss rate per event - x1 rate) x distinct events x price, per distinct output byte, with
the event basis the count model uses for each stage. Results at L3 2 MiB, imm (out/price-L3_2M-imm.txt):

| stream | distinct, ns/B central [lo, hi] | x1 dense, ns/B |
|---|---:|---:|
| chase | **+0.0710** [+0.0284, +0.1218] | +0.0561 |
| wiring links (wire_e) | +0.0284 [+0.0007, +0.0284] | +0.0297 |
| queue pushes | +0.0136 [+0.0001, +0.0136] | +0.0138 |
| arena build | +0.0104 [+0.0003, +0.0104] | +0.0091 |
| emit reads (page_r, slots, widths, long_r) | +0.0018 | -0.0002 |
| seal stores, strips | -0.0026 | -0.0028 |
| anchors, page-tape writes | -0.0002 | -0.0002 |
| elimination arena + tape (approximate) | -0.0028 | -0.0126 |
| front reads (SymBuf, bitmaps, input) | +0.0007 | +0.0007 |
| **total** | **+0.1205 [+0.0283, +0.1504] = 25.3 x1-eq ms** | **+0.0937** |

Other geometries and orders:

| geometry, order | distinct total, ns/B |
|---|---:|
| 2 MiB, lag | 0.1069 [0.0254, 0.1174] |
| 4 MiB | 0.0666 [0.0280, 0.1062] |
| 16 MiB | 0.0665 [0.0273, 0.0993] |

The chase part does not depend on the geometry (L2 capacity). The store part (about 0.05) is the 2 MiB share's
cliff.

## 5. Attribution and the angle's decision

| residual definition | ns/B | residency share, central | across price ends |
|---|---:|---:|---:|
| W1 I4 as stated (user ratio x user+sys model) | 0.48-0.54 | **22-25%** | 5-31% |
| like-for-like (s2.2) | 0.278-0.345 | 35-43% | 8-54% |
| like-for-like minus composition and kernel | 0.118-0.291 (central 0.204) | 59% (41-102%) | 10-127% |

**Decision.** Against the residual the angle names, residency is at or below 30%, so the residency reading of I4 is
**closed**. W1's 0.51 ns/B (central) splits as follows:

| part | ns/B | share |
|---|---:|---:|
| unit mismatch | 0.17-0.21 | about 37% |
| refused-block composition | 0.093 | about 18% |
| kernel excess | 0.016-0.049 | 3-9% |
| residency | 0.107-0.121 | about 23% |
| unattributed user CPU | 0.083-0.099 | about 17%; 0.37-0.44 ns a row, about 17-21 x1-eq ms |

Where the unattributed rest can live (bounded candidates; none is measured here):

- **Huffman lookups.** Bits a symbol are 3.73 on x1 and 4.04 on distinct (50,900 and 90,100 compressed B a block
  over S/n 0.1214 and 0.1982). If the 12-bit multi-symbol table packs proportionally fewer symbols, 2.03 falls to
  about 1.93 a lookup. At huff_sym 1.449 ns that is about +0.015 [0.005, 0.03] ns/B. This is a formula estimate.
- **dTLB beyond the hop price.** Δ 0.234 dTLB misses a row x 9 cycles over 3.15-12 lanes is 0.008-0.030 ns/B, and
  most of it is already inside Δ_L3.
- **Branch mispredicts.** The elimination, seal and spelling mix changes: steps a row fall from 0.102 to 0.070 and
  LONG visits from 0.065 to 0.051. The count model's per-event prices embed x1's mispredict rates. This replay
  cannot see them.
- **L2 policy and prefetch.** The i9's L2 is not true LRU. Its streamer can partly hide the sequential streams but
  not the chase.

Page faults are in the kernel term (s2.4), not here. Of the four candidates only Huffman and the dTLB have bounds,
together at most about 0.05 ns/B. That leaves at least about 0.03-0.05 ns/B without a mechanism, until a
per-stage i9 counter run on distinct splits it (s9).

## 6. Forecast (FROZEN 2026-12-26, before any HELD read; no HELD read afterwards)

### 6.0 Conventions

- **Units.** x1 ms = ns a row x 26.567581 (MODEL m). Distinct x1-eq ms = ns a row x 12,148,478 rows x 3.8835
  / 1e6 = ns a row x 47.18 (DEV, 60 blocks, 53,996,782 B), or ns/B x 209.70.
- **Calibration.** Chase prices are calibrated: the replay price x (1.10 / replay x1 price) at each price end. That
  gives distinct **1.433 [1.318, 1.491]**, x1-dense 1.363 and x1 1.100 ns a row.
- **L2-resident floor.** A 12-lane chase with every hop an L2 hit costs turns a row x max(0.255, 3.91/12) = 0.416
  (x1) or 0.386 (distinct) ns a row.
- **Residency value** (the free ceiling of perfect link residency) is **0.684 ns a row = 18.2 ms x1** and
  **1.047 [0.932, 1.105] = 49.4 x1-eq ms** on distinct. A radix pass over m 4 B records (radix_pass_4b, 2.9 ns)
  costs 77.0 ms x1 or 136.8 x1-eq. So a residency body that pays even one ordering pass over the links loses in
  both regimes before any other cost (out/ceilings.txt).

### 6.1 R1 Bit-packed links (compact links)

1. **Signature.**
   - Input: Open's wiring.
   - Intermediate: links bit-packed at w = rank bits + code bits per block. Shipped uses u32 with BITS = 17/18
     rank bits and the rest code; w is 30 on distinct (18 + 12, D <= 4,096) and 29-30 on x1.
   - Output: the same chase and emit.
   - Replaces: the u32 links table (440 / 780 KiB).
   - Information floor: log2 m + log2 D = 17.6 + 11.4 = 29.0 bits on distinct, a 9.4% ceiling.
2. **Constructor.** Each wiring store becomes a read-modify-write of an unaligned u64 at bit offset w·i (an L1 load,
   since stores go out in near-sequential stream order, then shift, or, store). That is about 5 uops a row, 0.256 ns
   a row, **6.80 ms x1, 12.08 x1-eq**. The widths come from m (after the front) and D (after the seal), at no
   extra charge.
3. **Consumer.** Each hop adds offset arithmetic (multiply, shift, mask) on the dependent chain.
   - Over 12 lanes: 0.04 ns a row.
   - Issue-bound: 0.24 ns a row.
   - Central 0.14: **3.72 [1.06, 6.38] ms x1, 6.61 [1.89, 11.32] x1-eq.**
4. **Removed.** Under the capacity law, links shrink from 435 to 401 KiB on x1 (-0.0323 chase misses a row) and from
   791 to 741 KiB on distinct (-0.0140). Wiring DRAM lines fall by 6-8%. That is **2.09 [0.74, 3.16] ms x1, 2.37
   [0.62, 3.20] x1-eq.**
   - **Net: -8.4 [-12.4, -4.7] ms x1; -16.3 [-22.8, -10.8] x1-eq. STOP.**
5. **Traffic.** WS -34 KiB (x1) and -50 KiB (distinct). The s4 rule gives no cliff credit, since the WS stays above
   1.12 MiB.
6. **Exactness and malformed input.**
   - The packed field holds the same rank and code values, and w <= 32 always (shipped fits in 32), so the decode
     is the identity.
   - A u64 read at a bit offset needs 8 B of tail slack, which goes in the allocation (one checked build for
     exactness).
   - Every refusal is the shipped one.
7. **Closures.** It meets the "one-dependent-load form below 4 B a row" reopen shape of "Compressed permutation
   consumed per hop". It dies on its own constructor and per-hop arithmetic, because the 2-3 bits it removes are
   worth 0.05-0.08 ns a row.

### 6.2 R2 Cliff overlay (free ceiling)

1. **Signature.** Any layout that removes the wiring, queue-push and arena-build DRAM lines at the 2 MiB share
   (aliasing queues and links, overlaying arena and links). Replaces: nothing in s1's lane column.
2. **Constructor.** None feasible on the closure record. pic-DECISION records aliased Links as refuted, because Runs
   stay live until capture can refuse. A non-aliasing overlay must keep both live, which removes nothing.
3. **Consumer.** 0.
4. **Ceiling.** The lines at stake are 0.0559 DRAM lines a row (x1) and 0.0840 (distinct).
   - At the frozen s4 CPU value of 0.61 ns a line: **0.91 ms x1, 2.42 x1-eq**.
   - At the s1-calibrated 8.78 they would be 13.0 and 34.8, but s4 forbids that credit.
   - Net <= +0.91 ms x1 [0, 0.91]. **STOP.**
5. **Traffic.** It would cut the distinct cliff (+0.054 ns/B of the residency excess vanishes at 4 MiB). The WS
   stays at about 1.84 MiB + 0.88 > 2 MiB, so the frozen rule gives at most proportional credit.
6. **Exactness and malformed input.** Not applicable: no construction.
7. **Closures.** The MODEL s6 wiring-variants row and the s4 frozen credit. No new evidence escapes them.

### 6.3 R3 Residency-scheduled chase re-priced (W1 B1 form)

1. **Signature.** As W1 B1: the chase runs in phases over contiguous rank slices of the links table, and lanes park
   at slice crossings. Replaces the chase (29.2 ms x1).
2. **Constructor.** Slice bounds and park slots: 0.05 ms x1.
3. **Consumer.** New chase per row = in-slice hop + bound compare + crossing floor x park.
   - In-slice hop: the L2-resident floor above, plus an in-slice L2 miss rate of 0.15 [0, 0.25] at 256 KiB
     slices (0.05 at 128 KiB) x Δ_L3. This is UNKNOWN: the slice shares the L2 with the page tape.
   - Bound compare: 0.10 [0.05, 0.20].
   - Park: 2.0 [1.0, 5.7].

   | slices | x1 new chase, ns a row | x1 net | distinct new chase, ns a row | distinct net |
   |---|---:|---:|---:|---:|
   | 256 KiB (crossing 0.3446 / 0.5474) | 1.486 | **-10.3 [-59.3, +7.6] ms x1** | 1.861 | **-20.2 [-148.0, +23.9] x1-eq** |
   | 128 KiB (crossing 0.5721 / 0.7068) | 1.754 | -17.4 [-81.3, +1.6] | 1.993 | -26.5 [-168.8, +16.4] |

4. **Removed and net.**
   - Break-even park: 0.86-0.88 ns (x1) and 1.21-1.22 (distinct), against W1's 2.0 central and 1.0 optimistic.
   - **STOP.** The destination's optimistic corner is +7.6 (near-bar) only with a perfectly resident 256 KiB slice,
     a 0.05 ns compare and a 1.0 ns park all at once.
   - New evidence against W1: the residency value is 0.68 ns a row on x1, not W1's 0.15 (1.10 - 0.95). That raises
     the free ceiling from 4.0 to 18.2 ms x1, but the crossing x park term still consumes it.
5. **Traffic.** +~8 KiB of park slots; no structure removed; 0 B/B.
6. **Exactness and malformed input.** W1 B1's argument is unchanged. Each segment is owned by one lane or one park
   slot at a time, so each segment's code sequence is the shipped one. Every refusal (stop code, `taken != m`, pages,
   non-single cycle) is the shipped one.
7. **Closures.** It stays inside "Residency-scheduled chase over contiguous rank slices". Its reopen condition (a
   coordinate with local hops at zero renumbering cost) is not met, since renumbering costs at least one radix
   pass (s6.0).

### 6.4 R4 2 MiB pages for worker scratch

1. **Signature.** The per-worker scratch (links, queues, arena, tape) is allocated from 2 MiB pages (madvise) and
   reused across blocks. The output is untouched. Replaces: nothing; it changes the physical layout only.
2. **Constructor.**
   - One madvise per worker allocation: about 0.
   - Huge-page zeroing replaces about 512 4 KiB faults per 2 MiB per worker per call.
   - Compaction and THP availability: UNKNOWN, lo charge 0.5 ms.
3. **Consumer.** 0.
4. **Removed** (replay, DR_FRAMES=huge vs 4 KiB random frames).
   - x1: chase -0.036 L2 misses a row, wiring -0.0044 DRAM lines a row, pushes -286 lines a block: **+3.81 [0.92,
     5.01] ms x1**.
   - Distinct: chase -0.004 a row, but wiring +0.002 and pushes +611 lines a block (virtual-contiguous set mapping
     conflicts in the 2 MiB share): **-2.03 [-2.03, -0.02] x1-eq**.
   - **Net x1 +3.8 [+0.4, +5.0]: SUB-BAR.**
5. **Traffic.** It removes no structure. The B/B delta is the line counts above.
6. **Exactness and malformed input.** Output bytes are independent of page size. If madvise fails or THP is
   disabled, the result is the shipped 4 KiB layout. The FFI call is new unsafe code (B5).
7. **Closures.** The route STOP's escape (d) names page size as an owner lever. If the i9 runs THP=always, part of
   this gain is already banked: UNKNOWN.

### 6.5 W1 short-context Body A re-signed (LIMIT 24 on dense blocks)

**Premium.** marginal.py fits the residency excess against m. On the 24 replayed blocks with m > 150K, the marginal
premium of a wired retained row over the x1-average price is **p = 1.197 [0.382, 1.766] ns** at the 2 MiB share
(0.843 at 16 MiB). Other fits of the same data:

| fit | p, ns a row |
|---|---:|
| all 36 blocks | 1.029 [0.324, 1.490] |
| blocks with m < 150K | 0.723 [0.286, 1.301] |
| chase capacity law alone | 0.70 [0.31, 1.17] |

**Distinct.** Net = +5.49 - 812,142 x 3.8835 x p / 1e6 = 5.49 - 3.154 p. That is **+1.71 [-6.35, +7.62] x1-eq
ms**, positive at central. It flips at p* = **1.741** ns a row, which only the hi price end reaches (-0.08 at
1.766).

- W1's -1.67 used the unit-mismatched 2.27 ns a row, of which none is a per-row cost.
- If the unattributed 0.37-0.44 ns a row also scaled with rows, the central would be +0.4: still positive.

**x1.** The 11 L-24 TRAIN blocks are dense (m16 >= 136,479). Net = +0.52 - 139,003 x 1.9915 x p / 1e6 = **+0.19
[-0.54, +0.71] ms x1**. **SUB-BAR**, unchanged.

**Consequence for the retained-set-width closure.** On dense blocks a retained row costs about 2.17 + 1.2 ns, not
2.17. So w* (construction per strip / visit price) falls about 35% there: LIMIT 16 sits nearer the optimum on dense
blocks than W1 priced.

## 7. Invariants

| # | invariant | value | witness |
|---|---|---|---|
| I1 | residual units | W1 I4's 0.48-0.54 ns/B multiplies a user ratio by a user+sys model; like-for-like 0.278-0.345; the model explains 68-73% | `python3 residual_fix.py BUNDLE` -> out/residual-fix.txt |
| I2 | refused composition | first 1,200 distinct blocks: 21 non-HELD full blocks (18,898,744 B) refused by within_cap (m/n 0.2701-0.3019, records/n 0.156-0.177), none in DEV; +0.038-0.111 ns/B | `routes/target/release/dr-routes corpora/wikidata-distinct.bz2 1200` -> out/routes-distinct-1200.tsv |
| I3 | chase L2 capacity law | misses a block = 0.766 m - 42,548 (36 blocks, m 78K-232K); a row: x1 0.390, x1-dense 0.531, distinct 0.574; L3-share invariant; page-colour share 9% on x1, 1% on distinct | `python3 run.py ...` (s10); `python3 marginal.py`; out/summary.txt, out/summary-huge.txt |
| I4 | residency follows m, not the corpus | x1's 12 highest-m TRAIN blocks +0.094 ns/B vs distinct +0.121 at equal mean m | out/price-L3_2M-imm.txt |
| I5 | distinct residency excess | +0.1205 [0.028, 0.150] ns/B at 2 MiB (chase 0.071, wiring 0.028, pushes 0.014, arena build 0.010); 0.107 lag; 0.067 at 4/16 MiB | `python3 price.py L3_2M imm` (and lag, L3_4M, L3_16M) |
| I6 | residency budget below one ordering pass | free ceiling of perfect link residency 0.684 ns a row (18.2 ms x1) and 1.047 [0.93, 1.11] (49.4 x1-eq) < radix pass 2.9 ns a record | `python3 ceilings.py` -> out/ceilings.txt |
| I7 | marginal premium of a wired row | 1.20 [0.38, 1.77] ns on m > 150K blocks; 0.72 [0.29, 1.30] on m < 150K; applies only to bodies that change the wired table's size | `python3 marginal.py` -> out/marginal-L3_2M.txt |
| I8 | TLB | STLB misses about 0 in both regimes; chase dTLB misses 0.372 -> 0.606 a row, on the same hops as the L2 misses and inside the 1 MiB hop price | `DR_FRAMES=virtual DR_TLB=1 python3 run.py ...`; `python3 tlb.py` -> out/tlb-summary.txt |
| I9 | Body A distinct sign | +1.71 x1-eq at central; flips at p* = 1.741 ns | out/marginal-L3_2M.txt |
| I10 | replay validity | x1 ord 0: m 89,874, 309 rounds, 118,656 turns (= docs/site/stages/chase.md); 27,412 chase L2 misses vs real-code Cachegrind about 28,000; priced x1 chase 1.056 vs 1.10; wiring 7.91 vs 7.63 ms | out/events-x1.jsonl; out/price-L3_2M-imm.txt |

## 8. Counterevidence and biases

- **No MLP or prefetch in the replay.**
  - The chase's MLP is in its price (Δ_L3 over 10 fill buffers), and the calibration to MODEL's 1.10 holds.
  - The hardware streamer would hide part of the sequential streams, which are already priced near 0. It cannot
    hide the chase.
  - Bias: neutral for the chase; slightly over-priced for the sequential streams.
- **True LRU at L2.** The i9's L2 policy is not LRU. For random access over 1.7-3.5x the L2, LRU and its
  approximations give similar hit rates. Direction unknown, small.
- **Random 4 KiB frames.** These give x1 a 9% page-colour conflict share. Real allocations can be more or less
  coloured. The distinct chase is capacity-bound either way.
- **Elimination arena accesses are uniform.** The arena and tape rows (-0.003 ns/B) are approximate. The prior P10
  Cachegrind addendum put Open's elimination + seal at about 5.5K L2 misses a block on x1, a small term in both
  regimes.
- **Maximal bands.** These undercount short dictionary slots slightly (Open bands 3,549 / 5,010 vs D 1,594 / 2,666)
  in both regimes alike.
- **Not modelled:** Huffman tables, branch prediction, the output's interaction beyond the fresh stream,
  other workers' traffic beyond the fixed 2 MiB share, and finishing on another worker than the planner.
  The lag order is the stand-in for the last.
- **The 2 MiB share is a simplification** (MODEL s4). The store cliff part (about 0.05 ns/B) depends on it.
  MODEL s6 records the cache-model failure out of sample for output-residency credits. So this file prices no
  output-eviction credit.
- **The hi chase price end** (MODEL 8-lane primitives literally) over-prices the x1 chase 1.4x. It is kept only as a
  bound.
- **E3 is 0.5.35, the prices are 0.5.38.** W1's residual.py front adjustment (67.0 / 42.0) is kept as is. The
  composition and kernel terms are version-independent counts.

## 9. Next questions

1. Split the unattributed 0.08-0.10 ns/B. Run i9 per-stage counters (stage-counters, the 21-run form of #3759) on
   distinct-1200 and on x1-dense blocks: Huffman symbols a lookup, mispredicts a step, a seal and a code, and L2
   misses a hop. The test needs hardware and is a principal or owner handoff. The claim to test: x1-dense blocks
   reproduce distinct's per-row stage costs (I4 says residency does).
2. Composition beyond the prefix. The 21 refused blocks are in the first 583 ordinals of the dump (L261: 11 more in
   the next 583, none in the last 1,749). The distinct "regime" penalty measured on 1,200 blocks therefore includes
   a 0.04-0.11 ns/B route term that the cap decision (owner-closed on 2026-12-24) controls, not Open.
3. Bodies that shrink the wired table on dense blocks (contractions that do not keep links wired) earn I7's premium,
   1.2 ns a row, on top of the visit credit. Re-rank W1/W2 m-reducing bodies with it on x1's dense share: 20.9% of
   TRAIN rows sit on 14 blocks with m > 150K. Bodies that keep links wired do not earn it (MODEL correction, 1.956).
4. The in-slice residency of a 128-256 KiB slice sharing the L2 with the page tape is UNKNOWN (R3's dominant
   uncertainty after the park price). A replay of the B1 schedule through `lru/` would bound it cheaply if R3 is
   ever revisited with a sub-1 ns park.
5. Is THP enabled for the decoder's scratch on the i9 (R4's banked share)? This is an owner or i9 check, not a
   body.

## 10. Files and witness commands

All paths are relative to `research/uc-intermediate/waves/W2/distinct-residency/`, and every command runs from
there. Large traces go to `$DR_SCRATCH` (default `$TMPDIR/dr-scratch`) and are deleted
after use. Rust target dirs are inside the crates and gitignored.

| file | what |
|---|---|
| `residual_fix.py` | s2: re-derivation from bundle 4cc6dcbb -> `out/residual-fix.txt` |
| `routes/` | dr-routes, the route census of a corpus prefix (safe Rust, the checkout's crate, `moonshot` feature as the harness) -> `out/routes-distinct-1200.tsv` |
| `streams.py` | per-block access traces of Open's streams (s3.1) |
| `lru/` | dr-lru, the three-level LRU simulator (safe Rust) |
| `run.py` | trace + replay driver -> `out/replay-TAG-ORDER.tsv`, `out/events-TAG.jsonl` |
| `summarize.py` | misses per event per stream -> `out/summary.txt`, `out/summary-huge.txt` |
| `price.py` | s4.3 pricing -> `out/price-{L3_2M-imm,L3_2M-lag,L3_4M-imm,L3_16M-imm}.txt` |
| `marginal.py` | s6.5 marginal premium and Body A sign -> `out/marginal-{L3_2M,L3_16M}.txt` |
| `ceilings.py` | s6 forecast arithmetic -> `out/ceilings.txt` |
| `tlb.py` | s4.2 TLB replay summary -> `out/tlb-summary.txt` (counts in `out/replay-{x1,distinct}tlb-imm.tsv`) |

```
# bundle (E3); DR_SCRATCH is any scratch directory outside the repository
git -C /home/user/mibz2 show origin/evidence:output-reuse/run-20261222T210833Z.tar.gz > $DR_SCRATCH/run.tgz
sha256sum $DR_SCRATCH/run.tgz   # 4cc6dcbb60a7ec96df621a1fb70c209d955d76cc61b716b51ba8affaa562190e
mkdir -p $DR_SCRATCH/bundle/x && tar xzf $DR_SCRATCH/run.tgz -C $DR_SCRATCH/bundle/x
python3 residual_fix.py $DR_SCRATCH/bundle/x/run-20261222T210833Z > out/residual-fix.txt
# route census (E0)
CARGO_TARGET_DIR=$PWD/routes/target cargo build --release --manifest-path routes/Cargo.toml
./routes/target/release/dr-routes /home/user/mibz2/corpora/wikidata-distinct.bz2 1200 > out/routes-distinct-1200.tsv
# replay
CARGO_TARGET_DIR=$PWD/lru/target cargo build --release --manifest-path lru/Cargo.toml
python3 run.py x1 imm 0 10 20 30 40 50 60 70 80 90 100 110
python3 run.py x1 lag 0 10 20 30 40 50 60 70 80 90 100 110
DR_TAG=x1dense python3 run.py x1 imm 31 30 22 93 89 29 86 94 23 90 33 24
python3 run.py distinct imm 0 150 300 450 600 750 900 1050 1200 1350 1500 1650
python3 run.py distinct lag 0 150 300 450 600 750 900 1050 1200 1350 1500 1650
DR_FRAMES=huge DR_TAG=x1huge python3 run.py x1 imm 0 10 20 30 40 50 60 70 80 90 100 110
DR_FRAMES=huge DR_TAG=distincthuge python3 run.py distinct imm 0 150 300 450 600 750 900 1050 1200 1350 1500 1650
DR_FRAMES=virtual DR_TLB=1 DR_TAG=x1tlb python3 run.py x1 imm 0 10 20 30 40 50 60 70 80 90 100 110
DR_FRAMES=virtual DR_TLB=1 DR_TAG=distincttlb python3 run.py distinct imm 0 150 300 450 600 750 900 1050 1200 1350 1500 1650
# pricing
python3 summarize.py x1:x1:imm dense:x1dense:imm dist:distinct:imm x1lag:x1:lag distlag:distinct:lag > out/summary.txt
python3 price.py L3_2M imm > out/price-L3_2M-imm.txt     # also: L3_2M lag, L3_4M imm, L3_16M imm
python3 marginal.py L3_2M > out/marginal-L3_2M.txt
python3 ceilings.py > out/ceilings.txt
python3 tlb.py > out/tlb-summary.txt
```
