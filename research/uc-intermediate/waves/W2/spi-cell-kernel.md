# W2 angle spi-cell-kernel: an exact SPI constructor whose cell events run at sequential prices

Status: FINAL (inventor). The forecast in s8 is **FROZEN**. No HELD block was read: x1 TRAIN is ord < 117 and
distinct DEV is ord % 50 == 0. Prices come from the frozen `model/MODEL.md` and its Corrections, plus
`model/inputs/pic-vocab_prices.md` for primitives MODEL s2 names but does not tabulate. Scripts, the Rust kernel and
outputs are in `waves/W2/spi-cell-kernel/`. Nothing outside that directory and this file was edited.

## 0. Answer

**STOP.** I built an exact SPI constructor that takes run records plus p and returns Psi_X for X = {L = ','} + p,
with pieces, word ids, word lengths and dictionary bytes. Both schedules are exact on all 117 TRAIN and 60 DEV blocks,
and the measured cell price is **7.4-10.6x the kill line**.

| key | body | constructor ms x1, central [lo, hi] | net ms x1, central [lo, hi] | verdict |
|---|---|---:|---:|---|
| K-iii | depth-first trie walk over sorted node groups, path-stack dictionary (best measured schedule) | 615.8 [353.6, 800.6] | **-520.2 [-733.4, -248.8]** | stop |
| K-ii | 256 per-F-bucket queues drained in rounds, lineage-arena dictionary | 777.3 [424.8, 1010.5] | **-681.7 [-943.3, -320.0]** | stop |
| K-floor | K-iii as an idealised lean kernel (about 40 Ir a cell, 12-lane chase prices; not built) | 181.7 [127.7, 326.9] | **-86.1 [-259.7, -22.9]** | stop |
| K-i | level-synchronous sorted batches | at least one 256-way merge or radix pass a cell: >= 81.5 ms x1 for ordering alone | dominated by K-floor | stop (argued, not built) |

Cell price for ',' (E1, Cachegrind at i9 geometry, MODEL conversion):

| schedule | x1 TRAIN, 4 blocks | distinct DEV, 1 block |
|---|---:|---:|
| K-iii | **13.37 ns** | 19.26 ns |
| K-ii | **19.02 ns** | 31.22 ns |

The kill line is 1.8 ns.

The idealised floor is 3.85 [2.51, 7.63] ns a cell. Even its low end is above 1.8.

Decisive findings:

1. **Leaving the K-T16 lookup does not remove the cost that binds it.** The cell operation here does no directory
   search and no global sort:
   - It carries a run-id hint, taken from k0 or from an entry point.
   - It scans a bounded window: 0.224 skips a cell at G = 32.
   - It appends children to 256 queues (K-ii) or in place (K-iii).

   Even so, each cell makes one essentially random access into a run-record table of about 1 MiB a block, and that
   table is larger than L2:
   - L2 read misses: 0.56 a cell (K-iii) and 0.96 a cell (K-ii).
   - That is **1.03-1.76 L2-missing record reads a run**, against Open's **0.59 L2-missing events a run** for its
     whole route (MODEL s6, link residency row).
2. **Bucket grouping does not make the record segment resident, because the frontier is thin.** K-ii runs:
   - 118.9 rounds a block
   - 3,619 drains a block, 33 cells a drain on average
   - at most 8,464 cells in flight

   A bucket's record segment is reloaded on nearly every drain.
3. **The issue floor alone is at the kill line.** The essential work of a cell is about 40 instructions, which is
   2.05 ns at Ir/4. A 1.8 ns cell would need 35 or fewer instructions and no misses or mispredicts at all. The built
   kernels run 143-155 Ir a cell.
4. **The fixed terms collapse; the constructor does not.**
   - No row-to-run index is needed: hints are run ids.
   - No final piece sort is needed: the consumer wires by domain.
   - The 13 ns piece seal becomes a measured 4.3 ns piece store with word emission: 6.7 ms x1 against W1's
     20.19 + 5.44.
   - But the prepass costs at least one 256-stream pass a run (3.5 ns, 54 ms x1) because of the F-tiling merge.

   Prepass plus cells cannot fit the 85.8 ms budget: the floor's central is 181.7.

## 1. Inputs, closure rows and exact assumptions

Read:
- `README.md`, `model/MODEL.md` (frozen, with Corrections), `model/CLOSURES.md`
- `waves/W1/interval-maps.md` and its scripts, `waves/W1/RANKING.md` (seed S1), `map/open-route.md` s0
- `model/inputs/pic-vocab_prices.md`
- the prior notes: `git -C <prior> show ph:research/inversion-discovery/principal/notes.md`, P8-P12

Closure rows touched:

| row | exact binding assumption | how this angle relates |
|---|---|---|
| CLOSURES.md SPI (W1) | constructor events >= max(r, N_frag): forward 1.838 r = 28.58 M x1; fast-forward >= ~1.5 r random operations at 2.85-3.5 ns; Lambda 5.0x Open's; WS 2.2-2.5 MiB. Reopen if: work proportional to pieces or words, or per-run events at sequential vector-pass prices (<= ~0.9-1.8 ns all-in) with a WS layout that does not raise traffic | This angle tests the second reopen condition directly. It **fails**: measured 13.37-19.02 ns a cell, floor >= 2.51 ns. The row stays closed with a sharper reason (s6 I-C, I-D). |
| MODEL s6, forward band simulation (P8) / row-order prefix reuse (P10) / P8 SIMD K-T | gather-free kt16 1.99-2.08 ns a lookup (VM); reopen for a sub-2 ns lookup or fewer lookups | Not the operation used here (s3.3). It does not reopen the row. |
| MODEL s2, radix pass | 2.85-4.1 ns a record (8 B records, L2/L3) | Cells use no per-cell scatter. The **prepass** contains one unavoidable 256-stream pass (s3.2) and is charged at this price. |
| MODEL s6, link entropy / residency | Open has 0.59 L2-missing events a run | The SPI constructor alone has 1.03-1.76 a run (I-D). |
| MODEL s6, per-byte traversal | n hops x >= 1.3 ns | Not touched: cells are per run, not per byte. |
| prior P9.3 / P10.2 / P11.1 | P9.3 AVX2 gather 2.70-2.85 ns a lookup; P11.1 K-T16 1.99-2.08; P10.2 serial walk ~6 ns a step + 15-20 ns a band start | The cell step is a serial walk at run granularity, with many independent walks per group. s3.3 says why it is none of these. Its measured price (13.37 ns at Cachegrind conversion, 25 ns VM) is above all three. |

W1 numbers used (TRAIN pooled, x1 scaling 26,567,581 / 13,042,101 = 2.0371):
- consumer 31.50 [26.51, 39.05]
- removed 127.12 [106.22, 131.32]
- fixed terms 34.2: index 8.6, sort 5.44, seal 20.19
- pass budget 127.12 - 31.50 - 9.80 = **85.8 ms x1** all-in constructor

No checked consumer exists yet: `waves/W2/spi-consumer/` has no result file, so the budget stays at 85.8.

## 2. Signature

- Input: run records (st, len, byte) in row order plus p. These are the front's run tiling. As in W1, front emission
  is charged 0 +/- 4 ms x1.
- Output, all exact:
  - pieces `Piece { dom: X-rank, img: X-rank, w, wid }`
  - words `Word { off, len }`
  - dictionary bytes
  - V = |X|
  - xrank(p)
- Replaces: Open's arena, eliminate, seal, wiring, tape and chase, plus spelling per event. These are W1's removed
  127.12 [106.22, 131.32].
- Consumer: the W1 SPI consumer, 31.50 [26.51, 39.05].

Witnessed TRAIN outputs pooled over 117 blocks (`agg.py out/check-x1-train-g32.jsonl`):

| quantity | TRAIN pooled | per r | per block | x1 |
|---|---:|---:|---:|---:|
| r | 7,632,909 | | 65,239 | 15.55 M |
| V | 3,551,230 | | 30,352 | |
| cell events | 14,031,293 | 1.8383 | | 28.58 M |
| non-final cell events | 13,257,043 | | | |
| final cell events | 774,250 | | | |
| trie nodes | 9,429,522 | 1.2354 | | 19.21 M |
| words | 423,427 | | 3,619 | 0.863 M |
| word bytes (= Lambda) | 18,336,766 | | 156,724.5 (153.0 KiB) | 37.35 M |
| raw pieces | 774,363 | | 6,618.5 | 1.577 M |
| merged pieces | 762,352 | | 6,515.8 (= W1) | |

These equal W1's forward census exactly. For block 0: events 93,348 = fwd_events, nodes 63,118 = trie_nodes, raw
pieces 5,308, merged 5,253, words 2,895.

## 3. Constructor design

### 3.1 Records and derived tables, all built in sequential passes and all charged

`Rec { lfst, tgt = k0 << 8 | bucket(k0) | F_SLOW, d = st_t - lfst_t (for ',' runs: xb_t - lfst_t), sub }` is 16 B.
Records are kept in lfst order, which is byte-grouped with row order inside each byte, and are followed by 8
sentinels. psi maps F-run t, `[lfst_t, +len)`, onto L-run t, `[st_t, +len)`. So a cell at F-row y inside run t has
the image `y + d_t`.

Prepass:
- **P1 (histogram).** Per-byte rows and runs give C, the segment starts, and the entry-point segment starts.
- **P3 (counting-sort scatter by byte).** Writes rec[t].lfst.
- **P4 (row-order merge).** Walks runs in row order:
  - A monotone pointer q gives k0 = the F-run containing st_t, and a bucket pointer gives its byte.
  - F_SLOW is set if the image straddles a C boundary, or if the run holds p while L[p] != ','.
  - For ',' runs it assigns X-ranks.
  - For thick runs it emits entry points (below).
  - It pushes the root cells: each ',' run's X-interval, split at bucket boundaries, plus p's cell.

**Entry points (new).** A thick L-run (len > G) stores, for k = 1..(len-1)/G, the F-run that holds row st + kG. A
child of a piece at F-row y in run t then starts its search at `k = (y - lfst_t) >> G`: entry k, or k0 when k = 0.

| G | skips / r (TRAIN) | skip windows / r | entries / blk | KiB / blk | DEV skips / r | DEV entries / blk |
|---|---:|---:|---:|---:|---:|---:|
| none (k0 only) | 6.72 | 3.31 | 0 | 0 | 35.3 | 0 |
| 16 | 0.299 | 1.763 | 47,780 | 186.6 | 0.564 | 42,004 |
| **32 (used)** | **0.412** | **1.783** | 22,844 | 89.2 | 0.872 | 19,845 |
| 64 | 0.581 | 1.817 | 10,816 | 42.2 | 1.331 | 9,301 |

### 3.2 Why the prepass contains a 256-stream pass

Each cell has to go from an F-run, indexed in lfst order, to its L-run start st_t, which comes in row order.

- One array must therefore be indexed in byte-grouped order but hold row-order data. Building it from row-order
  input is a counting-sort scatter (P3).
- Fusing P3 into Pass 1 removes it, because Pass 1 already pushes per-byte queues.
- k0(t) still needs the 256 increasing st sequences merged against the single F-tiling. P4 does that as a row-order
  sweep with 256 write cursors into the record table. The alternative is a byte-order sweep with 256 read cursors.
  Either way it is one 256-stream pass a run, priced at the MODEL radix price of 2.85-4.1 ns.

### 3.3 Cell operation, and why it is not the K-T16 lookup or a radix scatter

A cell is (q hint, absolute F-row y, width w, origin X-rank) plus the trie node state.

1. **Locate.** A branchless 4-record window compares lfst <= y from q and repeats while all four compare true. At
   G = 32 this averages 0.97 windows and 0.224 skips a cell. There is:
   - no sampled directory
   - no 16-key gather
   - no binary search

   This is not the P11.1 K-T16 operation, which loads 16 sampled keys and selects one of them.
2. **Cut.** wp = min(w, lfst[q+1] - y). The child is (hint(t, y), y + d_t, wp), and the target byte comes from
   rec.tgt. There is no global ordering, so this is not a radix pass:
   - **K-ii** appends the child to one of 256 chunked FIFO queues, a fused push in the manner of Pass 1's Slot8
     OutQ.
   - **K-iii** appends children contiguously, grouped by target byte. That order is ascending because the parent
     group's cells are in increasing F-row order.

The data are, however, still a serial walk over a table that does not fit in L2. Group cells give independent walks
(1.49 cells a node), and K-iii's singleton nodes chain dependently. **Changing the operation removed the search, but
not the miss**: see s6 I-C.

### 3.4 Schedules

**(ii) Bucket-grouped worklist.**
- Roots go to per-byte queues. Each round drains buckets 0..255.
- A node's cells are contiguous in their queue, because they were pushed in one parent drain. Node identity is
  tracked by per-target-byte stamps.
- Dictionary: a lineage arena. The first child extends the parent buffer in place. Later children copy the prefix:
  3,617 copies and 101,368 B a block. Capacity starts at 64 B and doubles on relocation, with 314.5 relocations a
  block. The arena averages 286 KiB, with a maximum of 592 KiB.
- The ',' drain emits one word for each node and one piece for each cell.

**(iii) Depth-first.**
- A LIFO stack of node groups, whose cell regions stay on top of the stack. path[d - 1] holds the node byte.
- A ',' group emits its word (dictionary extend of path[..d], exactly Lambda bytes with one copy a word) and its
  pieces.
- Other groups produce children grouped by byte change, compact them down (stack moves 1.7368 / r), and push them in
  byte order.
- Maximum stack: 1,826 cells. Maximum depth: 849.

**(i) Level-synchronous sorted batches: not built.**
- Inside an F-bucket psi increases, so a sorted level's children form at most 256 increasing runs. Restoring sorted
  order costs a 256-way merge or a radix pass on every cell: 28.58 M x 2.85-4.1 = **81.5-117.2 ms x1 for ordering
  alone**, before any cell work, prepass or dictionary.
- The purpose of sorting is sequential record access. Levels are too thin to stream the table: about 119 rounds and
  depths up to 284 on x1, about 1K cells a level on average, against 16 K record lines a block. So most record lines
  are still touched once a level at random-miss prices.
- K-i is therefore dominated by K-floor and closed by MODEL s2 and the CLOSURES SPI row.

## 4. Exactness argument and verification

Exactness by construction:
- The cells partition the X-interval of each ',' run (plus p) by F-row.
- Each step maps the cell exactly by psi on a sub-interval of a single F-run. The cut is at lfst[q+1], and the slow
  path splits at C boundaries and at p.
- A cell ends exactly when its F-run byte is ','. Its image X-rank is then xb_t + (y - lfst_t), or xrank(p) for the
  p-final part.
- The word is the sequence of F-bytes on the path, and pieces inherit the word id of their node.

So the output is the first-return map of psi to X, with the F-bytes spelled between returns. That is Psi_X with its
return words.

Verification (`check` mode):
1. Build nxt and wid over V.
2. Require the domains to cover [0, V) with no overlap.
3. Tour V steps from xrank(p), spelling the words.
4. Require the tour to close and its output to equal T byte for byte.

Results:

| build | x1 TRAIN, K-ii / K-iii | distinct DEV, K-ii / K-iii |
|---|---|---|
| checked, stats, G = 32 | 117/117 / 117/117 | 60/60 / 60/60 |
| unchecked E1 binary | 117/117 / 117/117 | |
| checked, no stats | 117/117 / 117/117 | |
| G = 16, G = 64, G = none | 117/117 / 117/117 | 60/60 / 60/60 |

## 5. Malformed-input plan

The front's admission checks stay exactly where Open has them: invalid primary, over-cap blocks and non-single-cycle
blocks. The constructor runs only on admitted blocks.

Inside the constructor:
- All indices are bounded by the 8 sentinel records. The sentinel lfst values are n and u32::MAX, so the window
  cannot run off the table.
- The checked build is the exactness reference, and the unchecked build passes the same tour check.
- The constructor returns Err and the block falls back to Open in these cases:
  - depth > MAXD = 4096
  - arena overflow (4 MiB)
  - chunk pool exhaustion (16K chunks)
  - K-iii's stack invariant fails
- The consumer's tour check (V steps, closing at xrank(p)) is the cycle certificate. A non-single-cycle input fails
  it and falls back.

Fallback cost: the constructor time spent before the refusal plus Open's full time. TRAIN fallbacks were 0/117
(maximum depth 849 against 4096; maximum arena 592 KiB against 4 MiB). The fallback is therefore charged 0 on x1 and
is unpriced on adversarial inputs.

## 6. New invariants (TRAIN; witness in s10)

- **I-A Hint locality.** Run-id-direct hints with entry points every G rows of thick runs give 0.224 skips a cell at
  G = 32, against 3.66 a cell with k0 alone.
  - TRAIN: G = 16 gives 0.163 and G = 64 gives 0.316.
  - DEV: 0.40 a cell at G = 32, against 16.1 with k0 alone. Distinct blocks have a heavy thick-run tail.
  - Entry table: 89.2 KiB a block at G = 32.
- **I-B Frontier thinness.**
  - K-ii: 118.9 rounds a block, 3,618.9 drains a block, 119.9 K cells a block, so 33.1 cells a drain, and at most
    8,464 cells in flight (271 KiB at 32 B).
  - Depth: K-iii's maximum is 849 over all blocks, 271-284 on the sampled x1 blocks.
  - So at most 0.07 of the cells are in flight at once, and the in-flight set is spread over tens of buckets. No
    bucket-local working set survives between drains.
- **I-C Record-access miss floor (E1).**
  - K-iii: 0.605 L2 misses a cell in total, of which the record window lines account for 0.47 (`out/e1-lines.txt`).
  - K-ii: 1.278 L2 misses a cell, of which the window lines account for 0.68.
  - W1 I4 has 90.75% of psi pieces with their whole image in one next-step piece. With 0.224 skips a cell, the
    access is one essentially random line per cell in a table of r x 16 B = 1,019 KiB a block (765 KiB at 12 B).
- **I-D Per-run comparison.** The SPI constructor has 1.11 (K-iii) and 2.35 (K-ii) L2-missing accesses a run. Open's
  whole route has 0.59 L2-missing events a run (MODEL s6). The constructor alone has more L2-missing events a run than
  the route it replaces.
- **I-E Dictionary.** Path-stack DFS materialises exactly Lambda with one copy a word: 0.863 M copies and 37.35 M B
  x1. The lineage arena does 0.862 M prefix copies of 24.16 M B x1, plus 19.21 M x1 one-byte node writes.
- **I-F Issue floor.** The essential work a cell, at about 40 Ir:

  | work | Ir |
  |---|---:|
  | load the cell | 3 |
  | load the record | 3 |
  | window test | 3 |
  | cut | 3 |
  | slow test | 2 |
  | hint: shift, select, load | 8 |
  | target-byte grouping | 3 |
  | child store | 4 |
  | width loop | 5 |
  | per-node overhead (path, group push and pop, compaction) / 1.49 | ~7-10 |

  That is 2.05 [1.54, 2.56] ns at Ir/4 and 0.2049 ns a cycle. The kill line of 1.8 ns therefore needs a kernel with
  35 or fewer Ir, no misses and no mispredicts.

## 7. E1 measurements

Method:
- Crate `kern/`, release with fat LTO, one codegen unit and panic = abort, x86-64 baseline (no target-cpu).
- Measurement build: `--features unchecked,g32`. Exactness reference: the checked build `--features g32`.
- Cachegrind: `--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64`, with `--LL=262144,4,64` and then
  `--LL=2097152,16,64`.
- Modes: setup, pre (= setup + P1/P3/P4), ii (= pre + K-ii) and iii (= pre + K-iii).
- Steady state = (reps 3 - reps 1) / 2. A stage is mode minus pre, or pre minus setup.
- Blocks: x1 TRAIN ords 17, 99, 76, 47 (4 blocks, mean r 56,516, 102,820 cells a block) and distinct DEV ord 2150
  (r 126,353, 274,869 cells).

Conversion (`cgsum.py`):

```
ns = Ir/4 x 0.2049 + D1miss x 1.33 + LLmiss(256K) x 4.45 + LLmiss(2M) x 46.55 + mispredict x 3.65
```

The prices are:
- MODEL s2 L2 gather with MLP: 1.33
- L3 random, MLP-inclusive: 4.45
- `rand_hop_dram_4lane`: 46.55
- 4.881 GHz ten-worker clock: 0.2049 ns a cycle

| stage, per unit | Ir | D1 miss (read) | L2 miss (read) | L3 miss at 2 MiB | mispredict | ns, issue + d1 + l2 + l3 + br |
|---|---:|---:|---:|---:|---:|---|
| TRAIN pre, per run | 104.14 | 1.029 (0.736) | 0.935 (0.652) | 0.0623 | 0.346 | **15.03** = 5.33 + 1.37 + 4.16 + 2.90 + 1.26 |
| TRAIN K-ii, per cell | 143.52 | 2.325 (1.437) | 1.278 (0.955) | 0.0204 | 0.533 | **19.02** = 7.35 + 3.09 + 5.69 + 0.95 + 1.94 |
| TRAIN K-iii, per cell | 153.61 | 1.053 (0.998) | 0.605 (0.560) | 0.0050 | 0.323 | **13.37** = 7.87 + 1.40 + 2.69 + 0.23 + 1.18 |
| DEV pre, per run | 99.68 | 1.017 | 0.956 | 0.592 | 0.313 | 39.39 (records 1.93 MiB exceed the share) |
| DEV K-ii, per cell | 142.23 | 2.436 | 1.632 | 0.2465 | 0.536 | 31.22 |
| DEV K-iii, per cell | 155.00 | 0.949 | 0.646 | 0.1226 | 0.405 | 19.26 |

Piece emission, K-ii's ',' drain:
- 47.6 Ir, 0.44 D1 misses, 0.10 L2 misses and 0.22 mispredicts a piece
- about 4.3 ns a piece including word emission
- 6.7 ms x1 for 1.577 M pieces

Bias directions:
1. Cachegrind models no MLP. The 4.45 L3 price assumes about 3.15 lanes. At 143-155 Ir a cell the reorder window
   holds about 1.5 cells, so the true overlap is likely lower: the built kernels are **under**-priced on misses.
2. No prefetch: the input and merge streams in pre would be prefetched (pre **over**-priced). The 256-cursor
   streams would not.
3. The additive D1 + LL charge double-counts an access that misses both levels. That adds +0.80 ns a cell (K-iii)
   and +1.70 (K-ii): **over**-priced. The lo ends remove it.
4. Ir/4 assumes 4-wide sustained issue. Pointer-and-branch code sustains less: **under**-priced.
5. The sampled TRAIN blocks have r below the TRAIN mean (56.5 K against 65.2 K), so the tables are smaller:
   **under**-priced.

The kill does not depend on any of these. The issue term alone, 7.35-7.87 ns a cell, is 4.1-4.4x the 1.8 ns line.

E2 (VM, reject-only; 50 reps x 4 blocks, 9 other workers, `out/e2-vm-reject.txt`):
- pre: 12.6 ns a run
- K-ii: 23-37 ns a cell
- K-iii: 25.4 ns a cell

Both cell prices are far above the 1.8 ns line at any VM/i9 ratio near 2. This **rejects**.

## 8. Forecast (MODEL s7 form), constructor first: FROZEN

Units: x1 ms. Counts: r = 15.55 M, cells = 28.583 M, pieces = 1.577 M, words = 0.863 M and Lambda = 37.35 M B, all
x1 from TRAIN x 2.0371. W1 terms: consumer 31.50 [26.51, 39.05], removed 127.12 [106.22, 131.32]. The net uses W1's
convention:

```
net = removed - consumer - constructor
lo  = removed_lo - consumer_hi - constructor_hi
hi  = removed_hi - consumer_lo - constructor_lo
```

### K-iii (measured, best schedule)

1. Constructor:
   - **pre**: 15.03 ns a run (E1) gives **233.7**.
     - lo: front-fused P3 plus one 256-stream P4 at the radix lo price, 0.5 + 2.85 = 3.35 ns, giving 52.1.
     - hi: 1.3 x E1, giving 303.8.
   - **cells**, including dictionary (path stack), pieces, compaction and slow paths: 13.37 ns gives **382.1**.
     - lo 10.55 ns, giving 301.5: D1-only misses at 1.33, L2 misses at the 12-lane chase price of 1.10.
     - hi 1.3 x, giving 496.8.
   - Fixed terms re-derived:
     - row-to-run index: 0 (replaced by P4, inside pre)
     - final piece sort: 0 (the consumer wires by domain)
     - seal: inside cells (4.3 ns a piece, measured, inside the K-ii figure)
   - **Constructor 615.8 [353.6, 800.6].**
2. Consumer delta: +31.50 [26.51, 39.05] (W1).
3. Removed: 127.12 [106.22, 131.32].
4. **Net -520.2 [-733.4, -248.8]**.
5. Traffic: see s9. The WS does not fit, so there is no credit.
6. Exactness: s4. Malformed input: s5.
7. Closure: the CLOSURES SPI row stands (s1).
8. Witness: s10.

### K-ii (measured)

- pre as above: 233.7 [52.1, 303.8].
- cells 19.02 ns gives 543.6. lo 13.04 ns gives 372.7; hi 1.3 x gives 706.7.
- **Constructor 777.3 [424.8, 1010.5]. Net -681.7 [-943.3, -320.0].**

### K-floor (idealised lean K-iii; unbuilt, the most generous form of the angle)

Cells a cell, in ns:

| term | basis | central | lo | hi |
|---|---|---:|---:|---:|
| issue | 40 [30, 50] Ir | 2.05 | 1.54 | 2.56 |
| D1-only misses | 0.30 [0.20, 0.45] x 1.33 | 0.40 | 0.27 | 0.60 |
| L2 misses | 0.40 [0.30, 0.605] x 1.10; hi at 4.45 | 0.44 | 0.33 | 2.69 |
| L3 | | 0.23 | 0 | 0.60 |
| mispredicts | 0.20 [0.10, 0.323] x 3.65 | 0.73 | 0.37 | 1.18 |
| **total** | | **3.85** | **2.51** | **7.63** |

Cells come to **110.0 [71.7, 218.1]**.

The other terms:
- pre lean: P1 0.4 + one 256-stream P4 at 3.5 [2.85, 4.1] + entry points 0.5 = 4.4 [3.5, 5.3] ns a run, giving
  68.4 [54.4, 82.4]. The hi end adds the front's +4, giving 86.4.
- dictionary, one path copy a word: 2.5 [1.1, 10.3]
  - lo: 37.35 M B x 0.017 + 0.863 M x 0.52
  - central: 1.02 + 0.5 x 3.65 a word
  - hi: `word_copy_long_exit` 14.11 for the 84% LONG words
- pieces: 0.8 [0.5, 6.7] (hi = measured 4.3 ns a piece)
- sort: 0 [0, 5.44]

**Constructor 181.7 [127.7, 326.9] against the 85.8 budget. Net -86.1 [-259.7, -22.9].**

Kill test: the cells alone are 2.51-7.63 ns a cell, which is >= 1.8 at every end. **Killed.**

### K-i

Ordering alone is >= 81.5 ms x1 (28.58 M x 2.85), plus everything K-floor has except the cell-order locality gain.
It is dominated: **stop**.

**Pass condition (whole constructor <= 85.8 ms x1): failed by every body at every end.** The best low end is
K-floor's 127.7, and even that is with free removed-side uncertainty. Reaching 85.8 would require these at once:
- the prepass at the front-fused lo (54.4)
- a dictionary at 1.1
- cells at 1.05 ns a cell or less, below the issue floor of I-F

## 9. Working set and traffic (per block, TRAIN mean)

| structure | KiB |
|---|---:|
| records, 16 B x (r + 8) | 1,019 (12 B layout: 765) |
| entry points, G = 32 | 89 |
| input run arrays, 5 B x r; transient, dead after pre | 319 |
| K-iii stack, max | 29 |
| K-iii dictionary (Lambda) | 153 |
| pieces, 16 B | 103 |
| words | 28 |
| roots | 7 |
| **K-iii during cells** | **~1,428** |
| K-ii: pool high-water 265 + arena mean 286 (max 592) + stamps 4, on top of records, entries, pieces, words and roots | **~1,801** |

- **WS + 0.88 MiB (901 KiB) output: K-iii 2,329 KiB, K-ii 2,702 KiB, both above the 2,048 KiB L3 share.**
- 0.5.38's Open WS is about 1.43 MiB + 0.88. Under the frozen s4 rule, K-iii's excess (281 KiB) against Open's
  (about 317 KiB) earns at most a partial credit proportional to the removed share of the excess, about 0.11 of the
  cliff. Even at 10x that credit the net does not change sign, so it is left uncredited.
- DEV blocks have records alone of 1,838 KiB at r = 117.6 K, which explains the L3-miss jump in s7.
- B/B delta: not credited; the sign is adverse on distinct.

## 10. Witness commands

```
cd /home/user/mibz2/research/uc-intermediate/waves/W2/spi-cell-kernel
D=/tmp/claude-0/s/999598212557/scratchpad/uc/data
TR=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))")
DV=$(python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('distinct')[0])))")
cd kern
for v in chk:g32 u:unchecked,g32 s:stats,g32 s16:stats s64:stats,g64; do
  CARGO_TARGET_DIR=$PWD/target/${v%%:*} cargo build --release --features ${v#*:}
done
cd ..
./kern/target/s/release/spi-cell-kernel check $D x1 $TR > out/check-x1-train-g32.jsonl     # exactness + counts, 1.4 s
./kern/target/s/release/spi-cell-kernel check $D distinct $DV > out/check-distinct-dev-g32.jsonl
python3 agg.py out/check-x1-train-g32.jsonl                                               # s2/s6 counts
./kern/target/u/release/spi-cell-kernel check $D x1 $TR | grep -c '"ii_exact":true,"iii_exact":true'   # 117
./cg.sh kern/target/u/release/spi-cell-kernel x1 "17 99 76 47" t4     # E1, ~35 s; writes cg/ (delete after)
./cg.sh kern/target/u/release/spi-cell-kernel distinct "2150" d1
python3 cgsum.py t4 4 411279 226063; python3 cgsum.py d1 1 274869 126353                   # = out/e1-summary.txt
```

Recorded outputs:
- `out/check-x1-train-g{0,16,32,64}.jsonl` and `out/check-distinct-dev-g{0,16,32,64}.jsonl`. g0 is the k0-only
  first cut; its max_inflight field predates the chunk pool.
- `out/check-x1-train-unchecked.jsonl`
- `out/e1-summary.txt`
- `out/e1-lines.txt` (per-line steady-state counts)
- `out/e2-vm-reject.txt`

The Cachegrind dumps (8 MB) were deleted after summarising.

## 11. Counterevidence and caveats

- The built kernels are not instruction-lean (143-155 Ir a cell). K-floor is the answer to "what if it were". Its
  issue estimate (40 Ir) is an enumeration, not a measurement. Even at 30 Ir with 0.1 mispredicts and 12-lane miss
  prices, the cells are 2.51 ns a cell, and the prepass and dictionary alone exceed the 85.8 budget at its centre.
- The 12-lane chase price (1.10) is the most generous L3 price in the MODEL, and K-floor's lo uses it. K-iii's
  singleton nodes (1.49 cells a node) form dependent chains, and a DFS cannot give them 12 lanes without
  interleaving subtrees. Interleaving would need per-lane path buffers or a parent-pointer trie (19.21 M x1 nodes),
  so the generous price is not achievable as stated.
- Front fusion of run-record emission (W1's 0 +/- 4) is assumed in K-floor's lo. Without it, P3 adds another
  2.85-4.1 ns a run (44-64 ms x1).
- The x1 scaling uses W1's factor. The E1 blocks are smaller than the TRAIN mean, which biases the miss counts
  optimistic.
- The comma class only. W1's other censused classes have larger cell counts per visit removed, and none has a
  smaller r.

## 12. Next questions

1. The consumer side (+61.4 free-constructor ceiling) now needs a constructor that does work proportional to pieces
   or words (about 6.5 K a block), the CLOSURES row's other reopen condition. Is there an exact source of Psi_X
   pieces that does not walk runs at all? An example would be the previous block's word BWT, but cross-block reuse is
   closed (0/1,962). Another would be a front-time word parse with an ordering cost below 0.9 ns a run.
2. Could Open's own chase produce Psi_X as a by-product (record a return at each ',' visit)? The chase is already
   paid at 1.10 ns a hop, so the marginal constructor cost would be per X-visit: 7.234 M x1 at a few ns, about 15-30
   ms. The removed set would then exclude the chase and change completely: "SPI as a second-pass consumer on reuse".
   That is a different body and needs its own removed-set accounting.
3. The I-D comparison (constructor 1.11 L2-missing accesses a run against Open's 0.59 for the whole route) suggests a
   general law worth stating in CLOSURES: *any constructor that walks psi at run granularity over a run table larger
   than L2 pays at least about 0.5 L2 misses a cell, and with cells >= r that exceeds Open's whole-route residency
   cost.* A checker could test it on the W1 backward and forward forms.
