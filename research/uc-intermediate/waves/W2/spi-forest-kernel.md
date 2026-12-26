# W2 angle spi-forest-kernel: an exact SPI constructor over a run graph built by one sequential merge

Worker file, wave W2, campaign `uc-intermediate`. Inventor-only: TRAIN = x1 ord < 117 and DEV = distinct ord % 50
== 0 were read. HELD was not read. Every script asserts the split. Scripts and outputs are in
`waves/W2/spi-forest-kernel/`. Paths below are relative to that directory unless they start with `waves/` or
`model/`.

## 0. Verdict

**STOP, with a new invariant.** The angle's hypothesis holds as an *operation*:

- one sequential merge builds the run graph;
- a forward depth-first walk of the word trie then constructs separator-parse inversion (SPI) **exactly**, with
  run-id-direct transitions, no rank-to-run search on single runs, no scatter and no sort;
- the dictionary falls out of the walk's path buffer.

Exactness was measured on all 117 TRAIN and 60 DEV blocks, checked and unchecked, plus 5 synthetic adversarial
blocks.

It fails on *price*. In E1 (Cachegrind at i9 geometry, 4 TRAIN blocks, unchecked):

| phase | per unit | Ir | mispredicts | D1 misses | L2 misses | all-in, central |
|---|---|---:|---:|---:|---:|---:|
| `merge3` | run | 57.7 | 0.165 | 0.188 | 0.185 | 5.06 ns |
| `dfs2` | event | 78.0 | 0.628 | 0.786 | 0.428 | 9.52 ns |

There are 1.838 events per run, so the whole constructor costs **355.0 [131.4, 712.0] ms x1** against a pass
budget of 85.8. Net is **-259.4 [-644.8, -26.6] ms x1**.

The binding cost is not the search that K-T16 prices. It is what each event does, at 1.838 r = 28.58 M x1 events:

- **one dependent random read** of the child's record, in a table of at least 510 KiB (rec plus edges is 827 KiB a
  block);
- **about 0.4 to 0.6 data-dependent branches**;
- **at least 25 instructions**.

A zero-mispredict floor shows how much would have to go right at once. It assumes:

- 25 Ir an event;
- no mispredicts;
- L2 hits fully hidden;
- L3 hits at Open's 12-lane chase price;
- a 22-Ir merge.

Even then the constructor is **85.7 ms x1, which is the entire budget**. The only schedule tried that buys memory
overlap, 8 interleaved lanes, adds **+43 Ir and +0.755 mispredicts an event**.

Chain compression and fast-forward cannot reduce the event count. A pass-through run is stepped only **1.162 times**
on TRAIN (1.315 on DEV). So memoised jumps add 12.0% more random accesses than they remove, and pointer doubling
costs 1.69 r random gathers.

## 1. Inputs read, closure rows touched, and their exact assumptions

- **MODEL.md, frozen.** Units x1 ms, bar 9.80, conversion 0.385 / 0.322 wall per x1 ms. The TRAIN to x1 scale is
  2.0371 (26,567,581 / 13,042,101 retained rows), giving x1 runs = 7,632,909 x 2.0371 = 15.549 M. Prices from s2,
  with its Corrections:

  | item | price |
  |---|---|
  | L1 dependent load | 1.02 ns |
  | L2 random gather (MLP) | 1.33 ns |
  | L3 random gather (already about 3.15 MLP lanes) | 4.45 ns |
  | 12-lane chase hop, 442 KiB | 1.10 ns |
  | dependent DRAM hop | 87.8 ns |
  | mispredict | 3.65 ns |
  | radix pass | 2.85-4.1 ns a record |
  | removed visit, links kept wired | 1.956 ns |
  | cycle | 0.205 ns (4.885 GHz) |

  The s4 traffic credit applies only if the new working set plus 0.88 MiB stays under 2 MiB. Open's working set is
  about 1.43 MiB and its edges are 442 KiB.
- **W1 SPI** (`waves/W1/interval-maps.md` and its scripts). X = {x : L[x] = ','} + {p}. Psi_X is an interval exchange
  of [0, V) in X-rank coordinates, and V/m = 0.2723.

  | W1 figure | value |
  |---|---|
  | pieces | 0.0585 m (6,515.8/blk) |
  | words D | 3,619/blk |
  | Lambda | 153.1 KiB/blk |
  | consumer | **31.50 [26.51, 39.05]** ms x1 |
  | removed | **127.12 [106.22, 131.32]** = arena 9.8 + eliminate 21.4 + seal 10.8 + wiring 20.42 + tape 4 + chase 29.2 + spelling 31.5 |
  | fixed constructor terms | 34.2 (row-to-run index 8.6, piece sort 5.44, piece seal 20.19) |

  W1 B2 priced the targets of each run at 15.55 M x 2.85 ns plus 21.16 ms of path compression.

  **Pass budget** = 127.12 - 31.50 - 9.80 = **85.8 ms x1 all-in**. No checked consumer number existed when this file
  was frozen. The `spi-consumer` sibling was still running, so W1's consumer is used.
- **CLOSURES.md, W1 SPI row.** Binding cost:
  - constructor events >= max(r, N_frag), with forward events 1.838 r = 28.58 M x1;
  - fast-forward >= ~1.5 r random operations at 2.85-3.5 ns;
  - dictionary 5.0x Open's;
  - working set 2.2-2.5 MiB.

  **Reopen if** the constructor's work is proportional to pieces or words, or its per-run events cost sequential
  vector-pass prices (<= ~0.9-1.8 ns all-in) with a working-set layout that does not raise traffic. This angle tests
  the second clause.
- **MODEL s6.**
  - "Forward band simulation (P8), row-order prefix reuse (P10), P8 SIMD K-T": the gather-free K-T16 lookup costs
    1.99-2.08 ns on the VM; reopen only with a sub-2 ns lookup or fewer lookups.
  - "Per-byte traversal": n hops x >= 1.3 ns.

  The assumption shared by both is that each band or cell event performs one interval lookup (rank to run) at the
  measured floor.
- **Prior campaign** (principal notes P8-P12).
  - P9.3 AVX2 gather: 2.70-2.85 ns a lookup.
  - P11.1 gather-free K-T16: 1.99-2.08 ns a lookup.
  - P10.2 serial walk: ~6 ns a step plus 15-20 ns per band start (band control and mispredicts dominate).
  - P9: more lanes made the kernels slower, because they were mispredict-bound.
  - The P10 addendum is the worked Cachegrind-at-i9 conversion followed here.
- **map/open-route.md s0.** The MTF front writes no run records. Per run it makes one 32 B AVX2 store into the byte's
  OutQ16 queue (thin runs), or three u32 stores for a strip.

## 2. Objects and the construction (all exact)

The input is the L runs (start st_k, length len_k, byte b_k), in row order, and p. T is read only by the checks.

- **F-piece of run k.** F-rows [LFst_k, LFst_k + len_k), where LFst_k = C[b_k] + (total length of earlier runs of
  byte b_k). psi maps it rigidly onto L-run k: psi(j) = st_k + (j - LFst_k).
- **Run graph G.** The common refinement of the L-run partition and the F-piece partition of [0, n). There is one
  edge k -> k' per nonempty (L-run k) ∩ (F-piece k'), listed per k in row order.
  - The F-pieces in F order are the runs of byte 0 in row order, then byte 1, and so on.
  - So **one merge** of the row-order run list against the byte-major list builds G. It is sequential on every
    stream.
  - A single run (out-degree 1) is stored inline in `rec[k]`: k' (20 bits) | delta + 2^20 (21 bits) | byte | SEP
    flag | KP flag, where delta = st_k' - LFst_k'.
  - A multi run stores an offset and degree into `edges` (16 B an edge: packed child record and end row).
  - The packing is total: r <= n <= 900,000 < 2^20 and |delta| < n.
- **Cells and the forward walk.** A cell (k, a, w, o) is L-rows [a, a + w) inside L-run k, with origin X-rank o.
  - **Root cells** are the separator runs plus p's row, in X-rank order. The X-rank of a row is
    xb[k] + (row - st_k) + (p is extra and row > p).
  - **A node of the prefix trie of words** owns a row-sorted list of cells.
  - **Processing a cell** cuts it by k's out-edges. A single run needs no search. A multi run uses a fixed 8-entry
    branchless count when deg <= 8 and a branchless binary search otherwise. Each child is translated by its delta.
  - **Children concatenate in non-decreasing byte order**, because F is sorted. They stay row-sorted inside a byte,
    because psi is increasing on an F bucket. So grouping is a cut at byte changes: **no hash, no scatter, no sort**.
  - A child that lands in a separator run, or on p, is final. It becomes a piece (domain X-rank o, image X-rank,
    width, word id), and the word is the walk's path buffer, copied once into the dictionary.
  - A one-cell node in a single non-separator run takes the **chain fast path**: an inline step with no frame push.
- **Termination.** Every walk starts at an X row and stops on landing in X. It stays on its own psi cycle, which
  contains that X row, so it lands within the cycle length. A depth guard (MAXD = 65,536), an arena cap
  (CAP = 65,536 cells) and a frame cap (FCAP = 16,384) bound everything regardless of input.
- **Root chunking** for parallel lanes. Words are prefix-free, so each word's origins form one X-rank interval.
  Cutting the roots into M contiguous X-rank chunks duplicates at most M-1 words. Measured with M = 32 on block 0:
  +28 words and +0.79% events.
- **Output order.** The pieces come out in walk order, not domain order: 3,543 adjacent inversions a block. Reversing
  the word groups sequentially leaves 75 a block. W1's consumer wires each piece from a random start (8.65 ns a piece
  in W1), so it needs no order. **No final sort is charged** at central; hi charges W1's 5.44.

**Reference semantics on inputs that are not a single cycle.** A bzip2 decoder emits n bytes by following psi from p,
wrapping around p's cycle. Spelling words along X-rank(p)'s cycle of Psi_X until n bytes are written, then truncating
the last word, reproduces exactly that. p is in X, so p's cycle is always fully constructed. `check2` implements this
rule.

## 3. New invariants (E0, exact, TRAIN 117/117 and DEV 60/60 exact by spelling)

These are pooled over the split. "x1" means TRAIN x 2.0371.

| invariant | TRAIN | DEV distinct | witness |
|---|---|---|---|
| run-graph edges | **1.2188 r** (18.95 M x1) | 1.2705 r | W1 |
| single runs / multi runs | 0.9075 r / 0.0925 r holding 0.3113 r edges | 0.9021 r / 0.0979 r, 0.3684 r edges | W1, W5 |
| forward events (cell steps) | **1.8383 r** = 28.583 M x1; per block 1.446-2.136 | **2.1878 r**; per block 1.904-2.539 | W1 |
| single-run / multi-run cell steps | 1.242 r / 0.500 r | 1.370 r / 0.713 r | W1 |
| trie nodes | 1.2354 r (single-cell 1.092 r) | 1.4618 r | W1 |
| chain steps / chains / distinct chain runs | 0.8002 r / 0.2075 r / 0.6887 r | 0.8505 r / 0.2678 r / 0.6470 r | W1 |
| **chain sharing** (chain steps per distinct pass-through run) | **1.162** (per block 1.065-1.280) | **1.315** | W1 |
| **memoised jump accesses / chain steps** (distinct + chains) / steps | **1.120** (1.082-1.174) | **1.076** | W1 |
| pass-through forest depth | max 38-42, mean 4.6-5.0, p99 20-23, **6 doubling rounds, 1.63-1.78 r live element-rounds** (7 blocks) | max 41, 6 rounds, 1.65-1.71 r (2 blocks) | W2 |
| words / pieces / final cells | 0.0555 r / 0.0999 r / 0.1015 r (3,619 / 6,515.8 / 6,618 a block) | 0.0590 r / 0.1151 r | W1 |
| dictionary Lambda | 153.1 KiB/blk (37.35 MB x1) | 277.9 KiB/blk | W1, W5 |
| multi-run cell steps by run degree [2, 3-4, 5-8, 9-16, 17-64, >64] | 0.425, 0.219, 0.109, 0.056, 0.063, 0.128 | 0.329, 0.197, 0.117, 0.082, 0.041, 0.234 | W1 |
| max live arena cells | 1,977 (31 KiB) | 2,288 | W1 |
| piece emission order | 3,543 inversions a block; 75 after word-group reversal | 6,758 / 177 | W5 |
| dictionary copies (callgrind, block 0) | 12.8 Ir a word (37,023 Ir in 2,895 memcpy calls from `dfs2`) | - | E1 note |

Witnesses (from `waves/W2/spi-forest-kernel/`):

- **W1:** `./run_census.sh`, then `python3 agg_census.py out/census-x1-train-comma.jsonl` (or
  `out/census-distinct-dev-comma.jsonl`). The census builds the run graph and the forward walk in numpy and spells T
  per block (`census.py SSET , ID...`). Block 0 reproduces W1 exactly: events 93,348, trie 63,118, pieces 5,253,
  words 2,895. The full TRAIN census takes about 3 minutes with 2 processes.
- **W2:** `python3 forest_depth.py x1 , 0 37 73 90 13 61 100` and `python3 forest_depth.py distinct , 700 0`.
  Outputs: `out/forest-depth-*.jsonl`.
- **W5:** `./run_exact.sh` (the Rust kernel; see s6). Outputs: `out/exact-*.jsonl` and `out/exact-summary.txt`.

Reading the invariants:

1. The trie interior is about 22 nodes a word: 1.235 r nodes for 0.0555 r words, with a mean word of about 43 B. Any
   constructor that walks the trie pays per node, not per word.
2. Chains are barely shared. Any per-run precomputation of chain jumps touches 0.689 r distinct runs to save
   0.593 r steps, so it adds accesses (the ratio 1.120 is above 1).
3. The distinct regime is worse on every count:
   - r is 1.80x larger (117,611 vs 65,239 a block);
   - events per run are 1.19x higher;
   - Lambda is 1.82x larger.

## 4. E1 method and measurements

- **Crate.** `kernel/` (package `spi-forest-kernel`) has its own target dir (`kernel/target/`, gitignored). Release
  profile: opt-level 3, fat LTO, 1 codegen unit, panic abort. No target-cpu, no PGO.
  - Safe Rust by default. `--features unchecked` swaps hot-loop indexing for `get_unchecked`.
  - Both builds are exact on all of TRAIN and DEV.
  - Every phase is `#[inline(never)]`, and only `merge3`, `roots2` and `dfs2` (plus its memcpy calls) are counted.
    The simulated front (`front_emit`), loading and checking are excluded by function.
  - Buffers are pre-sized once per process, outside the measured functions.
- **Command:** `./run_e1.sh`. It runs `valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes
  --I1=32768,8,64 --D1=32768,8,64`, once with `--LL=262144,4,64` (L2) and once with `--LL=2097152,16,64` (ten-worker
  L3 share). Matrix: checked and unchecked builds, TRAIN blocks 0, 37, 73, 90 and DEV block 700.
  - `cgsum.py` extracts per-function totals; `linetop.py` extracts line-level mispredicts.
  - The kept outputs are `out/e1-*.json`, `out/e1-*.stdout`, `out/e1-lines-train-unc.txt` and the v1 lane
    comparison `out/e1-v1-*.json`.
  - Raw Cachegrind files are deleted after use; the script regenerates them in about 17 s.
- **Conversion** (`pricing.py`, output in `out/pricing.txt` and `out/pricing.json`), per unit:

  `ns = (Ir/4) x 0.205 + Bcm x 3.65 + (D1mr - LLmr@256K) x P_L2 + (LLmr@256K - LLmr@2M) x P_L3 + LLmr@2M x P_DRAM`

  | price | central | lo | hi | basis |
  |---|---:|---:|---:|---|
  | P_L2 | 1.33 | 1.02 | 2.87 | hi = 14-cycle dependent latency |
  | P_L3 | 4.45 | 1.10 | 8.8 | MLP-inclusive; lo = 12-lane chase; hi = 43-cycle dependent latency |
  | P_DRAM, merge (prefetchable streams) | 18.9 | 0 | 39.7 | central = 64 B at 3.39 GB/s per worker; hi = 64 B x 0.62 ns/B |
  | P_DRAM, walk | 27.9 | 8.0 | 87.8 | central = 87.8 / 3.15 lanes; lo = 87.8 / 11 lanes; hi = dependent hop |

  - Write misses are charged only at hi, as LLmw@2M x 39.7.
  - hi uses the checked build's Ir and Bcm.
  - lo is a **floor projection, not a measurement**:
    - merge: 22 Ir and 0.12 Bcm a run, streams free;
    - walk: 30 Ir and 0.40 Bcm an event, L2 hits hidden, L3 at 1.10, DRAM at 8.0.
  - Ir/4 assumes 4-wide issue. The walk is a dependent pointer chase per cell (the next record address comes from
    this record), so it is partly latency-bound, and Ir/4 is optimistic for it.

**Per-unit E1, TRAIN, 4 blocks** (306,914 runs; 576,123 events). Checked build in brackets.

| function / unit | Ir | Bcm | D1mr | LL rd miss 256K | LL rd miss 2M | D1mw | LL wr miss 256K | LL wr miss 2M | central ns |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| merge3 / run | 57.7 [61.6] | 0.165 [0.163] | 0.188 | 0.185 | 0.0467 | 0.204 | 0.204 | 0.199 | **5.06** (issue 2.96, mispredict 0.60, L3 0.62, DRAM 0.88) |
| dfs2 / event | 78.0 [100.0] | 0.628 [0.733] | 0.786 | 0.428 | 0.0363 | 0.069 | 0.039 | 0.023 | **9.52** (issue 4.00, mispredict 2.29, L2 0.48, L3 1.74, DRAM 1.01) |
| dictionary memcpy / word | 12.8 | ~0 | - | - | - | - | - | - | 0.66 |

**DEV block 700** (118,781 runs; 254,020 events):

- `merge3`: 59.1 Ir and 0.173 Bcm a run, **5.72 ns/run**;
- `dfs2`: 86.0 Ir, 0.848 Bcm, D1mr 0.754, L2 misses 0.447 and L3 misses 0.0628 an event, **11.38 ns/event**.

The constructor costs 3,600 µs a block, against 1,472 µs a block on TRAIN: **2.44x**.

**Where the walk's mispredicts come from** (`out/e1-lines-train-unc.txt`; `dfs2` total 362,038, i.e. 0.628 an
event):

| source | per event | share |
|---|---:|---:|
| chain STOP test | 0.168 | 26.7% |
| branchless-search loop for deg > 8 | 0.172 | 27.4% |
| single/multi test | 0.066 | 10.4% |
| byte-group change | 0.041 | 6.6% |
| deg <= 8 test | 0.039 | 6.2% |
| edge-loop end | 0.026 | 4.2% |
| separator/p test | 0.026 | 4.2% |
| frame single-cell test | 0.022 | 3.5% |

Chains end 0.2075 r / 1.838 r = 0.113 times an event, and multi-run steps are 0.272 an event. Both decisions are
data-dependent. Removing the search loop would leave about 0.46 an event, which is the basis for the lo assumption of
0.40.

**Lanes for memory overlap** (block 0, LL = L2, v1 walk):

| schedule | Ir/event | Bcm/event | D1mr/event | LL miss/event |
|---|---:|---:|---:|---:|
| serial | 96.2 | 0.767 | 0.688 | 0.254 |
| K = 8 lanes, M = 32 chunks | 139.5 | 1.522 | 0.872 | 0.354 |

Interleaving adds about 5.0 ns an event of issue and mispredicts to buy overlap. The walk's whole MLP-inclusive memory
term is 3.23 ns an event. This matches P9: more lanes are slower in a mispredict-bound kernel.

**E2 VM timings** (reject-only; Xeon at 2.8 GHz, load average about 6-7 from other workers;
`out/exact-*.jsonl`, `out/e2-vm-unc.txt`):

- `dfs2` best case 15.3 ns/event (checked build; median 18.2); `merge3` 7.0 ns/run.
- Clock-scaled to 4.885 GHz, that is 8.8 ns/event and 4.0 ns/run, consistent with the E1 central.
- They do not reject the central. They give no support to the lo.

## 5. Forecast (FROZEN)

These bodies are inventor-only. They are frozen here before any HELD block is read.

### B1: run-graph merge plus run-id-direct forward trie walk (the measured kernel `merge3` + `dfs2`)

1. **Signature.** Front run records (row-order run list plus per-byte run lists) and p -> run graph
   (`rec`, 8 B a run, plus `edges`, 16 B a multi-edge) -> forward trie walk -> pieces (domain X-rank, image X-rank,
   width, word id) plus dictionary (path-buffer copies) -> W1's SPI consumer.

   It replaces Open's arena build, elimination, seal, wiring, tape, chase and spelling-per-event (W1's removed set).
   It also replaces W1's fixed constructor terms:
   - there is no row-to-run index, because cells carry run ids;
   - there is no piece seal, because `dfs2` emits pieces;
   - there is no piece sort, because the consumer is order-free.
2. **Constructor (x1 ms; central [lo, hi]).**

   | term | formula | ms x1 |
   |---|---|---:|
   | front: +1 sequential 4 B row-order store, and a per-byte 8 B record replacing the 32 B queue store | 15.549 M x 0.20 [0, 0.457] ns | 3.10 [0, 7.10] |
   | run graph, `merge3` | 15.549 M x 5.06 [1.57, 14.74] ns | 78.73 [24.34, 229.20] |
   | roots and chunks | E1 Ir / 4 | 0.42 [0.42, 0.84] |
   | dictionary copies | 0.863 M words x 12.8 [8, 25.6] Ir / 4 | 0.57 [0.35, 1.13] |
   | forward walk, `dfs2` | 28.583 M x 9.52 [3.72, 16.38] ns | 272.21 [106.28, 468.29] |
   | W1 fixed terms (index, sort, seal) | absorbed; hi charges the 5.44 sort | 0 [0, 5.44] |
   | **total** | | **355.03 [131.40, 712.01]** |

   Allocations are pre-sized once per worker, so there is no zero fill per block. Guards cost one compare per frame
   push; they are included in the Ir.
3. **Consumer.** W1's SPI consumer is unchanged: **31.50 [26.51, 39.05]**. The pieces are exactly what it wires: X-rank
   domain to image, by width, with word ids into the dictionary. Lambda equals W1's (153.1 KiB a block), so W1's
   spelling term stands.
4. **Removed.** 127.12 [106.22, 131.32].

   **Net = removed - constructor - consumer = -259.41 central [lo -644.84, hi -26.59] ms x1.** Here lo = removed_lo -
   consumer_hi - constructor_hi and hi = removed_hi - consumer_lo - constructor_lo.

   For comparison, the zero-mispredict floor described in s0 gives a constructor of 85.7 ms and a net of +9.97 in the
   central form (+19.2 with removed_hi and consumer_lo). That requires every corner at once and is not a forecast.
5. **Traffic.** At the TRAIN mean r = 65,239:

   | structure | size per block |
   |---|---:|
   | front lists (12 B a run; transient merge input) | 765 KiB |
   | rec | 510 KiB |
   | multi edges | 317 KiB |
   | arena | 31 KiB |
   | dictionary and offsets | 167 KiB |
   | pieces | 103 KiB |
   | **peak during the merge** | **1,591 KiB** |
   | **during the walk** | **1,129 KiB** |

   rec plus edges is 827 KiB, against 764 KiB for W1's forest records and 442 KiB for Open's edges. The largest TRAIN
   block (r = 136,178) reaches 1,726 KiB of rec plus edges. DEV means are 2,974 and 2,148 KiB.

   Peak plus 0.88 MiB is more than 2 MiB, so **no traffic credit** (s4). The real direction is worse than Open, which
   is not priced because the net is already negative. traffic_bb_delta is 0 credited.
6. **Exactness and malformed input.** See s6.
7. **Closure rows.** Reopen clause (b) of the W1 SPI row (per-run events at <= ~0.9-1.8 ns all-in) is **missed**.
   Measured all-in is 22.57 ns a run (5.06 + 1.8383 x 9.52), 4.09x the 5.52 ns/run budget. The floor projection is
   8.4 ns a run.

   See s7 for the K-T16 and radix floors.
8. **Witness.** `kernel/` is built as in s9, then `./run_exact.sh` (exactness), `./run_e1.sh` (E1) and
   `python3 pricing.py` (ledger).

**Verdict B1: STOP.** net_hi is below zero, even with lo prices on every constructor term.

### B2: chain compression / fast-forward on top of B1 (pointer doubling or memoised jumps), plus chain-segment dictionary

1. **Signature.** As B1, plus a jump table over pass-through runs, k -> chain end with accumulated delta and the chain
   string. That table replaces the 0.80 r chain steps by 0.2075 r jumps.
2. **Constructor delta.**
   - **Pointer doubling.** 6 rounds, 1.69 r live element-rounds, each a random gather in an r-sized array:
     15.549 M x 1.69 x [1.33, 4.45] = **+35 to +117 ms**. That is before the chain strings, which still have to be
     materialised (0.689 r bytes) and copied per traversal.
   - **Memoised path compression.** It reads every distinct chain run once (0.689 r) and reads one jump per chain
     traversal (0.2075 r), against 0.80 r steps today. That is **+0.096 r = +1.50 M x1 more random accesses** plus
     0.689 r jump writes: at least **+4.8 ms** at the walk's 3.2 ns memory cost, and more for the writes.
   - The fast path already makes a chain step the cheapest event. So the saving cannot exceed the 0.593 r removed
     steps (9.22 M x1) x (memory 3.2 + about 1 ns issue) = **at most about 39 ms**, and only if the jump table were
     free.
3. **Consumer and removed.** As B1.
4. **Net.** The memoised form is no better than B1 minus 4.8 ms, i.e. **at most -264.2**. The doubling form is
   B1 + 39 - [35, 117], i.e. **-255 to -337**. Range: [-760, -26.6].
5. **Traffic.** Adds a 4-8 B a run jump table, so it is worse.
6. **Exactness.** It is exact if built. On a valid single-cycle block every chain reaches p's run kp, which is excluded
   from pass-through, or a separator run or a multi run. On a multi-cycle input a pass-through cycle can exist, so
   rounds are capped at ceil(log2 r) + 1 = 18, then refuse and fall back. The measured maximum is 6 rounds.
7. **Closure.** The W1 SPI row's "fast-forward >= ~1.5 r random operations" is confirmed and sharpened: at 1.162
   sharing, a jump table costs more accesses than it saves.

**Verdict B2: STOP.**

### B3: a branchless level-synchronous frontier (the "different operation" escape from per-event control)

1. **Signature.** As B1, but the walk processes all cells of depth d as one array, with predicated child emission and
   stream compaction. It needs parent pointers per node and rebuilds each word at the leaves.
2. **Constructor (priced from E0 counts and E1 memory rates; unmeasured).**
   - Merge, as B1: 78.73 [24.34].
   - Frontier: 28.583 M x (40 Ir/4 x 0.205 = 2.05, + memory 3.23 [0.72], + 0.05 Bcm x 3.65 = 0.18) = 155.9 [84.3].
     40 Ir an event is optimistic, because 12.8% of multi-run steps have degree above 64, which no fixed fan-out
     covers.
   - Dictionary rebuilt by parent-pointer walks: Lambda 37.35 MB x1 x >= 1.02 ns (L1 dependent load) = >= 38.1.
     **The depth-first walk's free dictionary is lost.**
   - Small terms: 4.1.
   - **Total 277 [150].**
3. **Consumer and removed.** As B1.
4. **Net -181 [hi -45].**
5. **Traffic.** Two frontier arrays, so worse than B1.
6. **Exactness.** As B1, with the same guards.
7. **Closure.** It is the operation change that escapes the mispredict floor. It moves the cost into Ir and the
   dictionary.

**Verdict B3: STOP.**

## 6. Exactness, memory safety and malformed-input plan

- **Exact output** (`./run_exact.sh`, `out/exact-summary.txt`). The walk's output is wired per X row, then words are
  spelled along X-rank(p)'s cycle until n bytes and compared byte for byte with the capture's T.
  - TRAIN: **117/117 exact** for the checked `merge3` + `dfs2` build, the unchecked build, and the v1 kernel with 8
    lanes and 32 chunks.
  - DEV: **60/60 exact**, checked and unchecked.
  - Every captured block is a single cycle: 0 "not single-cycle" notes, and coverage (sum of cell widths) = n on
    every block.
  - The E0 census (numpy, independent code) is also exact on 117/117 and 60/60.
- **Adversarial synthetic set** (`synth.py`; rotations sorted stably by index; reference decode = n psi steps from
  p; written to the scratchpad, not to captures).

  | id | input | outcome |
  |---|---|---|
  | 0 | `"abc," * 1000`, 1,000 psi cycles | exact |
  | 50 | `"ab" * 2000`: no separator, 2,000 cycles, only p in X, coverage 2 of 4,000 | exact by wrap |
  | 150 | random L over {a, b, ','} with random p (not a block-sort output, 8 cycles) | exact by wrap |
  | 200 | valid control | exact |
  | 100 | a valid 150,000 B block whose one word is 70,000 B | **refused** by MAXD, so falls back to Open |

- **Guards and the fallback plan.**
  - Admission is Open's front checks (n <= max_len, p < n, the run-digit span). The record packing is then total.
  - MAXD, CAP and FCAP overflow means refuse and fall back to Open's route. The charge is the constructor work done so
    far plus Open's full block price.
  - On TRAIN and DEV there are 0 refusals. A production gate would check the front's per-byte row count for the
    separator (`rows[',']`, already computed) and skip SPI when V is too small, i.e. when words would be too long.
  - The consumer emits n bytes along p's cycle, which is the reference semantics, so CRC failures arise exactly as in
    Open.
- **Memory safety.** The default build is fully bounds-checked safe Rust. The unchecked build exists only for E1
  realism and produces identical output. A production use of the unchecked form would need B5; none is proposed,
  because the family stops.

## 7. Why the operations escape the K-T16 and radix floors, and why that is not enough

- **The search is escaped.**
  - The K-T16 floor (1.99-2.08 ns/lookup) and the P9.3 gather (2.70-2.85) price a rank-to-interval lookup per event.
  - Here the run graph precomputes, in one sequential pass, the targets of every run: about 1.22 r edges, at 0.188 D1
    misses a run, which is streaming.
  - A cell carries its run id, so the next run is read directly from `rec[k]`. 71% of cell steps (single runs) do no
    search at all.
- **The scatter is escaped.**
  - The radix price (2.85-4.1 ns a record) is not paid. Children are byte-sorted and row-sorted by construction (F is
    sorted; psi increases within a bucket), so grouping is a cut.
  - The dictionary needs no trie-walk pass (W1: 41.1 ms) and no chain segments (W1: 14.66 ms). It costs **0.57 ms
    x1** of memcpy from the path buffer.
  - The pieces need no sort (W1: 5.44 ms), no seal (20.19 ms) and no row-to-run index (8.6 ms).
- **It is not enough, because the binding cost is per event, not per lookup.**
  - Each event is a dependent random read of the child record: 0.786 D1 misses and 0.428 L2 misses an event, in an
    827 KiB rec plus edges table.
  - Each event also carries about 0.4-0.6 inherent data-dependent branches and at least 25 instructions.
  - There are 1.838 r events, fixed by the trie (1.235 r nodes) and not reducible by chains (sharing 1.162).
  - Memory alone is 92.4 ms x1 MLP-inclusive, or 218.9 ms fully serial, which already exceeds the 85.8 budget at the
    central.
- **Even the merge is costly.** Sequential, it measured 5.06 ns/run central, which is more than W1's 2.85 ns per
  random lookup. Its floor is 1.57 ns/run, i.e. 24.3 ms or 28% of the budget.

## 8. Counterevidence and biases (direction stated)

- **Cachegrind models no MLP.**
  - For the walk, the additive conversion at MLP-inclusive prices assumes about 3.15 overlapping misses. The serial
    walk is a dependent chain within a cell, so **central is optimistic for its memory**. Serial latency is 7.66
    ns/event, against 3.23 at central.
  - For the merge, streams overlap and prefetch, so **central is pessimistic for merge memory** (1.50 ns/run at
    central, 0 at lo).
- **Cachegrind models no prefetch.** Merge read and write misses are overstated (pessimistic). Walk misses are
  random, so prefetch does not matter.
- **The branch model is simpler than the i9's predictor.** Mispredicts are likely overstated for patterned branches,
  so the central is pessimistic. lo uses 0.40 an event against 0.628 measured, with the search-loop share of 0.172
  removable.
- **Ir/4 is optimistic** for a dependent, branchy loop.
- **The 2 MiB LL does not model the output stream's eviction pressure** (0.88 MiB written beside it). L3 misses are
  understated, so the estimate is optimistic.
- **The front term** (3.10 [0, 7.10]) is an estimate, not a measurement. The front has to emit per-byte run records
  that the merge can read in F order: chunked lists, as Open's OutQ16 chunks already are. It is small against the
  total.
- **Counter-case tried and rejected:** smaller records. Packing rec to 4-5 B (k' 18 bits + delta 21 bits does not fit
  in 32 bits) still leaves 320 KiB or more at the TRAIN mean, above the 256 KiB L2. It would not change the
  per-event control cost.
- **The verdict does not depend on the consumer.** Even with a free consumer, B1's net is 127.12 - 355.0 = -227.9,
  and at hi 131.32 - 131.4 is about 0.

## 9. Reproduction

From `waves/W2/spi-forest-kernel/`:

```sh
cd kernel && CARGO_TARGET_DIR=$PWD/target cargo build --release \
  && CARGO_TARGET_DIR=$PWD/target/unchecked cargo build --release --features unchecked && cd ..
./run_census.sh && python3 agg_census.py out/census-x1-train-comma.jsonl   # E0, about 3 min, 2 processes
python3 forest_depth.py x1 , 0 37 73 90 13 61 100                          # pass-through forest depth
./run_exact.sh                                                             # Rust exactness, about 10 s
./run_e1.sh                                                                # E1 matrix, about 20 s
python3 pricing.py                                                         # ledger -> out/pricing.txt
```

The kernel CLI is `spi-forest-kernel MODE SSET SEP K M REPEAT ID...`:

- modes `merge2`, `full2` and `check2` run v2 (`merge3` + `dfs2`);
- modes `front`, `merge`, `full` and `check` run v1, with K lanes and M chunks;
- `UC_DATA` points at the captures.

Files:

- E0 census: `census.py`, `agg_census.py`, `run_census.sh`;
- forest depth: `forest_depth.py`;
- E1: `cgsum.py`, `linetop.py`, `run_e1.sh`;
- ledger: `pricing.py`;
- adversarial set: `synth.py`;
- exactness: `run_exact.sh`;
- kernel: `kernel/src/main.rs`;
- outputs: `out/`.

## 10. Proposed closure row (for CLOSURES.md, inventor-only)

| family | binding cost | scope | status | reopen only if |
|---|---|---|---|---|
| SPI constructor by run-graph merge plus run-id-direct forward trie walk (with chain fast path, lanes, chain compression or a level-synchronous frontier) | per event: one dependent random read into a >= 510 KiB record table (0.786 D1 / 0.428 L2 misses), 0.4-0.6 data-dependent branches, >= 25 Ir; 1.838 r events (28.58 M x1; DEV 2.19 r); merge >= 22 Ir/run. E1 355 [131, 712] ms x1; zero-mispredict floor 85.7 = the whole 85.8 budget; chain sharing 1.162 means jump tables add accesses (1.120); 8 lanes add +43 Ir and +0.755 mispredicts an event | TRAIN 117/117 and DEV 60/60 exact (checked and unchecked); E1 on 4 TRAIN + 1 DEV block | inventor-only | a constructor that does not visit the trie interior (work per word or piece, ~6.5 K/blk), or a separator set whose events fall below ~0.6 r with the consumer still under ~31.5 ms |

## 11. Next questions

1. **Does a separator set exist whose forward events per run fall well below 1.8 without the consumer growing?**
   Multiple separator bytes shorten words: fewer trie nodes, but more visits V. At the lo walk price (3.72 ns), an
   events/r of about 0.6 plus the merge floor would fit the 85.8 budget. The retained-set frontier or a
   multi-separator census would have to show the V/m cost of that. Wikidata's 0.84 LONG share suggests not.
2. **Can the trie interior be skipped entirely?** That needs words found per word, not per byte: for example, words
   recognised from the front's run structure, or long words located by their unique runs. Only a work-per-word
   constructor reopens SPI (the CLOSURES clause a).
3. **Can the run graph and the walk be fused into the MTF front?** The F-order per-byte lists are complete only at
   block end, so the merge cannot start early. Is there a two-epoch form?
4. **Does the free dictionary from the depth-first walk help the spi-cell-kernel or spi-consumer bodies?** It reduces
   W1's dictionary term from 14.66-41.1 ms to 0.57 ms, and the depth-first emission order removes W1's sort, seal
   and index terms (34.2 ms). These are transferable elements, even though this constructor stops.
