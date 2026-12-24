# Check 1 of seed-sys-output-l3-evict, E1 `evict-output-paced-clflushopt`

This is an independent adversarial check of [b-seed-sys-output-l3-evict.md](b-seed-sys-output-l3-evict.md), E1
EvictOutput: paced CLFLUSHOPT of each finished output line after its 32 KiB tile CRC. It is build-free: Python 3
and numpy on the captures, `research/cost-map/results/{i9-prices.json,block-costs.tsv}`, and one immutable bundle
read with `git show` and checked by sha256. Checker code imports nothing from the inventor's scripts, except where
section 5 imports the inventor's cache model unchanged in order to probe it.

## Verdict: STOP

| | inventor | checker |
|---|--:|--:|
| ceiling, ms x1 | 25.15 | **17.24** (10.2 to 11.3 with wiring excluded, as the inventor excludes it for its realistic) |
| realistic, ms x1 | 10.67 | **-1.9** (low -36.6; +6.1 even at full attribution; the L194 cross-check centres at -4.8 to +5.2) |
| bar | 10.58 | 10.58 |
| plausibility (x1 and held-out) | 0.30 | **0.06** |
| semantics | | **checked** (value-transparent by the ISA, and an exhaustive bookkeeping replay) |

The inventor's arithmetic reproduces exactly, and so do its counts and its model rows. Its saving is not PRICED,
however. The credit is the direct-minus-stream route excess multiplied by two UNKNOWN factors, and that base is
wrong in three ways:

1. It includes 4.84 ms x1 of extra retired instructions, which no change in cache residency can remove.
2. It treats wiring inconsistently. The ceiling credits wiring; the realistic saving drops it.
3. It compares 10 direct decoders with 8 stream workers plus a dedicated scanner and feeder, so the attribution to
   output displacement is confounded. The arm that would isolate it was never run.

There are two independent cross-checks. One is L194's in-situ price of added L3-capacity traffic. The other is the
only in-situ cell that changes L3 pressure (8 against 10 threads). Neither supports a credit near 14.6 ms. The
costs that bind are unpriced and comparable to the credit: the CLFLUSHOPT price for a dirty line, superqueue
occupancy, and the drain that every locked RMW forces (demand-zero faults, and the State mutex after each Finish).
Pacing as specified also falls behind on 100 of the 233 blocks.

## Witness (repository root, master working tree; nothing fetched or built)

```sh
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_check.py       # ~7 s
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_check_sim.py   # ~70 s
```

- **Inputs:**
  - `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz`, sha256 `6239a09c…50fed8`, asserted
    (i9-10900K, sources `de62367f`, runner commit `4ec4a8a9`)
  - `research/cost-map/results/i9-prices.json`: `stage_counters_i9` default, v0.5.33
  - `research/cost-map/results/block-costs.tsv`
  - the 16 capture blocks
  - shipped source `/home/user/scratch/pic/base/src` at `10ffe9de12b6`
- **Outputs:** `scripts/out/l3evict_check.json` and `scripts/out/l3evict_check_sim.json`. The key lines are quoted
  in each section below.

## 1. Reproduction

| quantity | inventor | checker | note |
|---|--:|--:|---|
| output lines x1 | 3,276,526 | 3,276,526 (ceil n/64) | 3,276,197 whole lines inside the blocks' own slices; the rest are boundary partial lines, which are kept |
| tiles | 6,400-6,633 | 6,400-6,633 | |
| demand-zero pages | 51,196 | 51,196 | |
| tape pages | 103,780 | 103,780 (formula); **115,382 measured** (`num_pages`) | 28.4 lines a page measured |
| induced traffic, KB/block | 1,282 read, 1,156 written | 1,282.2 read, 1,155.8 written (2.709 B/B; floor 0.378 + 1.029) | in-situ 10 threads |
| cost, floor / realistic / pessimistic | 0.81 / 3.94 / 12.54 | the same, recomputed | |
| recovered | 25.96 / 14.61 / 9.18 | the same: 25.961 x 0.674 x 0.835 | 0.674 = 17.503 / 25.961, the route excess without wiring |
| saving, ceiling / realistic / low | 25.15 / 10.67 / -3.36 | the same | |
| QLRU-A, W 1,000 KB, model rows | shipped 1,126.7 / 999.3; evict 147.0 / 135.2 | identical (`l3evict_check_sim.py` row 1-2) | |

**Reproduced: yes, arithmetically.** The credit's two factors (attribution 0.674 and removal 0.835) are UNKNOWN,
not PRICED. The removal is the output of a model calibrated with one free parameter, W, against one measured
number.

## 2. Exactness: no counterexample (semantics checked)

**ISA.** CLFLUSHOPT writes a modified line back and invalidates it. It has no architectural effect on values: any
later access is served coherently. Per the Intel SDM, CLFLUSHOPT is ordered after older writes to the same line. It
is not ordered with other stores or with other CLFLUSHOPTs, but it is ordered with fences and with locked RMW
instructions. A misplaced flush can therefore only cost time, never bytes. This holds for every block shape:

- the primary row
- the LIMIT cut
- periodic and multi-cycle blocks
- RLE1 runs

The schedule depends only on byte positions (base, d, at), never on byte values.

**Bookkeeping replay** (`l3evict_check.py` section 5). This re-implements `Program::emit`'s tile logic at
`program.rs:140-181`: `if d - at >= TILE { crc(dst[at..d]); at = d }`, then the final CRC. It applies E1's
schedule on absolute addresses and asserts five invariants:

- every flushed line lies wholly inside the block's own slice
- every flushed line ends at or below `base + at`, so it has already been folded into the CRC
- no flushed line reaches `base + d`, so none lies in the 15 B vector-overshoot window
- no line is flushed twice
- the union of flushed lines equals the slice's whole lines

The replay covered:

- all 233 x1 Open blocks at their real offsets in the x1 output, at base alignment 0 and +16. The +16 case is the
  glibc mmapped-chunk base that `alloc_zeroed` returns for large sizes. That is 466 cases and 3,276,197 lines.
- the 16 capture blocks with their real output per tape page (word lengths in tour order, 256 codes a page, 96
  segments), at alignments 0, 16 and 48
- 20,000 random small slices with degenerate pages: empty, 1 B, 63-65 B and 40 KB pages, at offsets 0-255

Every invariant holds.

**Paths.** `Buffer::finish` (`placed/contiguous.rs:219-271`) has four paths. Each either has a tile CRC or none:

- the settled path copies `pre` and has no tile CRC. To pace it, the copy must be chunked.
- the program path is `emit`.
- the literal path computes the CRC on `pre`, then copies.
- the runs path expands RLE1 runs by exact `fill` during the copy, with PAGE-tile CRCs at `:262`.

No later pass in the call reads the destination. The periodic `repeat` helper (`open.rs:3247`) serves the Vec
output paths, not the direct route's destination.

**B5 note the inventor did not state.** `program.rs:3` is `#![forbid(unsafe_code)]`, so the intrinsic needs a
safe wrapper in another module, as `out_tail_tour.rs:810` does for `spell`. The line range must also be computed
from absolute addresses: block slices start at arbitrary offsets, and the base itself is at +16 mod 64.

## 3. STOP and record matches

No STOP row is an exact repeat. The nearest records:

| record | relation |
|---|---|
| Hypothesis H, `research/composition-probes/shared-cache-residual` | The same premise. P1 missed (2.38 < 3 B/B); "eviction arms are not run". E1 is that unrun arm, so the premise has a failed prediction and no confirmation. |
| released hold `direct-output-residency` (`retire-finished-output-from-shared-cache`, map/live.md) | The same mechanism, released after one hour with no outputs. |
| L131, L184 D, L254 (non-temporal stores, keeping output out of cache) | They bind on FIRST-TOUCH and on the extra copy. E1 has neither, so it does not repeat them. L254's rescue ("bare-metal i9 at 10T") is still open. |
| L260 (first touch is a floor) | Untouched by E1: the 51,196 faults remain. |
| L194 worker-resident-decode | lent's gain was the absent destination, faults included. Its res:2/res:0 pair is the record's only in-situ price for added capacity traffic (section 4.4). |
| stops-b section 9, "Added footprint becomes DRAM traffic" | E1 is the converse claim. It must be priced in situ, like the footprint STOPs were. |

## 4. What the inventor missed or mischarged

### 4.1 The credit base includes instructions (PRICED from counters)

The route excess splits into retired instructions at the stream route's CPI and a CPI-type remainder
(`i9-prices.json`, x4 medians, 4.9 GHz; `l3evict_check.py` section 3):

| stage | extra insns | extra cycles M x4 | insn part, ms x1 | CPI part, ms x1 | IPC stream / direct |
|---|--:|--:|--:|--:|--:|
| mtf | 14.3 M (0.84%) | 34.0 | 0.26 | 1.47 | 2.806 / 2.679 |
| pass1 | 25.6 M (1.51%) | 73.6 | 0.46 | 3.29 | 2.809 / 2.541 |
| induction | 172.0 M (7.18%) | 116.2 | 3.40 | 2.54 | 2.589 / 2.465 |
| wiring | 41.8 M (11.46%) | 164.1 | 1.38 | 7.03 | 1.550 / 1.018 |
| chase | 17.8 M (1.94%) | 107.6 | 0.72 | 4.80 | 1.267 / 1.124 |
| **sum** | 271.5 M | 495.5 | **6.22** | **19.13** | |

- **The extra instructions appear only at 10 threads.** The direct route at 1 thread executes the stream route's
  instruction count, so the excess is +7.19% in induction and +11.51% in wiring at 10 threads.
- **Displacement cannot remove them.** A displaced line changes CPI, not retired instructions, unless the
  instructions are wait-loop iterations, and nothing in the record shows that.
- **The realistic credit base changes.** Without wiring, the inventor's base is 17.50 ms. Of that, 4.84 ms is
  instructions, so the CPI-type part is 12.10 ms.

### 4.2 Wiring is credited in the ceiling and excluded in the realistic

- **The inventor's ceiling (25.15)** uses all 25.96 ms, including wiring and instructions.
- **Its realistic saving** drops wiring as "may be a route confound".
- **Treated consistently,** the CPI-type ceiling without wiring is 12.10 less the floor cost: 10.2 ms (checker
  floor 1.89) to 11.3 ms (inventor floor 0.81). That sits on the 10.58 bar.
- **Above the bar.** Only crediting wiring's 7.03 ms of CPI excess, which the inventor itself doubts, gives the
  checker's ceiling of 17.24.

### 4.3 The route comparison is confounded, and the model fails its one out-of-sample cell

- **The two routes differ in structure.** 10t_direct runs 10 decoders (19 threads with the scan and epoch spawns).
  10t_stream runs 8 decode workers, a dedicated Huffman scanner and a feeder. The decisive arm, a kept-destination
  direct run in bench-stage-counters-i9 named by `epoch-edge-scratch-ownership`, was never run.
- **The bundle has an 8-thread in-situ cell** (taskset to 8 cores; `l3evict_check.py` section 9). Against 10
  threads, user cycles are 133.3 M x4 lower (6.8 ms x1) and user time 16.2 ms x1 lower. Induced traffic is
  **higher**: 1,698.0 KB/block read, against 1,282.2.
- **The inventor's model gets this the wrong way round.** At 8 workers and its calibrated W (QLRU-A 1,081 KB), it
  predicts 421.4 / 380.0 KB/block (`l3evict_check_sim.py` (b)). It predicts that traffic falls by two thirds; the
  measured traffic rises by a third.
- **The cell does not decide the question.** It has about 2,736 context switches a call, against about 104, which
  could add the difference. What it does show is that the model's steepness near the cliff, the source of the 0.835
  removal, has no out-of-sample support. It also shows that CPU per call and induced DRAM traffic need not move
  together, which is the proportionality the credit assumes.

### 4.4 An independent price for added capacity traffic (UNKNOWN by transfer; measured inputs)

**Source.** L194 (`worker-resident-decode/i9/READBACK.md`): the res:2/res:0 pair differs only in footprint.

**Measured.**
- IMC traffic is +0.58 to +0.85 B/B.
- LLC misses are 37-40 against 27-28 a KB.
- Instructions per byte are equal within 0.02.
- res:2 costs 0.6-2% at ten workers, where lent CPU is 1,039 ms a call.

**Price.** That makes added capacity traffic cost **1.8-9.0 ms x1 per B/B** (geometric mean 4.05; section 8).

**Credit at the model's removal.**

| case | removed traffic | credit, ms x1 |
|---|--:|---|
| all in-situ induced traffic is output-caused capacity traffic | 2.24 B/B | 4.1-20.1, central 9.1 |
| half of it is | 1.25 B/B | 2.3-11.2, central 5.1 |

Less the realistic cost, the central saving is between -4.8 and -0.8 ms x1 at the checker's cost, and between
+1.2 and +5.2 ms x1 at the inventor's. Every case is below the bar.

### 4.5 Pacing as specified falls behind; the block end is a burst against a locked RMW (PRICED, model)

**The replay.** 32 lines a tape page is less than the output rate of 100 of the 233 x1 blocks (median 31.4 lines a
page, max 46.0). The block-end flush is therefore:

- 203,373 lines x1 in total (6.2% of lines)
- median 497 lines a block, max 4,621

That is the 512-line burst the pacing was meant to avoid, and it occurs in about half the blocks.

**The burst meets a locked RMW.** It is issued right before `self.state.lock()` at `placed/contiguous.rs:362`,
which is ordered after every outstanding CLFLUSHOPT. The worker then takes its next job under the same lock at
`:310`.

**Charged.** With 16 outstanding requests and a round trip of 60 / 120 / 250 ns: 0.77 / 1.53 / 3.20 ms x1. The
inventor charged 0.023 ms. Byte-proportional pacing reduces the burst to the last partial tile (mean about 256
lines, about 0.45 ms x1), but it cannot remove it.

In the held-out regime a full page carries 17.8 lines, so pacing keeps up there.

### 4.6 The flush itself (UNKNOWN)

The checker's charge, against the inventor's:

| item | checker, ms x1 | inventor |
|---|---|---|
| CLFLUSHOPT, for each dirty finished line: issue plus write-back occupancy | 0.3 / 1.5 / 6 ns a line, so 0.98 / 4.92 / 19.66 | 0.2 / 1.0 / 3.0 ns |
| superqueue occupancy of the 32-line bursts, delaying the speller's own tape misses | 0 / 1.73 / 10.82 | not charged |
| demand-zero faults: the handler's locked RMWs drain in-flight flushes, 0 / 20 / 100 ns a fault | 0 / 1.02 / 5.12 | 0.51 |

- **No per-line price exists.** Nothing in the record or on uops.info prices CLFLUSHOPT on Comet Lake.
- **One precedent points high.** The only record of a per-line cache-control instruction in a write stream is
  CLDEMOTE in the buzzsaw fizzbuzz loop (`docs/journal/2026-12-02-buzzsaw-methodology/search-techniques.md`):
  60.5 to 8.8 GB/s, about 6 ns a line. That is a different instruction and machine, so the evidence is
  qualitative.
- **The fault drain may be low.** A fault lands mid-page while the previous page's flushes are still draining in
  about 0.25-0.5 of cases, so 50 ns (2.6 ms) is as defensible as 20 ns.

### 4.7 Held-out regime (UNKNOWN)

There is no route-excess or IMC measurement for the held-out regime. Tapes are 1.77 times as large per output byte
there (about +0.18 MB a worker). The credit there is unmeasured, not merely re-scaled.

### 4.8 What favours the inventor (recorded, not credited)

- **Fewer live tapes.** The VM replay counts 4.5-4.9 live programs. The inventor's schedule keeps 14.6 live.
  With lag 0 (4.6 live), W recalibrates to 1,415 KB and the modelled removal rises to 0.907
  (`l3evict_check_sim.py` (c)).
- **A recycled destination does not help in the model.** It gives the same induced scratch traffic, 1,283.2 /
  1,143.2 KB/block (d). That agrees with shared-cache-residual's P2 remark and makes E1's mechanism distinct from
  lent's.
- **DRAM queueing relief** for spell+check, and better write row locality: uncredited by both.

## 5. Charged totals, ms x1 (`l3evict_check.py` section 7)

| item | floor | realistic | pessimistic | class |
|---|--:|--:|--:|---|
| CLFLUSHOPT a finished line | 0.98 | 4.92 | 19.66 | UNKNOWN |
| flush-loop exit and pacing test, for each of 115,382 tape pages | 0.12 | 0.33 | 0.54 | PRICED |
| tile-end mispredict (6,633 a call) | 0.02 | 0.02 | 0.02 | PRICED |
| superqueue occupancy | 0 | 1.73 | 10.82 | UNKNOWN |
| fault-handler drain | 0 | 1.02 | 5.12 | UNKNOWN |
| block-end burst against the State mutex | 0.77 | 1.53 | 3.20 | PRICED (model) |
| in-call write-back of what the shipped call leaves dirty in L3 (about 0 in a steady-state bench) | 0 | 0.30 | 0.60 | UNKNOWN |
| fallback, feature bit, B5 wrapper | 0 | 0 | 0 | PRICED |
| **cost** | **1.89** | **9.85** | **39.95** | |
| recovered: CPI-type route excess 19.13 x attribution (1.0 / 0.5 / 0.25) x removal (1.0 / 0.835 / 0.707) | 19.13 | 7.99 | 3.38 | UNKNOWN |
| **saving** | **17.24** | **-1.86** | **-36.57** | |

**No shipped stage is replaced.** The work is added to spell+check (127.83 ms x1). The credit is taken against
the construction stages: mtf, pass1, induction (arena, eliminate and seal), wiring and chase.

**State bookkeeping, charged on every unit where no saving happens:**
- one flush cursor and limit for each Finish
- a pacing test on all 115,382 pages
- the tile-end test on all tiles
- a drain at every locked RMW on all 51,196 faults and all 233 Finishes

## 6. Novelty and duplicates

- **New operation, not a recombination.** E1 controls cache residency of a write-once artefact, a new typed
  operation (Output to RetiredOutput, value identity). No CLFLUSHOPT, CLWB or eviction arm was ever measured.
  `recombination = false`.
- **No duplicate.** The pool is empty and `synth/RANK.md` does not exist, so `duplicate_of` is none. The same
  mechanism exists only as the released hold and the unrun arm of Hypothesis H (section 3).

## 7. Plausibility and next action

**Plausibility 0.06; uncertainty 0.7.** To reach 10.58 ms x1, three things must all hold:

- At least about 0.85 of the CPI-type route excess, wiring included, must be output displacement.
- CLFLUSHOPT and its drains must cost about 1 ns a line or less in situ.
- The held-out regime must behave alike.

None has a measurement. The two in-situ cross-checks lean against the first. The verdict is **STOP**: the
realistic saving is below the bar, the ceiling sits at the bar under the inventor's own wiring exclusion, and both
the binding credit and the binding costs are unpriced.

**Next action** (the cheapest step that would raise or kill it; i9 time and a build, owned by the principal): an
oracle bound before any body. Run a 10t_direct x4 arm with stage counters and IMC in which Finish spells each block
into a 64 KiB per-worker ring. The ring keeps the CRC folding but discards the output, so it is non-exact and
measurement-only. Run it against shipped.

- **Kill condition.** If mtf, pass1, induction, wiring and chase together fall by less than about 207 M cycles x4
  (10.58 ms x1) plus the paced flush cost, no output-residency body can clear the bar. That covers CLFLUSHOPT, NT
  emission and smaller destinations alike.
- **If they do fall by enough,** measure the unpaced tile-CLFLUSHOPT arm, which is exact, to price the flush.
