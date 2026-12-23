# Distillates: recorded memory accesses of mibz2's kernels

*Claim `cache-distillate`. Owner direction, 18 December 2026. Research only: no `src/` changes,
no production gates.*

Following CFAR ([Iyer, Argyraki and Candea, OSDI 2024](https://usenix.org/system/files/osdi24-iyer.pdf)),
a *distillate* records how code accesses memory, and *projectors*
([research/projectors/](../projectors/README.md)) answer one question each about any distillate
without knowing the code. CFAR generates its distillates by symbolic execution; Open's walk is an
unbounded loop whose every address comes from the previous load, which defeats that, so these
distillates are **recorded**: a copy of the kernel is run on a real block's inputs and every
access is logged. The log format, `dstl 1`, is documented in
[research/projectors/FORMAT.md](../projectors/FORMAT.md).

Beyond CFAR, each access records **the earlier load its address was computed from**. That is
what lets a projector measure the *span*, the longest chain of loads that must wait for each
other, beside the *work*, the total traffic. CFAR counts hits and misses only, and Open is fast
because its walk keeps many loads in flight.

## Step 1: Open's walk, as production's workers run it

The kernel is Open's out-tail paged tour with fused 8 KiB RLE1 + CRC settlement
(`Arena::try_walk_settle` in `src/open/out_tail_tour.rs`), at master `9a5bb2f5`. Production's
workers reach it through `decode_owned` → `invert_and_unrle_runs` →
`Kernel::try_run_with_settle`. Its stages, as the log names them:

| Stage | What it does |
|---|---|
| `anchor` | reads and replaces the links of 96 evenly spaced anchor rows |
| `chase` | 8 lanes, 32 steps a quantum: each step loads the next link from the last (the dependent chain), its code to a stack batch |
| `page` | each lane's quantum of 16-bit codes to its page in the tail of `out`; the page list |
| `restore` | the anchors' links put back |
| `spell` | codes read from the pages in tour order; each code's width and 16-byte inline slot; the word written at the head of `out` |
| `long` | words over 16 bytes, from the long-word spelling |
| `evac` | when the head reaches the unread pages, they move into the now-dead links buffer |
| `settle` | each 8 KiB of `out`: quartet filter and CRC in one pass, or runs expanded in place |
| `grow` | `out` zero-extended |

### How it is recorded

1. [`recorder/patch.py`](recorder/patch.py) patches a **throwaway worktree** of master (never the
   repository's `src/`) with a `distill` feature. One hook around the settled walk dumps its
   inputs exactly as the decoder built them (links, slots, widths, long-word spelling, the mark,
   `out`), the decoder's own buffer addresses, the walk's outcome and CRC, and the bytes it
   wrote. The hook only reads.
2. [`recorder/distill_dump_driver.rs`](recorder/distill_dump_driver.rs) decodes the file twice:
   block by block with `decode_block` (a route that walks *without* the fused settlement, which
   gives an independent reference output per block), then through
   `StreamDecoder::workers(1, …, OpenCells)`, whose worker takes production's settled route
   and fires the hook.
3. [`src/tour.rs`](src/tour.rs) is the recorded copy. Its control flow, bounds and early returns
   are transcribed from the decoder's file; only the vector kernels' arithmetic (AVX2 quartet
   filter, PCLMULQDQ CRC) is replaced by scalar code with the same result, and their accesses
   are logged at their documented widths. Safe Rust throughout.
4. `distillate walk DUMP REF OUT.dstl` replays the copy and writes the log, and **fails** unless
   the copy's outcome, CRC and output equal the decoder's settled walk *and* `decode_block`'s
   output for the block.

Addresses are the decoder's own (the dump records each buffer's pointer); arrays the original
keeps on the stack are placed at a synthetic page-aligned stack base. Registers are not memory
and are not logged.

### Result: byte-exact on every Open block

On the pinned Wikidata file (SHA-256 `82f65ace…`, 431 blocks; both of the driver's whole decodes
give the reference output SHA-256 `3f075e30…`), the copy is byte-exact with the decoder on
**all 233 Open blocks**: same outcome (all `Finished`), same CRC, same settled output, same as
`decode_block`. [`checks.tsv`](checks.tsv) has one row a block. Their mean retained rows, 114,024,
equals the performance model's independently counted mean.

The block studied first is **block 85**, the median Open block by retained rows:
`n` = 900,000, `m` = 101,980 retained rows, 17-bit links, 444 code pages, 96 settlements (10 with
RLE1 runs), evacuation from record 580,505, **697,648 records**. Across the 233 blocks a walk
logs 786,000 records on average.

### Reproduce

```sh
# corpus: python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
git worktree add --detach /tmp/wt 9a5bb2f5
python3 research/distillate/recorder/patch.py /tmp/wt
(cd /tmp/wt && cargo build --release --features distill --example distill_dump &&
 ./target/release/examples/distill_dump $PWD/corpora/wikidata.bz2 /tmp/dumps 85)
cd research/distillate && cargo build --release
./target/release/distillate walk /tmp/dumps/block85.walk /tmp/dumps/block85.out /tmp/block85.dstl 9a5bb2f5
```

`all` in place of `85` dumps every block (about 1 GB); [`checks.tsv`](checks.tsv) is the loop over
them. Logs are reproducible and not committed (block 85's is 11 MB).

## Step 2: footprint (machine-independent)

[`research/projectors`](../projectors/README.md)' footprint projector on every Open block
([`results/footprint-233.tsv`](results/footprint-233.tsv), one row a block and stage;
[`results/footprint-block85.tsv`](results/footprint-block85.tsv) adds the regions). `sweep.py`
records each block's walk, projects it and deletes the log.

| Stage | Working set, mean (min–max) | Misses of a fully associative LRU of 32 KiB / 256 KiB |
|---|--:|--:|
| `chase` | 446 KiB (255–906) | 37.7% / 14.0% of its line accesses |
| `long` (long words to `out`) | 894 KiB | 18.9% / 11.5% |
| `settle` | 879 KiB | 0.6% / 0.01% |
| whole walk | **1,382 KiB** (1,166–1,846) | 15.7% / 7.1% |

- **The chase's working set is the links table: 4.0 bytes a retained row** (correlation with `m`
  1.000; 3.91 KiB a thousand rows, the stack included). 232 of 233 blocks' links exceed the
  256 KiB L2. The whole walk's 1.38 MB matches the 1.352 MiB that the earlier footprint census
  measured for Open's scratch (research/performance-model/README.md), from a different method.
- **Reuse is short except in the chase.** The chase's median reuse distance is 15 lines (a lane's
  stack batch and its own recent links), its 90th percentile about 4,800 lines (300 KiB): a
  link is next touched, if at all, after most of the table has gone by. Spelling, long words and
  settlement stream: settlement rereads each 8 KiB of `out` while it is still in L1.
- **The stage that writes the output dominates the footprint, not the chase.** `out` is 879 KiB of
  the walk's 1,382 KiB, written once and reread once in L1; the links table is the part that is
  reused at long distance.

## Step 3: cache (i9-10900K model), and how it was validated

The VM has no hardware counters (no `cpu` event source under `/sys/bus/event_source/devices`,
no `perf`), so **the cache projector is validated against Cachegrind, not against the i9's
counters**. Two separate questions are checked
([`results/validation-block85.tsv`](results/validation-block85.tsv)):

**A. Does the simulator count misses correctly?** Valgrind's Lackey (`--trace-mem=yes`) records
every data access of the *real* binary decoding a one-block stream of block 85
(`distill_dump … extract 85`; it decodes to block 85's reference output exactly). `distillate
lackey` turns that trace into a `dstl 1` log, staged by three marker stores the patched worktree
makes before the front end, before the walk and after it. The projector's Cachegrind-shaped
machine (`--machine cg --virtual`: 32 KiB 8-way D1, 256 KiB 4-way LL, write-allocate, no
prefetch) replaying that log is set against Cachegrind 3.22 run on the same binary and input with
the same geometry:

| | Cachegrind | projector | |
|---|--:|--:|--:|
| D1 misses | 270,689 | 270,728 | +0.014% |
| LL data misses | 153,542 | 152,906 | −0.41% |

Cachegrind's LL also holds instructions (4,993 LLi misses), which a data log does not contain;
the residue was not chased further.

**B. Does the recorded copy access memory as the real code does?** The real binary's walk (the
Lackey records between the second and third markers) against the copy's log for the same block:
the footprint differs by 1.8% (21,766 lines real, 21,368 copy) and a fully associative 256 KiB
cache misses 1.4% fewer lines on the copy. The real code makes 39% more line accesses, almost
all L1 hits: stack traffic and register spills that safe, logged Rust does not reproduce. On the
i9 model, cold, the copy has **7% fewer L1 misses, 7% fewer L2 misses and 4% fewer L3 misses**
than the real walk; three placement seeds agree within 1.5%. So differences between two recorded
copies smaller than about 7% in L2 traffic are not resolved by recording either; that is below
the 8.5% resolution at which step 4 ranks anything.

**Cold and warm.** A walk run on its own starts cold: 21,368 DRAM fills, one per line it touches.
In the real decode the front end has just built the links and slots, so in the Lackey trace
replayed whole, the walk's DRAM fills fall to 282 and its L3 hits rise from 43,868 to 64,122;
its L2 misses do not change (75,727 vs 74,527 L2-served lines). **The walk is an L2-missing,
L3-hitting kernel**: its 1.4 MB does not fit L2 and does fit L3. `--passes 2` reproduces the warm
case on a copy (each core replays its log twice and the second pass is reported).

**Ten workers sharing L3.** Ten consecutive Open blocks (81–99) on ten cores, one record each in
turn: cold, each core's walk fills its own 21,400 lines from DRAM (13.4 MB in all, under the
20 MB L3); warm (`--passes 2`), DRAM fills fall to about 1,000 lines a core, 4.6% of the cold
figure, the rest being inclusive back-invalidation and set conflicts. **Ten walks fit the shared
L3 together.** Whether ten *whole decodes* do is the question for 0.5.1 and 0.5.10 (step 5),
since the front end's scratch is resident beside the walk's.

## Step 4: latency, and a frozen out-of-sample test on the VM

The latency projector's estimate is the memory system's time: loads at their level's latency,
at most a stated number of L1 misses in flight (the fill buffers), two loads and a store a cycle.
It leaves out every instruction that is not a load or a store, so it is a floor for compute-heavy
code. **Resolution 8.5%**, the branch-alignment effect: estimates closer than that are not ranked.

The i9 has no timing of the current walk in the evidence, so the estimate is first tested where
the walk can be timed: on this VM, with a machine model whose latencies were **measured here
before** any walk was timed. `distillate probe` ([`src/probe.rs`](src/probe.rs);
[`results/probe-vm.tsv`](results/probe-vm.tsv)) measures the clock with a chain of dependent
register adds (3.4–3.7 GHz; add-immediate chains are folded by this core's renamer and read
10.5 GHz) and load-to-use latency with a random pointer chase: L1 1.55 ns to 48 KiB, L2 5.0 ns
from 64 to 384 KiB rising to 10 ns at 1.5 MiB (TLB), L3 47–56 ns, DRAM 120–210 ns. The
projector's `vm` machine takes these, and the kernel's reported geometry (48 KiB L1d, 2 MiB L2,
260 MiB L3).

**Frozen prediction** ([`results/prediction-vm-walk.tsv`](results/prediction-vm-walk.tsv),
committed before the walk was timed): Open's settled walk, one worker, inputs warm, per block
`max(t_mem, t_ins)`, where `t_mem` is the latency projector's estimate and `t_ins` the real walk's
instructions (Lackey's count for block 85, 4.857 a record, scaled by each block's records) at
four a cycle. Mean over the 233 Open blocks: `t_mem` 266.5 µs, `t_ins` 272.7 µs, **prediction
275.7 µs**, no-overlap bound 539.1 µs. The span, the longest dependent chain, is 20–22 µs: on
this machine the walk's links stay in L2 and the chase is throughput-, not latency-, bound.

**Measured, after the prediction was committed** ([`results/walktime-vm.tsv`](results/walktime-vm.tsv)):
the patched worktree's `time` mode times `try_walk_settle` itself on every Open block, 25 whole
decodes through one worker (every output's SHA-256 `3f075e30…`), minimum of the 25.

| | mean a block | per retained row (slope across blocks) |
|---|--:|--:|
| prediction, `max(t_mem, t_ins)` | 275.7 µs | 2.37 ns |
| measured, minimum of 25 | **354.6 µs** | **2.49 ns** |
| measured, median of 25 | 440.6 µs | |

- **The level is 22% low**: measured over predicted is 1.30 on average (1.08–1.59), every block
  inside the frozen band between `max` and the no-overlap sum. Almost all of the miss is a fixed
  cost: across blocks the measured time is 2.49 ns a row plus 71 µs, the prediction 2.37 ns a
  row plus 6 µs. The fixed part is the work done per output byte (spelling 900,000 bytes,
  filtering and checksumming them), which `t_ins` at four instructions a cycle prices too low.
- **The slope is right within 5%.** What a change to the number of rows costs, which is what a
  change's size depends on, is predicted to within the resolution. Across blocks the prediction
  correlates 0.955 with the measurement, but block size alone gives 0.947: beyond size, the
  projector explains a little (residual correlation 0.38).
- **The VM is noisy**: the median is 24% above the minimum, and the probe's first run saw L2
  latency of 49 ns where later runs saw 5. Minima are used for comparison.

So on a machine it was calibrated on, the latency projector sizes a per-row change correctly and
misses a fixed per-byte cost by about 65 µs. On this machine the walk's links fit L2 and the chase
is not latency-bound (span 21 µs, 7% of the time); on the i9, whose L2 is 256 KiB, it is
L3-bound, and there the same projector puts the span at 31–63 µs and the estimate at 274–483 µs
(warm with stream prefetch, cold without), against the 540.7 µs summed worker walk measured for
the older four-lane walk at 10 threads, unpinned (research/synthesis/interval-cut-consumer-i9).

## Step 5: the two releases the old model got wrong

**What was projected.** Each release is a change of kernel memory behaviour that the release
model's spill term R4 priced from a scratch-size figure. Here the projectors price it instead,
from the real code: [`recorder/kernel_trace.sh`](recorder/kernel_trace.sh) builds each tag
unchanged in a throwaway worktree with a small driver ([`kernel_trace.rs`](recorder/kernel_trace.rs),
API identical from v0.5.0 to master) that decodes one block twice with one `Scratch`, as a
worker does, and Valgrind's Lackey records the second decode: the worker's whole kernel, front
end, construction, walk, RLE1 and CRC. Ten Open blocks (81–99) at v0.5.0 and v0.5.1 (lazy Cells,
the 8- and 10-worker kernel) and at v0.5.9 and v0.5.10 (Open). The cache projector then runs
`n` such workers on `n` cores of the i9 model sharing its L3, each on a different block, warm;
the latency projector prices each worker; [`step5.py`](step5.py) puts that price where R4's was
and leaves the rest of the release model (plans, routes, anchoring on the predecessor's measured
i9 cell, bounds, detection bar) untouched. The prediction
([`results/step5-prediction.tsv`](results/step5-prediction.tsv)) was **committed at `ef1670ce`
before this comparison**. The measured ratios were known in outline from the background reading;
no projector parameter was set after seeing the model's output.

**Counted on the way, machine-independent.** The touched footprint of one Open decode falls from
**3,560 KiB at v0.5.9 to 2,736 KiB at v0.5.10, −23%**, not the −72% of the 4,236 → 1,200 KiB
scratch figure R4 used. The diet also adds 5% to the decode's instructions (13.7 → 14.5 million
for block 85). A lazy-Cells decode touches 3,483 KiB (R4 assumed 3.13 MB) and the kernel is
byte-for-byte the same at v0.5.0 and v0.5.1: identical traces.

**Compared with the i9** ([`results/step5-comparison.tsv`](results/step5-comparison.tsv)):

| Release, threads (workers) | measured CPU ratio | projector | R4 |
|---|--:|--:|--:|
| 0.5.10, 8 (6 Open) | 0.951 [0.946, 0.956] | 0.878 | 0.619 |
| 0.5.10, 10 (7 Open) | 0.906 [0.899, 0.914] | 0.829 | 0.525 |
| 0.5.10, 20 (7 Open) | 0.939 [0.897, 0.983] | 0.829 | 0.524 |
| 0.5.1, 10 (10 lazy) | **1.104** [1.088, 1.120] | 0.971 | 1.007 |
| 0.5.1, 20 (10 lazy) | **1.289** [1.219, 1.362] | 0.937 | 0.971 |

- **0.5.10: right direction and shape, gain 1.8–2.8× too large** (R4: 5–8×). The projector
  gets what R4 could not: the gain grows from six workers to seven (predicted saving 276 → 423 µs
  a block; measured, from the CPU ratios, 111 → 232 µs). It is still outside every interval.
- **0.5.1: wrong sign on CPU, as R4.** The projector does price the lazy kernel's cost of going
  from 8 to 10 workers, +250 µs a block (+58 ms of worker CPU, against R4's +2 ms), but the
  measured rise is +169 ms and the release model's anchoring (teams' measured CPU at 10 threads
  against 8 lazy workers moved to 10) leaves the sum below 1. Twenty threads place ten workers on
  hyperthreads, which no projector models.

**Why, diagnosed after the comparison (none of it is a prediction).**
1. **A cliff, and the release sits on it.** Priced at each worker count, Open at v0.5.9 costs
   515, 510, 518, 615, 814, 1,030 and 1,202 µs of memory time a block for 1 to 7 workers; v0.5.10
   stays at 490–550 µs up to 5 workers and reaches 779 µs at 7. Priced as `max(t_mem, t_ins)`,
   the kernels' difference is −39 µs at four workers (the diet's extra instructions), 60 at
   five, 276 at six and 423 at seven. The measured savings (111 and 232 µs)
   sit where five to six workers are decoding Open blocks at once. In the projection all `n`
   workers decode full Open blocks in lockstep; in the real pool 198 of 431 blocks are not Open,
   and workers wait. **The size of 0.5.10's gain is mostly a question of how many workers overlap,
   which is a property of the pool, not of the kernel.** A projection at the measured overlap
   would need that overlap counted (the pool's per-worker busy intervals).
2. **True LRU spills too cleanly.** At seven workers, 0.5.9's 25 MB of working sets against the
   20 MB L3 send 78% of each worker's footprint to DRAM in the model (44,585 line fills a block).
   Intel's L3 replacement is adaptive and not public. A dynamic-insertion L3 (`--l3 dip`,
   bimodal insertion with set duelling, added for this check) made it *worse*: the worker's own
   lines, in use in L1 and L2, are what bimodal insertion evicts. So the policy question is open,
   and the sim's spill is an upper bound.
3. **The cost of an L3 access rises with active cores, and neither model has it.** The i9 has
   measured exactly this ([dead-ends row 88](../../frontier/dead-ends.tsv), `bench-text-walk-l3`):
   from 8 to 10 pinned cores, task-clock +34% with LLC misses unchanged (0.967) and instructions
   unchanged; the time is non-L3 memory stall, each L1 miss costing more under ten concurrent
   threads. That is 0.5.1's shape: lazy Cells is L3-bound (L3 serves 198,000 lines a decode),
   and going from 8 to 10 workers makes every one of those dearer. The projector's L3 latency is a
   constant 65 cycles, so it can only find capacity spill, and finds a third of the rise.

**What this says about R4's failure.** R4 failed for two separable reasons, and the projectors
fix one: the footprint (a scratch size, 3.5× the real change) is now counted from the code.
The other, how an L3 access is priced as cores are added, is a missing input: a load-dependent L3
latency, which the next projector should take from a measured curve (latency against active
cores, as `distillate probe` measures latency against size).

No i9 counter run was registered for steps 1–5, which did not need one: the comparison is with
measurements already in the evidence. The run below came later, at the owner's direction. The run that would settle point 2 is the one the
performance model already lists: LLC misses per output byte for Open at 6 and 7 workers, before
and after 0.5.10. The projector's numbers to score are frozen here: DRAM line fills per worker
and block 31,635 / 44,585 at v0.5.9 and 8,128 / 16,308 at v0.5.10 (6 / 7 workers), 0 for one
worker; a measured ratio far smaller than 4–5× would confirm that the i9's L3 retains more than
LRU does.

## The i9 run: step 5's frozen numbers scored, and the missing curve measured

One recipe on the i9-10900K ([i9/](i9/README.md), `bench-distillate-i9`), predictions frozen at
`05c92d65` before it ran, two builds (`default` and `jcc32`, the 32-byte branch alignment
control; they agree on every verdict below). Bundle: evidence branch `a2850cc6`,
`distillate-i9/run-20261218T105848Z.tar.gz`. Scored: [`results/i9-score.txt`](results/i9-score.txt).

**1. The spill count is confirmed; its price is not.** The spill is LLC misses a decode at `n`
workers less the same block alone, against step 5's DRAM fills. Every cell is "level
confirmed" by the frozen rule, and every shape check holds:

| default build | v0.5.9, 6 | v0.5.9, 7 | v0.5.10, 6 | v0.5.10, 7 |
|---|--:|--:|--:|--:|
| spill, LLC misses a decode | 35,380 | 55,930 | 8,003 | 16,020 |
| frozen prediction | 31,635 | 44,585 | 8,128 | 16,308 |
| ratio | 1.12 | 1.25 | 0.98 | 0.98 |
| cycles a decode, millions (alone: 7.59 / 7.77) | 7.57 | 7.77 | 7.56 | 7.58 |
| loads served by DRAM (predicted) | 315 (2,240) | 541 (3,329) | 90 (897) | 146 (1,887) |

A lone worker misses 46–59 times a decode (prediction 0). So true LRU counted the i9's spill
well. Step 5's point 2 ("LRU spills too cleanly") is answered: it does not, for these blocks.
**The spill nearly costs nothing.** In cycles, a worker at six costs what it costs alone, and
0.5.9 at seven costs 2.3% more, about 3 cycles a spilled line. The projector charged about 53
([`results/i9-m1-cycles.tsv`](results/i9-m1-cycles.tsv)). Memory controller reads are about two thirds
of the spill and writes under half, so the lines do go to DRAM and back. But six to thirteen
times fewer loads wait for them than the model has: they come back ahead of demand. The decode's
time rises 5–7% from one worker to six because the clock falls from 5.26 to 4.89 GHz, not because of
memory. In isolation, warm, 0.5.10's kernel saves nothing at six workers and 38 µs (2.4%) at
seven. The release measured 111 and 232 µs a block. **Most of 0.5.10's measured gain is not in
the Open kernel's spill**, the term R4 and step 5 were built around. Two smaller findings: the
projector's instruction floor (four a cycle) is half the real rate (1.8–2.0 instructions a
cycle), so `max(t_mem, t_ins)` is half the measured decode time; and the run had no multiplexed
counts.

**2. L3 latency against busy cores** ([`results/i9-l3-curve.tsv`](results/i9-l3-curve.tsv)):
`distillate load` keeps `k − 1` other cores chasing eight chains each through 1.5 MiB while
`distillate probe` measures from core 0.

| busy cores | 1 | 2 | 4 | 6 | 8 | 10 |
|---|--:|--:|--:|--:|--:|--:|
| clock, GHz | 5.29 | 5.29 | 4.99 | 4.89 | 4.89 | 4.88 |
| 2 MiB (L3) median, ns | 11.02 | 11.30 | 11.91 | 12.92 | 15.64 | 24.55 |
| ratio to 1 core (in cycles) | 1.00 | 1.02 | 1.08 (1.02) | 1.17 (1.08) | 1.42 (1.31) | **2.23 (2.05)** |
| 64 MiB (DRAM) median, ns | 78.7 | 79.7 | 80.9 | 80.9 | 82.2 | 87.8 |

L3 latency is flat to six busy cores and steep from eight to ten. DRAM latency hardly moves. The
steep part is where 0.5.1 goes (eight lazy workers to ten), and its shape matches dead-ends row 88
(task-clock +34% from 8 to 10 cores at unchanged misses). One caution: a probe loader makes
about 530 M L3 references a second, an Open worker about 293 M.

**3. The walk, timed** (233 Open blocks, the settled tour, minimum of 25):

| | measured | predicted | ratio | ns a row (predicted) | with step 4's fixed cost |
|---|--:|--:|--:|--:|--:|
| 1 worker | 358.1 µs | 325.8 | 1.10 | 2.69 (3.19) | 0.96 |
| 10 workers | 404.2 µs | 351.6 | 1.15 | 3.09 (3.35) | 1.02 |

The level is 10–15% low, outside the 8.5% resolution, with correlation across blocks of
0.99. The cause is the one step 4 found on the VM. The per-row slope is close (slightly high) and
the projection misses a fixed cost of about 50 µs a block. The frozen secondary prediction carried
that cost over from the VM (46 µs at the i9's clock) and lands within 4% at both worker counts.
That fixed cost has now been seen on two machines. Ten workers cost 1.129 times one; predicted
1.079.

**Post hoc: the curve in the projectors, and 0.5.1's sign** (`i9/posthoc.py`; nothing here is a
prediction). The rule fixed before the data applies the curve's ratio at the number of workers
to the model's L3 (13.27 ns) and DRAM (80 ns) latencies (`--l3-ns`, `--dram-ns`). Step 5 reran in
five variants ([`results/step5-posthoc-i9-summary.tsv`](results/step5-posthoc-i9-summary.tsv)):

| CPU ratio | measured | frozen | L3 curve | + DRAM curve | both, rate-matched | both + prefetch |
|---|--:|--:|--:|--:|--:|--:|
| 0.5.10, 8 (6 Open) | 0.951 | 0.878 | 0.863 | 0.855 | 0.864 | 1.002 |
| 0.5.10, 10 (7 Open) | 0.906 | 0.829 | 0.836 | 0.829 | 0.826 | 0.958 |
| 0.5.10, 20 (7 Open) | 0.939 | 0.829 | 0.836 | 0.829 | 0.826 | 0.958 |
| 0.5.1, 10 (10 lazy) | **1.104** | 0.971 | 1.010 | **1.052** | 0.975 | 0.996 |
| 0.5.1, 20 (10 lazy) | **1.289** | 0.937 | 0.975 | **1.014** | 0.941 | 0.961 |

- **0.5.1 gets the right sign only under the pre-set rule with both curves**: 1.052 and 1.014,
  against measured 1.104 and 1.289. With the L3 curve alone, only the 10-thread case turns.
- **That sign does not hold up.** The same rule, applied to measurement 3's walk, puts ten
  workers at 621 µs a block against the measured 404
  ([`results/i9-posthoc-walk.tsv`](results/i9-posthoc-walk.tsv)). It over-prices loaded L3 by
  half. If the curve is read at the load a worker actually makes (rate-matched: busy cores
  `1 + (k − 1) × 293/530`), 0.5.1 is back to the wrong sign. The probe measured the mechanism,
  steep from eight cores to ten. But a curve indexed by core count cannot carry it to code whose
  L3 traffic differs from the probe's. It needs the L3 request rate as its axis, and the lazy
  kernel's own rate, which was not measured.
- **0.5.10 is moved only by the prefetcher.** None of the latency curves narrows its 2–3×
  over-prediction, since its workers sit on the flat part. Adding the stream prefetcher, the
  mechanism measurement 1 found, brings the 10-thread ratio to 0.958 (measured 0.906) and loses
  the 8-thread gain. Measurement 1 says the rest of the release's gain is not in this kernel.

**What it says about R4 now.** The count half of the problem is solved: the distillate and LRU
cache give the i9's spill to within 25%. The price half has three parts: a spilled line is
mostly prefetched; L3 latency against load is steep only past eight cores; and 0.5.10's gain
lies largely outside the Open kernel. The release model still gets 0.5.1 wrong. The next
projector input is L3 request rate per worker (`llc_ref` a second, which perf counts), with the
latency curve indexed by total request rate.

## First use: the cache-fit claims behind moonshot ideas 2, 4 and 5

[`results/first-use-moonshots.tsv`](results/first-use-moonshots.tsv) has every figure. In short:

- **Idea 4 (merge unsplit runs), "16-bit edges are L2-resident".** Mostly true for the links
  table: on block 47, which already has the cut's 65,112 rows, halving the links' width
  (`--scale links=1/2`) cuts the chase's L3 loads by 70% and the walk's memory time by 21%.
  Seven per cent of chase loads still reach L3, because the walk streams the output and its code
  pages through the same L2.
- **Idea 4, "each block fits one core's cache".** Not for the walk. Besides the 879 KiB output,
  the walk reuses about 6 bytes a retained row (links and code pages) plus 57 KiB of spelling:
  about 307 KiB for the median block after the cut (16-bit) and 476 KiB for the mean one, which
  still needs 32-bit edges. The idea's "123 KB" is the median block's links alone.
- **Idea 4's size.** At the idea's census (rows −38.7%), the walk saves **164 µs a block** on the
  i9 model: 139 µs from fewer rows at 3.16 ns each, 25 µs from 16-bit edges on the 143 blocks
  that fall under 65,536. Neither frozen price's band (v1, 304 µs and at least 250; v2, 81 µs and
  60–100). At the swarm build's actual cut (rows −15 to −22%), 55–81 µs, before the construction
  that grew with strips, which a trace of that build would price.
- **Ideas 2 and 5 (construction without placeholders; building backwards), "fits L1/L2".** The
  claims are about a stage that is not capacity-bound now. Open's construction in the real
  decoder touches 1,733 KiB, but its reuse is short (median 0 lines, 90th percentile 8): a 32 KiB
  fully associative cache misses 2.1% of its line accesses and a 2 MiB one 0.74%, which is first
  touches alone. A 56 KiB arena or a 3 KiB cursor table cannot buy a cache-fit gain where
  almost nothing is lost to capacity. What they can buy is fewer lines first-touched and fewer
  stores (61% of construction's accesses are stores). They should be screened on those counts.
- **Neon 10, "workers under 350 KiB".** A worker's decode touches 1,751 KiB at master, 879 KiB
  of it the block's own output, which none of ideas 2, 4 or 5 removes. Ten workers' 17.5 MB fit
  the L3; twenty workers' 35 MB do not.

## Second use: moonshot idea 1, "write output once", priced on the walk

Idea 1 (2 MB pages prepared ahead, writes that bypass the cache, the checksum kept in registers;
ranked first in docs/journal/2026-12-17-moonshots/) was priced with the existing what-if options
alone, no i9 time and no new projector code ([`whatif_idea1.py`](whatif_idea1.py),
[`results/whatif-idea1.tsv`](results/whatif-idea1.tsv), every Open block, one worker, warm):
`--scale out=0/1` puts every access to the output buffer on one line, so writes cost nothing in
the caches and rereads always hit L1 (the cache-side ceiling of the write path); `--only` without
`settle` removes the 8 KiB settlement pass, as a checksum computed while spelling would.

| mean a block | i9 model | VM model |
|---|--:|--:|
| walk memory time `t_mem`, as recorded | 325.8 µs | 269.0 µs |
| output free in the caches | 276.0 (−49.7) | 231.0 (−38.1) |
| settlement pass removed | 321.6 (−4.1) | 263.6 (−5.4) |
| both | 272.5 (−53.3) | 226.0 (−43.0) |
| `max(t_mem, t_ins)`, recorded → both | 325.8 → 272.5 | 277.7 → 259.6 |

- **What it buys is not the fixed per-output-byte cost.** Step 4's VM test missed a fixed
  ≈65 µs a block (46 µs at the i9's clock): instruction work per byte, which the write path does
  not remove. The idea's saving on the i9 model is mostly a different cost: across blocks it is
  0.27 ns a retained row plus 19 µs (correlation with rows 0.95, with output bytes 0.03; every
  Open block writes about 900 KB). The output streams through the same 256 KiB L2 as the chase's
  links table and evicts it; output that bypasses the cache leaves the links in L2. Only the
  19 µs intercept is per output byte, about 40% of the fixed cost's size, and it is memory time,
  not the instructions the fixed cost is made of.
- **The checksum in registers is worth little on the walk's memory**: settlement rereads what
  was just written, from L1 (4–5 µs). Its instruction saving is at most settlement's share of
  the walk's records (4%, 9 µs of `t_ins` on the i9; a proxy, since its records are wide).
- **Where the walk is instruction-bound (the VM), the idea moves it 7%** (277.7 → 259.6 µs, the
  instruction proxy); on the i9 model, where it is memory-bound, 16% (325.8 → 272.5 µs), about
  7% of a whole Open worker decode (≈720 µs, step 5). The i9 run does not settle which the i9
  is. Its walk is within 10–15% of the memory-bound projection, but measurement 1 found the whole
  decode at half the instruction rate the floor assumes.
- **2 MB pages are not priced**: neither model has a TLB, and the faults and zeroing the idea
  removes happen outside the walk's distillate (16% of v0.5.33's CPU is page faults, by the
  moonshot page's ledger). The idea's larger claim rests there, not on the walk.

## Stretch

Not attempted. The owner's condition was that steps 1–5 pass; step 5's projections fell outside
every measured interval (directionally better than R4, still too large), so the parametric and
symbolic programs were left for after the L3 latency input is added.
