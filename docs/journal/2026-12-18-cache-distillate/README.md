# Recorded distillates: computing cache behaviour instead of guessing it

*18 December 2026. Claim `cache-distillate`. Research only: no decoder change. The recorder and
its results are in [research/distillate/](../../../research/distillate/README.md); the projectors,
a separate crate with no mibz2 dependency, are in
[research/projectors/](../../../research/projectors/README.md).*

The [release model](../2026-12-17-performance-model/README.md) placed changes correctly but
sized them badly. Its spill term, R4, named the wrong CPU change for both releases that test
workers sharing the L3, and its gains ranked against the measured ones at 0.20. The
[blog post on describing performance by a program](../../site/blog/2026-12-17-performance-described-by-a-program.md)
proposed the remedy that CFAR ([Iyer, Argyraki and Candea, OSDI 2024](https://usenix.org/system/files/osdi24-iyer.pdf))
uses for packet-processing code. Record how the code touches memory once, in a *distillate*,
then ask that record questions with *projectors* that know nothing about the code. This entry
reports what that bought.

## What was built

**A recorded distillate of Open's walk.** CFAR derives its distillates by symbolic execution.
Open's walk is an unbounded pointer chase, which symbolic execution cannot summarise, so this
distillate is recorded instead. A safe copy of the settled tour (`Arena::try_walk_settle`) is run
on the inputs the real decoder built for each block, at the decoder's own buffer addresses. Each
access is logged with its kind, address, size and stage, and with *the earlier load its address
came from*. That last field is what CFAR lacks and what a decoder that keeps many loads in flight
needs. On all 233 Open blocks of the pinned Wikidata file, the copy's output and checksum are
byte-exact with both of the decoder's routes.

**A second recorder for whole kernels.** Valgrind's Lackey traces every data access of the
unmodified binary. A small driver that compiles unchanged from v0.5.0 to master gives a
worker's whole decode at any tag. These logs have no dependences.

**Four projectors** read the same plain format ([FORMAT.md](../../../research/projectors/FORMAT.md)):
- a footprint projector: working set and exact LRU reuse distance, machine-free;
- a cache projector: set-associative caches, cores sharing a last level, an i9-10900K model;
- a latency projector: *work* (loads, and the level that served each), *span* (the longest
  chain of dependent loads) and an estimated time, bounded by the fill buffers;
- a what-if transform, `--scale REGION=N/D`: for example, 16-bit instead of 32-bit links.

## What each projector predicts, and how it compared

**Footprint.** Open's walk touches 1,382 KiB a block on average (1,166–1,846). Most of it is the
879 KiB output, written once. The links table is the part reused at long distance: 4.0 bytes a
retained row, correlation 1.000. It exceeds the i9's 256 KiB L2 on 232 of the 233 blocks. This
matches the earlier, independently measured footprint census of 1.352 MiB.

**Cache.** The VM has no hardware counters, so the reference is Cachegrind. On the same trace of
the real binary, the projector's Cachegrind-shaped machine matches Cachegrind's L1 misses within
0.014% and its last-level misses within 0.41%. The recorded copy's walk has 1.8% less footprint
than the real walk, and 4–7% fewer misses on the i9 model; its extra accesses are stack spills
that hit L1. Under the i9 model, the walk misses L2 and hits L3; ten workers' walks fit the
shared L3 together.

**Latency.** This was tested out of sample on the VM. The VM's latencies and clock were measured
first by a pointer-chase probe. The walk's time was then predicted for every block and committed,
and only then was the real walk timed (25 decodes, minimum per block).

| | per block | per retained row |
|---|--:|--:|
| predicted | 275.7 µs | 2.37 ns |
| measured | 354.6 µs | 2.49 ns |

The level was 22% low, almost all of it a fixed cost per output byte that the instruction floor
underprices. The slope, what one more or one fewer row costs, was right within 5%. That slope is
what a change's size depends on. On the VM the walk's links fit L2, and the longest dependent
chain is only 7% of the time.

**The two releases R4 got wrong.** The release model was kept as it was, with only R4's price
replaced by the projectors'. The workers' whole decodes at the four tags were replayed with *n*
workers sharing the model L3. The prediction was committed (`ef1670ce`) before the comparison.

| Release, threads | measured CPU | projectors | R4 |
|---|--:|--:|--:|
| 0.5.10, 8 | 0.951 | 0.878 | 0.619 |
| 0.5.10, 10 | 0.906 | 0.829 | 0.525 |
| 0.5.10, 20 | 0.939 | 0.829 | 0.524 |
| 0.5.1, 10 | 1.104 | 0.971 | 1.007 |
| 0.5.1, 20 | 1.289 | 0.937 | 0.971 |

The projectors cut the gain error for 0.5.10 from 5–8 times the measured gain to 1.8–2.8 times.
They get its shape, larger at seven workers than at six, which R4 could not. Neither the
projectors nor R4 land inside any interval. For 0.5.1, both give the CPU change the wrong sign.
The diagnosis, made after the comparison, has three parts:
1. **The footprint R4 used was wrong.** The diet cut Open's *touched* footprint by 23%
   (3,560 → 2,736 KiB), not by the 72% of the scratch figure.
2. **The gain sits on a cliff.** Priced at each worker count, the two kernels differ by −39 µs a
   block at four workers, 60 at five, 276 at six and 423 at seven. The measured savings, 111 and
   232 µs, sit where five to six workers decode Open blocks at once. In the real pool 198 of the
   431 blocks are not Open, and workers wait. How many workers overlap is a property of the pool,
   and it decides most of the gain.
3. **An L3 access gets dearer as cores are added.** The i9 has already measured this. From 8 to
   10 cores, task-clock rose 34% with LLC misses unchanged (`bench-text-walk-l3`,
   [dead-ends row 88](../../../frontier/dead-ends.tsv)). Lazy Cells, 0.5.1's kernel, is L3-bound.
   A projector whose L3 latency is constant can find only capacity spill, and here that is a
   third of the rise.

R4 failed for two separable reasons. The projectors fix the first, the footprint, by counting it
from the code. The second, the price of an L3 access as cores are added, is an input they still
lack. The next version should take it from a measured curve of latency against active cores, as
the probe already measures latency against size. A true-LRU L3 spills too cleanly past its
capacity. A dynamic-insertion L3, tried as a check, spilled more, so the replacement policy is
not the missing piece.

## What it says about the three moonshots

**Idea 4, merging unsplit runs before construction.** Its cache claim is that 16-bit edges make
the walk's table L2-resident. That is mostly true of the table. On a real block with the cut's
65,112 rows, halving the links' width cuts the chase's L3 loads by 70% and the walk's memory time
by 21%. The claim that "each block fits one core's cache" is not true of the walk. Besides its
output, the walk reuses about 6 bytes a retained row, plus 57 KiB of spelling. That is roughly
307 KiB for the median block after the cut, and 476 KiB for the mean block, which still needs
32-bit edges. Both exceed the L2. The idea's own "123 KB" is the median block's links alone.

Priced on the i9 model, the walk saves 164 µs a block at the idea's census. That is between
the two frozen prices of `7508b951`, 304 µs (v1) and 81 µs (v2), and inside neither's band.
The frozen prediction itself was not tested, because the swarm's build (#3654, read back in
#3657) never reached the census. At that build's actual 15–22% cut, the walk saves 55–81 µs.
Its construction, which grew with strips, would cost more than that.

**Idea 2, construction without placeholder pieces, and idea 5, building backwards.** Both
promise structures that fit L1 or L2: a 56 KiB arena, and a 3 KiB cursor table in place of 256
queues. But Open's construction is not limited by cache capacity now. It touches 1,733 KiB a
block, yet its reuse distances are short (median 0 lines, 90th percentile 8). A 32 KiB fully
associative cache would miss 2.1% of its line accesses, against 0.74% that are first touches
and would miss in any cache. Neither idea can gain much from fitting a cache, because almost
nothing is lost to capacity. Their real gains, if any, are fewer first-touched lines and fewer
stores, which are 61% of construction's accesses. Those are the counts to screen them on.

**The compound claim** (Neon 10) is that ideas 2, 4 and 5 together bring a worker below 350 KiB,
so that twenty workers fit the L3. A worker's decode touches 1,751 KiB at master, and 879 KiB of
that is the block's own output, which none of the three removes. Ten workers' 17.5 MB fit the
20 MiB L3; twenty workers' 35 MB do not.

## What remains

- **A load-dependent L3 latency**: the missing input for every sharing question.
- **The pool's overlap**: how many workers decode Open blocks at once, counted from per-worker
  busy intervals. With it, 0.5.10's gain can be projected at the measured overlap rather than the
  plan's worker count.
- **One i9 counter run would score the spill directly.** It would count LLC misses per output
  byte for Open at 6 and 7 workers, before and after 0.5.10. It was not registered, because
  steps 1–5 needed only existing measurements. The projector's numbers for it are frozen in
  [research/distillate/README.md](../../../research/distillate/README.md#step-5-the-two-releases-the-old-model-got-wrong):
  31,635 and 44,585 DRAM line fills per worker and block before the diet, and 8,128 and 16,308
  after.
- **The i9 run and the curve** were then done at the owner's direction: the spill counts held, the
  price per spilled line did not, and the curve is steep only past eight busy cores
  ([i9-run.md](i9-run.md)).
- **The stretch goals** (parametric programs, symbolic execution of the table-driven front end)
  were not attempted. They were conditional on steps 1–5 passing, and step 5 did not.
