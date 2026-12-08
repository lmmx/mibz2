# What evicts the walk's working set under concurrency? An injection test

Investigation `decoder-composition--pool-contention-competitor` (lead 0; the question
[#2873](https://github.com/lmmx/mibz2/pull/2873)'s readback leaves open and
`docs/journal/2026-12-08-routing-and-spelling/README.md` §13:06Z names). Registered
8 December 2026, **before any timing**. Diagnostic only: no production path, adoption or release
gate changes.

## Question

The per-thread counters (`../pool-thread-counters/`, receipt
`receipts/bench-pool-thread-counters/20261208T112858Z-5ba9b1e5e431`, VALID) found that the whole-block
pool's extra decode cost at the default window is concurrency, not the pool's design, and that
it sits in the Open walk's demand loads that miss the shared L3: at about 7.1 active decoders
they miss 6.8 times as often as at window 9's 3.7, +92.6 core-ms of DRAM stall. Per-thread
counters belong to the requesting thread, so they cannot say whose lines displace the walk's.
The candidates named there are the other walks' tables, their output streams and the blocks
waiting for delivery (test B, `decoder-composition--pool-delivery-delay`, prices the last).

**At window 9, which kind of concurrent memory activity, added on its own at the rate the default's
extra decoders add it, raises the walk's DRAM stall towards the default's: reused capacity (the
analogue of other walks' tables), streamed cold reads (the analogue of the oracle stores the walk
borrows), or a write-allocate output stream?** And does the walk lose L2 prefetch coverage when it
happens?

## Post-hoc reading of the counters bundle (leads, not verdicts)

`posthoc.py` reproduces these from `raw_runs.jsonl` in bundle
`pool-thread-counters/run-20261208T112903Z.tar.gz` (evidence branch, sha256 `0504257c…818f`,
checked). None of these comparisons was frozen before that run. Medians over 12 rounds, default
window (PCa0nL) against window 9 (PW9Ca0nL), paired bootstrap 95% intervals of the median
difference.

1. **The output reaches DRAM at the default and almost never at window 9.** Memory-controller
   writes over the timed decode: 1,062.6 against 171.8 MB, +889.3 [+822.2, +1,006.1] MB, against
   838.8 MB of decoded output; reads +956.7 [+873.9, +1,122.2] MB. At window 9 the recycled output
   buffers are rewritten while their lines are still in L3; at the default nearly every output
   line is written back and read again for ownership. This is the largest traffic difference
   between the arms, and the cause is not separated by these counters (the controller is
   system-wide). The closest prior, `pooled-buffer-affinity-i9` (STOP, 8 December,
   `research/pooled-division/buffer-affinity/`), points the same way: recycling a worker's own
   buffer instead of the most recently freed one moved +0.6 to +0.7 GB more DRAM per decode, so
   the shared LIFO's recency, which keeps a just-consumed buffer in L3, is what saves output
   traffic.
2. **The walk's L2 prefetch requests fall by 22% per block while its demand L3 misses rise.**
   Per invert window (one Open block), workers: L2 prefetch requests missing L2 1,502.1 against
   1,916.1 KB (-429.6 [-447.2, -377.2]); demand reads missing L3 130.9 against 19.1 KB
   (+112.1 [+105.7, +122.3]); L2 non-silent evictions 1,604.2 against 1,607.0 KB and offcore data
   reads (demand and prefetch) 1,345.5 against 1,376.9 KB, both nearly unchanged. The same lines
   pass through L2, but fewer arrive by prefetch, so more are demanded, and some of those miss
   L3. Prefetch requests fall in every part (read -76, front -47, finish -376, the caller's
   delivery -218 MB). Lost prefetch coverage under memory load is therefore a candidate
   mechanism beside eviction, and the injection test reports it separately.
3. **Waiting blocks are mostly not evicted before delivery.** The calling thread's delivery reads
   860.9 MB that missed its L2, of which 52.7 MB missed L3 at the default (6%) and 4.1 MB at
   window 9. As victims they lose little. Whether they displace the walk's lines is test B's
   question.
4. **In this cell the walk's "tables" are oracle stores read cold.** The construction store holds
   120.6 MB for 233 distinct Open blocks and the supplied-codes store 106.3 MB; replayed four
   times (Wikidata x4), the walk borrows 907.7 MB of logical store bytes per decode. The walk's L3
   fills at window 9 are 889.6 MB (H2 `LONGEST_LAT_CACHE.MISS`, invert). The fit is close but not
   proven. If it holds, part of the contention measured here is a property of the
   construction-oracle cell. The fully real pool (#2875) builds each block's tables in cache
   instead.

## Arms

All five arms run the whole-block pool at nine workers in the pool-thread-counters faithful lending
cell (construction and codes and order supplied, MTF/RLE2 real without the per-byte count, lent
delivery folding every byte, ten requested threads, edge scratch copy skipped). They use the
decoder library at 5ba9b1e5, the counters run's pin, where Test and Miri passed. The child
extracts that library with `git archive` into `target/pool-contention-competitor/lib` and builds
against it, so the kernel and cell are the counters run's.

| arm | window | aggressors (three threads, from just before the clock to the decode's end) |
|---|---|---|
| `PW9Ca0nL` (**base**) | 9 | none |
| `PW9Ca0nL+cap` | 9 | **capacity**: each reads random 64-byte lines of its own 4 MiB set (12 MiB in all, 60% of the 20 MiB L3) at 4.0 GB/s a thread; reused and resident, so almost no DRAM traffic |
| `PW9Ca0nL+read` | 9 | **cold stream**: each reads one word a line through its own 256 MiB ring, sequentially, at 3.1 GB/s a thread (9.3 GB/s in all) |
| `PW9Ca0nL+write` | 9 | **output stream**: each writes whole lines with ordinary stores through its own 256 MiB ring, sequentially, at 2.9 GB/s a thread (8.7 GB/s in all), so each line is read for ownership and later written back |
| `PCa0nL` (**reference**) | 36 (default) | none |

Doses are the default's own rates, frozen from the counters receipt: the default's extra DRAM reads
and writes over window 9 (+957 and +889 MB in about 103 ms, about 9.3 and 8.6 GB/s) for the two
streams; for capacity, the walk's offcore data reads per active decoder at window 9 (about
2.36 GB over 155 ms and 3.7 decoders, about 4 GB/s), over a set the size of three to four extra
decoders' reused data. Each aggressor touches every page of its buffer before the clock and is
paced in 64 KiB steps against its own clock, spinning (`spin_loop`) when ahead. Its realised
bytes and time are recorded. The aggressors are counted by the same part pass as the pool's
threads (role `aggressor`, part `other`) and stopped and joined before the counts are taken.
The code is safe Rust (`#![forbid(unsafe_code)]`), without non-temporal stores.

## Passes

Each arm runs with one part pass a process (`MIBZ2_PART_PASS`, src/phase.rs `parts` at
5ba9b1e5): `H1` (cycles, instructions, `CYCLE_ACTIVITY.STALLS_TOTAL`, `.STALLS_L2_MISS`,
`.STALLS_L3_MISS`), `H2` (`LONGEST_LAT_CACHE.MISS`, `OFFCORE_REQUESTS.ALL_DATA_RD`,
`.DEMAND_RFO`), `H3` (`L2_LINES_OUT.NON_SILENT`, `L2_RQSTS.PF_MISS`,
`OFFCORE_REQUESTS.L3_MISS_DEMAND_DATA_RD`); fifteen cells. There are no uncounted twins: walls
are context here, and the counters run found counted walls within 3% of uncounted ones. The
memory controller's reads and writes are counted around the timed decode in every cell
(idle-corrected per event).

## Frozen contract

As the counters run: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per child. 12
complete paired rounds of the fifteen cells, cell order from `random.Random(20261218 + round)`,
per-child timeout 180 s. One attempt; measurement cap 5,400 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the counters run (failed child, output differs from libbzip2, construction not ideal or
a replay fell back, supplied information missing, scratch copy not skipped, wrong timed path or pool
window, a false magic, decoder plan differs, incomplete grid, temperature unreadable or cell medians
more than 5 °C apart, a counted cell without its pass or with counter errors or the wrong number of
events or without the calling thread, more decoding threads than nine, decode parts on a thread
that does not decode, invert windows not equal to the blocks), plus: an aggressor arm without
exactly `aggr-0`, `aggr-1`, `aggr-2` counted, or whose recorded class, thread count, buffer size or
paced rate differs from its arm's; an aggressor in an arm without them.

**UNMEASURED** if H1's counted cells' summed running time is under 99.5% of their enabled time.
H2 or H3 below that leaves the mechanism readings unmeasured, not the verdict.

**The default's excess** E: the paired (by round) 95% t-interval of the workers' summed invert
`STALLS_L3_MISS` cycles (H1), `PCa0nL` against `PW9Ca0nL`. Unless it lies wholly above zero the
outcome is **GAP-NOT-REPRODUCED** and no aggressor is scored.

**Each aggressor arm X**, paired by round against `PW9Ca0nL`, on the same quantity:

- **REPRODUCES** if its interval lies wholly above zero and its mean difference is at least half
  of E's;
- **PARTIAL** if wholly above zero but under half;
- **NO-EFFECT** otherwise.

Flags, any of which keeps a class from being named alone:

- **DOSE-SHORT**: the slowest aggressor thread's realised rate under 90% of its paced rate (median
  over rounds).
- **CONCURRENCY-SHIFTED**: median mean active decoders (H1, as the counters run) more than 10%
  from the base's.
- **L2-POLLUTED**: the walk's invert L2 non-silent evictions (H3) or offcore data reads (H2) per
  block more than 5% from the base's (paired ratio median). This catches an aggressor that shares a
  physical core with a walking worker, which these tests do not otherwise control.
- **NOT-RESIDENT** (`+cap` only): its own LLC misses (H2) above 10% of the line bytes it touched,
  so it was not a capacity-only aggressor.

**Answer:** `COMPETITOR: CAPACITY`, `COLD-STREAM` or `OUTPUT-STREAM` if exactly one class
REPRODUCES unflagged. If several do, the one with the largest share is named first and the others
listed. `COMPETITOR-FLAGGED` if only flagged classes reproduce. `UNREPRODUCED` if none does: no
single kind of activity at the default's rates suffices, so the excess comes from their
combination or from a competitor not injected (for example the extra decoders' own oracle-store
reuse).

**Mechanism, reported with each class and with E (H3):** the walk's invert demand L3 misses,
L2 prefetch requests and L2 evictions per block against the base's. **PREFETCH-LOST** if the
prefetch requests' paired ratio is at most 0.90 with its interval below 1. Also reported: each
arm's memory-controller reads and writes, each aggressor class's own LLC misses as a share of
the bytes it touched, and walls.

**What the readback must name** (owner, 8 December 09:37Z, as for P1): the operation (which
competitor, through eviction or lost prefetch coverage), its cost in the default's terms (the
reproducing class's share of E, as core-ms of DRAM stall; milliseconds of the 16 moved: 0, as a
diagnostic) and the paired test that would price removing it: for OUTPUT-STREAM, output buffers
kept in L3 at the default's concurrency (fewer bytes in flight, or write-back avoided); for
CAPACITY, a walk with a smaller reused set (lead 0's representation-under-contention test); for
COLD-STREAM, the same test in the fully real pool, where the stores are not read cold; for
UNREPRODUCED, the combined dose (`+read` and `+write` together) at the default's rates.

## What is not claimed

An aggressor is an analogue, not the competitor itself: a reproducing class shows that this
kind of activity at this rate is enough to raise the walk's DRAM stall as much. It does not show
that the pool's extra decoders do it the same way. The test runs in the construction-oracle
cell, whose borrowed stores (item 4) may make it more sensitive to streams than the fully real
pool. Its verdict carries over to the fully real pool only after a paired run there.

## Running it

Workstation: `just submit bench-pool-contention-competitor` at the ready pin. Local smoke (VM, no
PMU: the software pass, three rounds, eight threads):
`python3 research/composition-probes/pool-contention-competitor/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/pool-contention-competitor/test_physical.py`.
Post-hoc reading: `python3 -I research/composition-probes/pool-contention-competitor/posthoc.py RAW_RUNS_JSONL`.
