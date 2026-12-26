# W2 spi--check: integrated adversarial check of separator-parse inversion (SPI)

Angle: independent re-measurement, composition, exactness and malformed-input check of the SPI family for c = ','.
I rebuilt the best constructor kernels in fresh target directories under this angle's directory, reproduced their
Cachegrind counts on the same TRAIN blocks and then on a larger TRAIN sample, re-converted them with my own stated
formula, and composed the best constructor (spi-forest-kernel B1: merge3 + dfs2) with the checked consumer
(spi-consumer, spelling B). I froze the forecast and only then ran HELD and an adversarial malformed set.

## 0. Verdict

| body | reproduced | checked constructor x1 ms | checked net x1 ms, central [lo, hi] (1.3x on added work) | held-out net (frozen prices) | exact | malformed-safe | verdict |
|---|---|---:|---:|---:|---|---|---|
| **B1 run-forest DFS (merge3 + dfs2), as shipped by the inventor** | yes, identical Ir/miss/branch counts | 386.54 [218.82, 548.01] | **-422.72 [-652.41, -105.79]** | x1 -418.9; distinct -689.0 | yes: 233/233 x1 and 119/119 distinct, composed and consumer-checked | **no**: out-of-bounds arena write on valid blocks, one inside Open's r/n admission band (s6.2) | **stop** |
| B1 with this checker's arena guard (fk2) | (guard priced by E1) | 393.16 [219.65, 557.94] | **-431.33 [-665.32, -106.62]** | x1 -427.5; distinct -699.2 | yes (byte-identical files on every corpus block) | yes on all 27 adversarial cases | **stop** |
| K-iii cell DFS (spi-cell-kernel best schedule) | Ir, D1, L2, branches exact; L3 0.0143 vs 0.0050 | 552.8 [285.2, 871.1] | -638.8 [-1072.5, -172.2] | not run (stop on TRAIN) | inventor's E0 | controlled fallbacks on the cases probed | **stop** |
| K-ii, K-floor, B2, B3 (inventor arguments) | not rebuilt | above K-iii or above 77.05 by the inventors' own floors | negative | - | - | - | **stop** (argument accepted, s8) |
| checked consumer (spelling B), as a ceiling | composed with B1 output | 0 (no constructor) | ceiling 79.78 at a free constructor | - | exact on every composed block | controlled refusals; one E1-port dispatch gap (s6.3) | needs a constructor <= 53.83 ms x1; none exists |

**No SPI body is native-lane admissible.** Admission needs checked central >= 9.80 ms x1, i.e. a constructor of at
most **53.83 ms x1** all-in at the checked consumer (77.05 at 1.0x). The best measured constructor is 7.3x that.

**Binding cost (closes the family as built).** The forward construction does >= 1.838 r events (28.58 M x1), each a
dependent access into run tables of 510 KiB (records) + 317 KiB (edges) that miss L1 at 0.78 and L2 at 0.39 per
event. Measured instruction issue alone (73.6 Ir an event after removing the statistics counters, 57.4 Ir a run for
the merge) prices **153.4 ms x1 at a perfect 4-wide, zero-miss, zero-mispredict machine**, 2.0x the 77.05 budget and
2.85x the 53.83 admission line. The idealised floor (merge at a 22-Ir floor, walk at 25 Ir, zero mispredicts, misses
at lo-bound prices of 1.10 an L2 miss and 8.0 an L3 miss) is 80.4 ms on the 24-block sample, also above 77.05. Reopen condition in s8.3.

## 1. Inputs, sources, pins

- Captures via `tools/blocks.py` (UC_DATA). TRAIN x1 ord < 117 (117 blocks), DEV distinct ord % 50 == 0 (60),
  HELD x1 ord >= 117 (116), HELD distinct ord % 50 == 25 (59). Census `census/out/base-x1-all.tsv`,
  `base-distinct-all.tsv` (m read for the held-out scale only after the freeze).
- Frozen MODEL prices: cycle 0.2048 ns, mispredict 3.65 ns, L2 gather (MLP) 1.33, L3 (MLP-inclusive) 4.45, DRAM
  dependent hop 87.8, radix pass 2.85-4.1 a record, line CPU value ~3 cycles (0.61 ns); s3: 1.3x bookkeeping margin
  on added work, 0.88 composition on removed when stacked, rule 4 spelling basis; s4 traffic credit rule.
- Removed (spi-consumer, rule-4 basis) 110.42 [106.22, 131.32]; checked consumer 23.57 [18.29, 35.55]. Bar 9.80.
- Source pins (`spi--check/out/source-pins.txt`, sha256):
  - forest kernel `8f6261c6...cf86f3` (= my pristine copy `fk0/`);
  - consumer `f0cb84fd...a98647` (my copy `ck/` after the s6.3 dispatch addition: `c97de469...`);
  - cell kernel `2294f204...813e` (= `cellk0/`);
  - `fk/` = fk0 + a line-split macro (`atc!`, the chain-path record load on its own source line, identical code) + an
    `xport` mode writing the consumer's SPI1 file: `9396fde2...`;
  - `fk2/` = fk + the arena guard of s6.2 + a high-water statistic: `1cf7b2d2...`.
- Every crate is built inside its own directory with its own CARGO_TARGET_DIR, release, no PGO, x86-64 (AVX2
  allowed). Package names were renamed (`spi-check-*`) so nothing collides with the inventors' target dirs.

## 2. E1 method and my conversion formula

Cachegrind: `--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64`, run twice, with
`--LL=262144,4,64` (gives L2 misses) and `--LL=2097152,16,64` (gives L3 misses at a ten-worker share). ROI = the
measured functions only (`merge3`, `dfs2`, `roots`), parsed independently by `tools/cg_parse.py` (per-function totals
and per-source-line totals for dfs2).

Per event (dfs2) and per run (merge3), in ns:

- **issue** = (Ir - stats Ir) / 4 x 0.2048. The 2.64 Ir an event of statistics counters inside dfs2 (covered,
  events, chain, frames) are removed in the central and kept in hi.
- **mispredict** = Bcm x 3.65.
- **dfs2 chain-path record loads** (the `rec[c.kb]` load of the single-child fast path: a dependent pointer chase,
  MLP 1): D1 miss/L2 hit 2.87 (14 cycles), L3 hit 14.0 (the MODEL 4.45 is MLP-inclusive over ~3.15 lanes), DRAM 87.8.
- **other dfs2 loads** (independent within a frame): 1.33 / 4.45 / 27.9 (87.8 / 3.15).
- **merge3 streams** (sequential, prefetched): L3 hit 0.61, DRAM 18.9 (64 B at a 3.39 GB/s worker share).
- **LL write misses**: 0.61 a line.
- lo: issue x 0.85 (fusion), mispredicts x 0.6, chain loads at MLP prices, other loads at 0 / 1.10 / 8.0, writes 0,
  merge streams 0. hi: checked-build Ir and Bcm, every load at dependent latency, writes 4.45, merge 1.33 / 4.45 / 39.7.

**Bias directions.** Cachegrind has no MLP, no prefetcher and no out-of-order overlap: its miss counts are exact for
its geometry, and pricing them at MLP-inclusive prices is optimistic for the dependent chain path (hence the MLP-1
prices there). Ir/4 is slightly pessimistic (macro-fusion) and optimistic for latency-bound loops (a dependent chain
cannot retire 4 a cycle): the chain loop runs ~20 Ir a step, and its 4-wide issue price of 1.02 ns a step only equals
the L1 load-to-use latency (~5 cycles) and is far below an L2-hit chain step (14 cycles). One process with no output stream: the LL
counts are a lower bound for a ten-worker machine. LL = 2 MiB at 16 ways with ASLR makes small L3 counts noisy (K-iii).
VM timings were not used for any price.

## 3. (a) Reproduction and measurement audit

### 3.1 Counts reproduced (inventor's blocks x1 0 37 73 90, pristine fk0)

| function | unit | Ir [checked build] | Bcm | D1mr | L2mr | L3mr | inventor |
|---|---|---:|---:|---:|---:|---:|---|
| merge3 | run | 57.69 [61.58] | 0.1655 | 0.1879 | 0.1850 | 0.0467 | identical (total Ir 17,706,664) |
| dfs2 | event | 78.02 [100.00] | 0.6284 | 0.7867 | 0.4276 | 0.0363 | identical (total Ir 44,950,378) |

The inventor's conversion reproduces exactly (9.52 ns an event, 5.06 ns a run). K-iii (blocks 17 99 76 47, rep 3):
Ir 153.61 a cell, D1 1.053, L2 0.605, Bcm 0.323 exact; L3 0.0143 against the inventor's 0.0050 (small-count noise
at 2 MiB, and against the inventor).

### 3.2 Measurement-error search

| check | result |
|---|---|
| ROI leaks setup | No. A merge-only mode has no dfs2 in the profile; a REPEAT=2 run gives the same per-unit misses as the first (merge D1mr 0.1881 vs 0.1879, dfs2 0.7867 / 0.4276 unchanged): no first-touch or setup in the ROI. |
| oracle data in the kernel | No. T is loaded only for `check`; no SA, LCP, rank or anchor table is read by merge3/dfs2/roots. The run graph is built from L alone (front simulation `front_emit` -> per-byte run lists). |
| tables derived from T/SA/LCP | None. |
| allocation / zero fill / first touch | Buffers are sized once per worker and reused, so they are absent from the ROI. Real cost: arena 1 MiB and frames 256 KiB are allocated at CAP but touched only to the high-water mark (median 42 KiB, max 157 KiB x1); records and edges are fully rewritten each block (their LL write misses are in the 2 MiB run and are priced). |
| per-block fixed costs | front run-record emission (not measured: the harness's `front_emit` is a stand-in at 122.4 Ir a run; charged as the inventor's incremental 0.20 [0, 0.457] ns a run over the queue store it replaces, 3.10 [0, 7.10]; the queue pushes are not in the removed column, so this is not double-counted), roots + chunk copy 0.42 [0.42, 0.84], dictionary copies 12.8 Ir a word + arena write lines 0.92 [0.35, 3.67], word meta + raw lengths 0.86 [0.43, 1.73], composition 1.05 [0, 2.10]. |
| block-choice bias | **Found.** The inventor's four blocks have mean r 76.7K against the TRAIN mean 65.2K, and an L3 miss rate of 0.0363 an event against 0.0151 on a 24-block TRAIN sample (ord 0, 5, ..., 115). The checker's primary sample is the 24 blocks (1,596,718 runs, 2,921,098 events = 1.8294 r). This moves the inventor's figure in the body's favour, not against it. |
| latency-bound loop priced at 4-wide | **Found.** The single-child chain (0.80 r steps, ~20 Ir a step) is a dependent chase: next record address = this record's field. Its 0.594 loads an event miss D1 at 0.394, L2 at 0.199 and L3 at 0.0065 an event. Priced at MLP 1 (above), chain memory is 3.82 ns an event; at the inventor's MLP-inclusive prices it would be 1.30. |
| statistics counters in the ROI | 2.64 Ir an event, removed from the central (favours the body). |
| Cachegrind misses as a lower bound | Kept: single process, no output stream, LL 2 MiB exclusive. |

### 3.3 Checker's ledger (TRAIN, `out/price-train.txt`, FROZEN in `out/FROZEN-forecast.txt`)

24-block sample: merge3 Ir 57.44 [61.29], Bcm 0.1629, D1mr 0.1880, L2mr 0.1855, L3mr 0.0185, L3mw 0.1906 a run;
dfs2 Ir 76.22 [97.88], Bcm 0.5882, D1mr 0.7790, L2mr 0.3933, L3mr 0.0151, L3mw 0.0229 an event (chain path: D1
0.3943, L2 0.1986, L3 0.0065; other loads: D1 0.3846, L2 0.1947, L3 0.0086).

- merge3: **4.10 [2.86, 6.05] ns a run** (issue 2.941, mispredict 0.595, stream memory 0.451, writes 0.116).
- dfs2: **11.07 [6.06, 15.34] ns an event** (issue 3.767, mispredict 2.147, chain memory 3.819, other memory 1.322).
- E0 TRAIN (this checker's run of the checked build, 117/117 exact): r 7,632,909, events 14,031,293 = 1.8383 r,
  chain 0.8002 r; x1 scale 2.0371 (26,567,581 / 13,042,101 m rows): runs 15.549 M, events 28.583 M,
  raw pieces 1.577 M, words 0.863 M.

| constructor term (x1 ms) | central [lo, hi] |
|---|---:|
| front: row-order run list + per-byte run records (inventor estimate, accepted) | 3.10 [0.00, 7.10] |
| merge3 run graph | 63.80 [44.41, 94.13] |
| roots + chunk copy | 0.42 [0.42, 0.84] |
| dfs2 forward trie walk | 316.39 [173.21, 438.44] |
| dictionary copies + arena write lines | 0.92 [0.35, 3.67] |
| word meta (u64 off/len) + raw lengths for the consumer | 0.86 [0.43, 1.73] |
| composition: order-free wiring (pieces in walk order; range + sum guards), 0.665 [0, 1.33] ns a piece | 1.05 [0.00, 2.10] |
| **total (frozen)** | **386.54 [218.82, 548.01]** |
| post-freeze safety term: arena guard (s6.2), 0.232 [0.029, 0.347] ns an event | 6.62 [0.83, 9.93] |
| **total, malformed-safe** | **393.16 [219.65, 557.94]** |

If the order-free wiring guard is not accepted, a 1.577 M-record radix pass at 2.85-4.1 ns replaces the 1.05:
4.49 [4.49, 6.47] (immaterial).

Net (removed 110.42 [106.22, 131.32], consumer 23.57 [18.29, 35.55]):
- 1.0x: 110.42 - 23.57 - 386.54 = **-299.69**.
- checked central = removed - 1.3 x (consumer + constructor) = **-422.72**; lo = removed_lo - 1.3 x (cons_hi + con_hi)
  = -652.41; hi = removed_hi - cons_lo - con_lo = -105.79. With the guard: -431.33 [-665.32, -106.62].
- 0.88 on removed (if stacked with another body): -312.94.
- Budgets: all-in constructor <= 77.05 (1.0x; 86.85 - 9.80) and <= **53.83** (checked, (110.42 - 9.80) / 1.3 - 23.57).
- Bounds: issue alone 153.4 ms; walk memory alone at MLP-inclusive prices for every miss 74.8 ms; chain-path L3/DRAM
  misses alone at idle dependent latency (8.8 / 87.8) 64.6 ms. Inventor-style zero-mispredict floor re-derived on
  the 24 blocks 80.4 ms (inventor 85.7 on 4 blocks); the same floor with the chain path at idle dependent latency
  and no merge mispredicts 132.8 ms.
- DEV distinct (0, 700, 1500): events 2.082 r, dfs2 Ir 86.6, Bcm 0.845, L2 0.456, L3 0.0659 -> 15.05 ns an event;
  merge3 5.50 ns a run; constructor 23.04 ns per Open visit against the consumer's distinct net of 1.794 (cost map
  2.327) ns per Open visit.

## 4. (b) Composition with the checked consumer

- Constructor -> consumer interface: `fk xport` writes the consumer's `SPI1` file (header n, V, root, npieces, D,
  Lambda, final_n, crc, g1, law_ok; pieces u32x4 (dom, img, w, code) sorted by dom; D + 1 word offsets; dictionary
  bytes). The pieces leave dfs2 in walk order (3,634.5 inversions a TRAIN block); xport sorts them by dom for the
  E1 consumer, and the ledger charges the order-free wiring instead (above).
- Front run-record emission: charged as the constructor's first term (3.10 [0, 7.10]); unmeasured on a production
  front (counterevidence s9).
- RLE1: the constructor computes nothing RLE1-specific except the g1 flag (comma run >= 4 in the dictionary), which
  the consumer re-derives (`G1* refusal`); final_n and the edit path are the consumer's (its 3.02 ms is inside 23.57).
  On a synthetic block with RLE1 quartets and count bytes inside words (case 16) the composition is exact.
- Fallbacks: every refusal (admission, MAXD/CAP/FCAP, G1*, psi-cover, V < 256 or D > stop, chase) returns the block
  to Open's route; the wasted constructor work is charged on refused blocks. Refused corpus blocks: **0 of 233 x1 and
  0 of 119 distinct**, so the corpus fallback charge is 0.
- TRAIN 24 blocks: own_exact 24/24, crc(T) == manifest 24/24, consumer default and checked builds 24/24 exact
  (block 0: V 31,118, 5,308 pieces, D 2,895, Lambda 120,673, 19 RLE1 hits).

## 5. Freeze, then HELD (c)

Forecast frozen at 2026-12-26T20:53:40Z: `out/FROZEN-forecast.txt`, sha256
`1cfae921e1982ef0d0c01dc39b0335cd2968c6e27bf46ddae5d75bb55e3e5e63`, with decision rules R1-R4 (exactness on every
admitted block, refusals charged, held-out net at frozen per-unit prices, verdicts as in s0). The first HELD read
(`xport-x1-held-chk.jsonl`) is timestamped 20:53:57.

| split | blocks | constructor (checked = unchecked bytes) | own_exact | crc(T) == manifest | consumer default / checked | refused |
|---|---:|---|---:|---:|---:|---:|
| x1 HELD (ord 117..232) | 116 | 116 identical files | 116 | 116 | 116 / 116 exact | 0 |
| distinct HELD (ord % 50 == 25) | 59 | 59 identical files | 59 | 59 | 59 / 59 exact | 0 |
| fk2 (guarded) x1 all 233 | 233 | byte-identical to fk on HELD | 233 | - | 233 / 233 exact | 0 |
| fk2 distinct HELD + DEV | 119 | - | 119 | - | 119 / 119 exact | 0 |

Held-out counts and net at the frozen per-unit prices (`out/heldout.txt`), scale = 26,567,581 / sum of HELD m:

- x1 HELD: r 64,730 a block, events 1.9467 r (TRAIN 1.8383), pieces 6,657, words 3,540, Lambda 152.7 KiB; scale
  1.9643; constructor 384.5, consumer 22.63, **net 1.0x -296.7, checked -418.9, with the guard -427.5**.
- distinct HELD: r 117,886, events 2.1733 r, pieces 13,753, words 6,901, Lambda 277.5 KiB; at DEV E1 prices
  constructor 601.6 x1-equivalent = 22.65 ns per Open visit against 1.794 available; **checked -689.0 (guard -699.2)**.

## 6. (c) Malformed and edge inputs

### 6.1 Cases and outcomes (`out/malformed-fk.jsonl`, `out/malformed-fk2.jsonl`)

T = the reference decode (n psi steps from p, wrapping on p's cycle; equal rotations ordered by index). Each case
runs the checked constructor, then the unchecked one (bytes compared), then the checked consumer, 60 s timeouts.
No case timed out.

| case | input | constructor (fk = inventor dfs2) | constructor (fk2 = guarded) | consumer (checked) |
|---|---|---|---|---|
| 1 | periodic `abc,` x 1000 (1000 cycles) | ok | ok | refuse: chase |
| 2 | periodic `ab` x 2000 (no separator, V = 1) | ok | ok | refuse: V < 256 |
| 3 | one-byte `a` x 5000 (psi = identity) | ok | ok | refuse: V < 256 |
| 4 | one-byte `,` x 5000 | ok | ok | refuse: G1* |
| 5 | valid 150 KB block, one 70,000 B word (> MAXD 65,536) | refuse: MAXD | refuse: MAXD | - |
| 6 | valid 60 KB text, no `,` (one 60,000 B word) | ok | ok | refuse: V < 256 |
| 7 | random L over `ab,`, random p (5 cycles) | ok | ok | refuse: G1* |
| 8 | TRAIN block 3, one corrupt L byte (23 cycles) | ok | ok | refuse: psi-cover |
| 9 | TRAIN block 3, two L bytes of different runs swapped (16 cycles) | ok | ok | refuse: psi-cover |
| 10, 11 | TRAIN block 3 with p = 0 and p = n - 1 | ok | ok | exact |
| 12 | TRAIN block 3 with p = n | refuse: admission | refuse: admission | - |
| 13, 14 | n = 1 (`,`), n = 2 (`a,`) | ok | ok | refuse: V < 256 |
| 15 | valid text with a run of 8 commas | ok | ok | refuse: G1* |
| 16 | valid text with RLE1 quartets and count bytes in words | ok | ok | exact |
| 17 | valid text, a 900 B word visited 40 times + short words | ok | ok | exact |
| 18 | valid 300 KB text, `,` every 40,000 B (V = 9) | ok | ok | refuse: V < 256 |
| 19 | TRAIN block 3, one L byte set to `,` (23 cycles) | ok | ok | refuse: psi-cover |
| 20 | valid 100 KB uniform random bytes (r ~ n) | ok | ok | exact |
| 30-32 | valid comma-dense text (1-3 letter words over 2-4 letters), 60-120 KB | ok (arena high-water 29,346-59,730 of 65,536) | ok | exact |
| **33-35** | same, 200-300 KB | **out-of-bounds write: checked build panics (`index out of bounds: the len is 65536 but the index is 65536`, main.rs:1224/1212); unchecked build SIGSEGV (exit 139)** | refuse: CAP | - |
| **36** | **valid block inside Open's r/n admission band 1/64 <= r/n < 0.21 (n 900,000, r/n 0.122, single cycle): 200 KB of case 33's text + low-entropy filler** | **same out-of-bounds write, SIGSEGV unchecked** | refuse: CAP | - |

Without the admission guard (test switch `SPI_NO_ADMIT`), p = n panics in the checked build (index 65536 out of
bounds) and segfaults unchecked: the guard is load-bearing.

### 6.2 The arena defect in B1 and its fix

dfs2 bounds a frame with `top + 4096 > CAP` once per frame, but a frame can append more than 4096 children (every
root cell of a chunk of up to CAP/2 = 32,768 cells emits one child or more, and multi-run cells emit several). On
comma-dense valid text the root frame's children overflow the fixed 65,536-cell arena; the unchecked build writes past
the allocation. On the corpora the high-water mark is far below CAP (x1 max 10,033, p99 8,117, median 2,703; distinct
max 14,438), which is why the inventor's E0 and synthetic set did not see it.

Fix (fk2): a per-emit guard `if top + 2 > CAP { ovf = true } else { emit }` (p_split writes at most two cells), and a
refusal at the end of the frame when `ovf` is set. Measured cost (E1, same 4 blocks, fk vs fk2): +4.03 Ir, +0.99
branches and +0.0070 mispredicts an event = **0.232 ns an event = 6.62 ms x1** (lo 0.029: one fused compare-branch
per emit; hi 1.5x). Output files are byte-identical to fk on every corpus block. A refusal returns the block to
Open's route; on the corpora it never fires.

### 6.3 Consumer guards (spi-consumer E1 port)

The consumer's E1 port instantiates the chase only for bits 14-18 and panics (`bits N`, an abort, not a memory
fault) for any other V: every valid block with 256 <= V <= 8,192 aborts. I added the instantiations 9-13 and 19-20 in
my copy (`ck/`, a dispatch line each, zero cost); cases 1, 16, 17, 20 then end in exact output or the chase refusal.
The production form needs the full 1..=20 range or a refusal; no cost. Other consumer refusals are asserts with known
messages (V < 256 or D > stop, G1*, psi-cover `pieces refused`, `chase refused`) and are controlled.

### 6.4 Guards and their costs (composed body, malformed-safe)

| guard | where | what it stops | cost |
|---|---|---|---|
| admission: n in 1..=900,000, p < n | constructor entry | p = n out-of-bounds (proved load-bearing) | 0 |
| MAXD (word depth < 65,534) | chain loop and frame | path overflow; refuses words > 64 KiB (case 5) | inside measured Ir |
| CAP (arena, per emit; fk2) | dfs2 emit | arena overflow (cases 33-36) | 6.62 [0.83, 9.93] ms x1 |
| FCAP (frames) | frame push | frame-stack overflow | inside measured Ir |
| chunk length <= CAP/2 | roots | root chunk overflow | inside measured Ir |
| G1* (comma run >= 4) | consumer | RLE1 count bytes that the parse cannot represent | inside 23.57 |
| psi-cover: sum w x rawlen == n | consumer | non-single-cycle or corrupt L (cases 8, 9, 19) | inside 23.57 |
| tiling (dom ranges and sum) | consumer wiring | overlapping or missing pieces | inside 23.57 / composition term |
| V >= 256, D <= stop | consumer | tiny or degenerate parses (cases 2, 3, 6, 13, 14, 18) | 0 |
| chase single-cycle (taken == V) | consumer | periodic blocks (case 1) | inside 23.57 |
| block CRC | caller | any residual wrong byte | unchanged |
| fallback | caller | any refusal: the block runs Open's route | wasted constructor time on that block; 0 corpus blocks |

Unbounded loops: the chain loop is bounded by MAXD, the frame loop by FCAP x CAP, the chase by V; no case exceeded
its timeout.

## 7. (d) Working set and traffic (MODEL s4), `out/traffic.txt`

- B1 per block (TRAIN mean): front lists 765 + run records 510 + edges 317 + arena touched 42 (median; 157 max) +
  dictionary 167 + pieces 103 = **1,591 KiB peak** (1,129 during the walk); distinct DEV 2,974 KiB. Consumer phase
  532 + 270 handed over. Open's per-block set is ~1,464 KiB.
- s4: 1,591 + 901 (0.88 MiB output) = 2,492 KiB > 2,048 (distinct 3,875). The new set is larger than the one it
  replaces, so the removed share of the excess is 0: **no cliff miss is credited**.
- Constructor LL (2 MiB) misses x1: 0.72 M read lines + 3.62 M write lines -> >= 509 MB x1 of DRAM traffic =
  **+2.37 B/B** (x1 output 214.5 MB), a lower bound (one process, no output stream). Even with the removed OutQ16
  and wiring-edge cliff traffic credited in full (0.77 B/B, which s4 forbids here), the delta is >= +1.60 B/B against
  4.121 B/B measured and 3.39 B/B needed: the traffic direction is worse, and the traffic cap moves the wrong way.

## 8. (e) Verdicts, admissibility, closure

### 8.1 Per body

- **B1 run-forest DFS: stop.** Reproduced exactly; the checker's constructor is above the inventor's (386.54 vs 355.03
  ms x1; net 1.0x -299.69 vs the inventor's -259.4) for three reasons: the 24-block sample (better for the body), the chain path at
  MLP 1 (worse) and the statistics removal (better). Exact on every corpus block, but **not malformed-safe as shipped**
  (s6.2); the guarded form is safe at +6.62 ms. Held-out net agrees with TRAIN (x1 -418.9 vs -422.72).
- **K-iii: stop.** Re-priced from my reproduction: cells 12.66 [8.16, 19.85] ns, pre 12.27 ns a run (inventor
  15.03); constructor 552.8 [285.2, 871.1]; checked net -638.8 [-1072.5, -172.2]. Cell issue alone 224.8 ms x1.
  Controlled fallbacks on cases 5 and 36 and `tour did not close` on cases 8 and 9 (checked build, no panics).
- **K-ii, K-floor, B2, B3: stop** on the inventors' own floors (all above 77.05); not rebuilt.
- **Checked consumer: exact on B1's output; ceiling only.** Free-constructor checked net 79.78 ms x1; admission needs a
  constructor <= 53.83 ms x1 checked.
- **Native-lane admissible: none.**

### 8.2 Uncharged or estimated costs that remain

Front run-record emission is an estimate (3.10 [0, 7.10]); order-free wiring is argued, not measured (1.05, or 4.49
as a radix pass); allocation of arena/frames (1.25 MiB virtual a worker) is a one-time cost; the ten-worker LL
contention is not simulated (lower bound). None changes a verdict: the issue term alone exceeds the budget.

### 8.3 Family closure and last reopen condition

The SPI family closes for every constructor that walks the run graph forward with a per-event dependent access into
r-sized tables. The checked binding cost is: **events >= 1.838 r (28.58 M x1; 1.947 r on x1 HELD, 2.17 r on
distinct) x (73.6 Ir issued + 0.59 mispredicts + 0.39 L2 misses, 0.20 of them on a dependent chain) = 11.3 ns an
event**, against a walk budget of at most **1.02 ns an event** (53.83 - 6.35 fixed - 17.51 for a merge at a 22-Ir
floor - 0.83 cheapest guard, over 28.58 M; 1.83 ns at the 1.0x budget of 77.05).

Reopen only if one of these is shown by E1 on TRAIN, malformed-safe:
1. a forward constructor at <= ~20 instructions an event with ~0 mispredicts and L1-resident per-event state
   (records <= ~4 B a run so the walk set fits beside the consumer), merge included at <= 22 Ir a run; or
2. a constructor whose work is proportional to words or pieces, not runs: <= ~62 ns a distinct word (0.863 M x1) or
   <= ~34 ns a piece (1.577 M x1), all-in; or
3. a separator class or block regime with events <= ~0.13 r at the measured 11.3 ns an event (or proportionally
   cheaper events) and a merge at its 22-Ir floor (17.5 ms; the measured merge alone, 63.8, exceeds 53.83), with the
   consumer still at <= 23.6 ms x1 and the s4 working set under 2 MiB with the output.
Distinct blocks need, in addition, <= 1.79 ns per Open visit all-in (measured 22.65).

## 9. Counterevidence and caveats

- My central for dfs2 (11.07 ns) is above the inventor's 9.52 because of the MLP-1 chain pricing; at the inventor's
  conversion on the 24 blocks the walk would still cost ~250 ms, so the verdict does not depend on it.
- The 24-block sample is a better estimate of TRAIN than the inventor's 4 blocks and moves misses in the body's
  favour (L3 0.0151 vs 0.0363); the held-out event rate is higher than TRAIN (1.9467 vs 1.8383 r).
- Cachegrind's 2 MiB LL with ASLR gives noisy small L3 counts (K-iii L3 0.0143 vs 0.0050); this changes K-iii by
  ~0.6 ns a cell, not its verdict.
- The consumer used is the E1 port with my dispatch addition (s6.3); its HELD exactness was run both before and after
  the addition (identical results, `out/exact/compose-rerun-current-ck.txt`).

## 10. Witness commands (from `research/uc-intermediate/waves/W2/spi--check`)

```sh
# builds (each in its own target dir)
(cd fk0 && CARGO_TARGET_DIR=$PWD/target cargo build --release && CARGO_TARGET_DIR=$PWD/target/unchecked cargo build --release --features unchecked)
(cd fk  && same two builds); (cd fk2 && same two builds)
(cd ck  && CARGO_TARGET_DIR=$PWD/target cargo build --release && CARGO_TARGET_DIR=$PWD/target/checked cargo build --release --features checked)
(cd cellk0 && CARGO_TARGET_DIR=$PWD/target/u cargo build --release --features unchecked,g32 && CARGO_TARGET_DIR=$PWD/target/chk cargo build --release --features g32)
# E0 TRAIN exactness of the pristine constructor
fk0/target/release/spi-check-fk check2 x1 , 1 1 1 $(seq 0 116) > out/exact/fk0-x1-train-chk.jsonl
# E1 matrix (reproduction, ROI isolation, line split, 24-block sample, DEV), then the ledger
sh tools/e1_forest.sh; sh tools/e1_cell.sh; python3 tools/price_check.py; python3 tools/kiii_price.py
# guard price
sh tools/e1_guard.sh            # -> out/e1/guard.fk*.json, out/guard-price.txt
# freeze (done once): out/FROZEN-forecast.txt + sha256
# HELD composition (S = scratch dir)
fk/target/release/spi-check-fk xport $S/held-x1-chk x1 $(seq 117 232)
MALLOC_MMAP_THRESHOLD_=131072 ck/target/checked/release/spi-check-ck spi-b $S/held-x1-chk/*.spi
python3 tools/heldout.py; python3 tools/traffic.py
# malformed set
python3 tools/synth_check.py $S; python3 tools/synth_overflow.py $S; python3 tools/synth_admissible.py $S
FK=fk  python3 tools/malformed_run.py $S $(seq 1 20) 30 31 32 33 34 35 36 > out/malformed-fk.jsonl
FK=fk2 python3 tools/malformed_run.py $S $(seq 1 20) 30 31 32 33 34 35 36 > out/malformed-fk2.jsonl
SPI_NO_ADMIT=1 UC_DATA=$S SPI_CRC=1 fk/target/release/spi-check-fk xport $S/x synth 12   # admission guard removed: panics
```

Raw Cachegrind outputs and SPI1 files are in the scratchpad (regenerable); per-function JSON and every JSONL summary
are under `spi--check/out/`.

## 11. Next questions

- Is there a constructor whose work is per word or per piece (condition 2)? The census's 3,619 words and 6,618
  pieces a block against 65K runs are the only margin left (~18x fewer units than runs).
- Can the front itself emit the parse (a separator-aware front), so that the run graph is never built? That removes
  merge3 and the r-sized tables but must still order 1.84 r events; it would need condition 1's per-event cost.
- The inventors' synthetic sets missed the arena overflow; future constructor checks should include comma-dense
  valid text that maximises root-frame fan-out (cases 30-36 here).
