# Where the ten places go

26 December 2026. Read [the protocol](PROTOCOL.md) first. This ledger
precedes the intervention list. Baseline source, manifest, lock, toolchain and
`examples/ab.rs` agree with 0.5.38. From the repository root with
`origin/evidence` fetched, run

    p=research/composition-probes/direct-handoff-volume
    python3 "$p/ledger.py" | diff -u "$p/ledger.txt" -

[The tables](ledger.txt) give immutable receipts, hashes, individual release
calls, and both means and medians where needed. [The reader](ledger.py)
checks job, host provenance, pins, exits, bundle at its publication commit and
the frozen evidence tree, SHA-256 sidecar, grids, inputs and recorded outputs.
The release harness checks length and a short hash, the stage harness a
decoded SHA-256 on the first repetition. The contended probe checks success
and length and records a one-copy source hash, no decoded digest. These
records have different strengths. No timing below comes from a VM.

## What can be answered at 0.5.38

The 12 unrestricted ×4 rounds give 125.7675 ms median at 10 requested,
6.6695 GB/s for 838,800,784 bytes. Capacity is 1,257.675 worker-ms. The
goal at the same width is 838.8008 worker-ms, a cut of **418.8742 worker-ms
or 41.8874 ms wall** (33.31%). Even perfect packing of the existing work
appears short by about 37 ms. In particular, winning the entire space
between block timers would not explain the target at historical prices.

There are two different residuals. T is API elapsed time. B sums elapsed
time inside block stages over the ten simultaneous places. C sums actual
in-call CPU time, user and kernel, including stalls while scheduled.

* **Outside block brackets** is 10T − B. This includes active discovery,
  orchestration, and any uncovered time outside brackets. There is **no
  matched B** for the 0.5.38 release calls. Page faults that occur inside
  spelling already belong to B.
* **Unoccupied capacity** is 10T − C. This includes the nine places lost
  during a serial interval, sleeping, scheduling and the end of the last
  worker. It omits active spinning and scheduled cache misses. With C fixed
  and at most ten busy places, this divided by ten is the largest possible
  wall saving from packing. C also lacks a direct counter in the release
  rows. A proxy and two older in-call measurements follow.

`examples/ab.rs` (`whole`, `child`) reads the file before the API timer,
hashes and frees after it. Use `api_s`, regardless of generic harness
metadata. The 10-request ×4 median child wall is 231.70 ms, read 17.23,
verification 55.04, everything else outside the call 32.41 (row medians).
Child CPU 1,314.25 ms would exceed 10T if attributed wholly to the call.
Sampler and held spinner CPU are subtracted by `ab`. The sampled run queue
(0.20 ms median) can miss whole short-lived threads and excludes sleepers.

For a rough check only, charge one busy place for every non-API millisecond
inside child wall. Write P = child CPU − (child wall − T). Waiting outside
the API inflates the estimated hole. Startup CPU outside child wall shrinks
it. On the means of the **same** ×4 10 rows,

    10 × 126.6557 = 1,266.557 worker-ms
                  ≈ 1,216.522 attributed to call CPU + 50.034 left uncovered

Rounding at the last digit. The median per-row remainder divided by ten is
4.948 ms. P/T spans 9.552–9.625 workers. This passes the plausibility
check, without establishing an exact bound on this release. The missing
part of the 1,216.522 split between actual decoding, discovery, locks,
faults, cache traffic and other costs remains unknown.

| 0.5.38 unrestricted | requested | T median ms | P/T median | uncovered proxy /10 ms |
|---|---:|---:|---:|---:|
| ×1 | 10 | 36.404 | 8.779 | 4.446 |
| ×1 | 20 | 36.311 | 8.777 | 4.425 |
| ×4 | 10 | 125.7675 | 9.609 | 4.948 |
| ×4 | 20 | 126.022 | 9.595 | 5.114 |

Four copies leave a similar hole in milliseconds. A line through 1 and 4
at ten has intercept 6.616 ms, slope 29.788 ms per copy. It describes two
sizes only. Cold work, page effects, and changed parallelism also affect it.
The 20/10 median ratio is 1.0020. Forecast A hits on sample count, range
and agreement. Both request counts select ten places including the caller
on this topology. This pair gives **no SMT scaling experiment**.

## Which work is inside the stage totals

Use only 0.5.33 `stage-counters-i9` first calls, one each for the core and
two top-down passes per layout. Means keep the identity exact. Stage
intervals come from `harness/stage_perf.rs`, `credit_current`, an elapsed
clock and a stack. Child intervals displace the parent. M is `magic_scan`
and O is `other_overhead` including setup, queue operations and waiting
inside a thread guard. X is the rest of 10T, including missing worker
lifetimes. T and G/10 are wall ms or their equivalent, other columns are
summed elapsed worker-ms. G = 10T − B = M + O + X.

| first | T | 10T | B | M | O | X | G | G/10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| default | 156.873 | 1,568.733 | 1,445.204 | 27.693 | 27.620 | 68.217 | 123.530 | 12.353 |
| JCC32 | 157.174 | 1,571.737 | 1,441.994 | 28.319 | 28.364 | 73.059 | 129.743 | 12.974 |

**Forecast miss** on <10 ms outside block stages. All six first calls
exceed it. The search share of 2.77 and 2.83 ms equivalent hits 2–3.
The caller's own stripe averages 3.93 and 4.15 ms. These aren't durations of
the complete discovery barrier. The two waves contribute 18 worker
lifetimes plus one main guard, never 19 simultaneous decode places. Only
0.057 and 0.058 ms of the main lifetime lie outside the guards. X is
overwhelmingly other places. It mixes start skew, profiler setup, imbalance,
joins, last blocks and teardown. A separate time for each is unknown.
Each guard also calibrates 64 empty reads before accounting, and every
transition reads counters. Even first calls are instrumented.

| Within B, worker-ms | default | JCC32 |
|---|---:|---:|
| compressed header and Huffman scan | 147.341 | 147.275 |
| MTF and RLE2 | 136.222 | 134.855 |
| first pass | 142.110 | 141.003 |
| induction | 225.307 | 225.594 |
| wiring | 82.159 | 82.031 |
| chase or walk | 176.002 | 175.698 |
| BWT fallback | 0.821 | 0.799 |
| spelling | 465.888 | 465.429 |
| RLE1 | 16.252 | 16.347 |
| CRC bracket | 53.103 | 52.962 |

The old partitions are obsolete in detail. The shipped ranks front now
does first-pass work, and spelling includes output stores and their faults.
`stage_counters.rs` keeps the vector only in repetition zero. Later means
T = 193.973 and 192.478 ms and G/10 = 55.071 and 53.034 include drop.
Subtracting a generic free cost cannot turn these into first-call samples.
The same archive's 1t rows time `decode`. Their 1,101.44/1,109.53 ms
means are a different entry point with different settlement boundaries.
No subtraction across these routes, layouts or releases.

## Occupancy and first touches on a common older base

0.5.35 decoder `de62367f`. Means over the same calls in each row, with
direct in-call `getrusage`. U and S are user and system core-ms. H =
10T − U − S. The first three rows are lap zero of output-reuse. `api`
exercises the public direct route, `0` the fresh research path, `S` keeps
scratch **after** the first call. The last row uses contended-first-touch
time trials. Results are given before any free of the returned output.

| default, ×4 | n | T | U | S | H | H/10 | minor faults |
|---|---:|---:|---:|---:|---:|---:|---:|
| api | 12 | 138.106 | 1074.725 | 256.008 | 50.327 | 5.033 | 218358 |
| 0 | 12 | 137.511 | 1076.967 | 255.400 | 42.745 | 4.275 | 218477 |
| S | 12 | 134.988 | 1072.408 | 255.125 | 22.343 | 2.234 | 218369 |
| contended | 7 | 136.491 | 1073.899 | 243.400 | 47.610 | 4.761 | 218254 |

The <5% forecast holds. JCC32 api gives 5.154 ms equivalent on 140.204 ms.
The older `0` first-call median H/10 is 4.229 ms vs 2.232 for `S`.
The difference does not identify which teardown mechanism was expensive.
In `research/whole-output-provisioning/r3/probe.rs` ten workers spin 100 ms
once before six calls in the **same** process. Applying P to that process
overshoots measured CPU by 149.39 core-ms per api call (median six-call
error divided by six). Less nominal (10 − 1) × 100 / 6 gives −0.61.
`ab` pre-spin, when present, happens in the parent. This cross-check shows
the sensitivity to process boundaries.

A fresh 838,800,784-byte destination crosses at least 204,786 4-KiB pages
(check alignment). The difference from 218k minor faults includes scratch,
stacks, metadata and any refaults. It is not a per-allocation count.
The contended counter passes are separate groups of three at 100% enabled.
Medians for ×4 10 include 6.453 billion cycles (1.160 billion kernel),
54.81 million LLC misses, 26.86 million offcore RFOs, 2.15 million store
walks and 1.547 billion `stall_mem` cycles. Memory controller counters
show 1,442 MiB read and 1,851 MiB written, machine-wide. Stores, misses,
page handling, stall counters and B overlap. None can be added to the
ledger as a fresh slice. Kernel symbols failed in the archive. The time
spent specifically on queue traffic, coherence and page zeroing is unknown.

The same-mapping control writes 838,765,216 bytes in 932 segments.
With 4,500 ns of compute per page, median fresh minus populated wall is
127.083, 16.674 and 12.465 ms at 1, 8 and 10 workers. At 10 the fresh
system time is 186.365 core-ms vs 155.981 at 1. The extra kernel demand
is about 3 ms equivalent. Populated workers also get dearer at 10. With
zero pacing the wall sign actually flips at ten (33.245 vs 52.271 ms).
This is a control for contention and overlap. Pre-population happened
outside the bracket. It estimates neither a fresh-vector saving nor a
portable price per fault. See the 23 December contended-first-touch
journal for the other mappings and the model residual.

## Where a thread comparison changes the work

`src/lib.rs` tries `decode_parallel_direct` then `decode_parallel_shaped`.
`parallel::whole_output_workers` needs general kernels, unlimited quota,
shared affinity, ≥8 physical cores and a request at least as large as that
physical count. The budget may reduce the pool for lighter files. On this
workload 10 or 20 unpinned gives ten direct workers. Pinned one CPU per
core or fewer requested than cores goes through streaming. A streaming
request may have extra helpers. Do not calculate lost capacity from the
requested thread count there.

| 0.5.38 ×1, 10 rounds | allowed CPUs | route from source | T median ms |
|---:|---|---|---:|
| 1 | 1 | stream | 394.483 |
| 8 | 0–7 | stream | 52.163 |
| 10 | 0–9 | stream | 47.796 |
| 20 | all | direct | 36.684 |

No matching ×4 1 or 8 release cell. The earlier low-thread evidence
(`db20935f`, before the ranks adoption) **records** the route. Default
first-call medians over 12 rounds follow.

| input and request | actual | ms | (U+S)/T |
|---|---|---:|---:|
| ×1 pinned 1 | stream | 396.294 | 0.998 |
| ×1 unpinned 1 | stream | 314.687 | 1.348 |
| ×4 unpinned 8 | stream | 169.039 | 9.740 |
| ×4 pinned 10 | stream | 177.216 | 7.539 |
| ×4 unpinned 10 | direct | 138.615 | 9.618 |

There are nearly as many active CPU places in the unpinned 8 stream as in
10 direct. Differences include work volume and the final copy. Even the
matched contended 8 and 10 groups change affinity and assembly. The
separate paced sweep holds the operation fixed. A direct-call scaling
curve and the price of shared-cache contention in current production
remain open. The 0.5.35 planner's calibration is stale. It cannot fill
those blanks.

## Ownership and repeated work on the current source

Paths below are relative to `src/`. The words "checked again" describe a
data dependency. A speculative guess, a validity proof and a caller-visible
error are different promises. Duplicating a cheap check may be necessary.

| Boundary | What arrives | What is done or determined again |
|---|---|---|
| `parallel.rs` to `placed/contiguous.rs` | Requested width and detected kernels, machine affinity and quota choose the route. | `Decode::new` detects kernels again. Budget checks a smaller actual width. The discovery wave has already been sized. |
| `pooled.rs` and `magic_avx2.rs` to `candidates` | Disjoint probe intervals and a confirmed 48-bit magic at a precise bit, capped at 16,384 candidates. | Each stripe collects its own vector, all join, offsets are appended. This pass knows no trusted block ends, sizes or levels. The compact header reader consumes the magic again. |
| `Decode::new` to `contiguous/budget.rs` | A header sniff for every offset gives the latest plausible level. A genuine new stream may use the same level. | The budget sniffs the first and each subsequent offset again to isolate likely one-block streams. It estimates a capacity and a worker weight from adjacent bits. The decoded lengths are still unknown. |
| `block.rs` to `runs/ranks.rs` | Each worker has a compact symbol array, exceptional 256 positions, BWT primary row, header CRC, level-derived max length and the exact end bit. | The ranks front tests eligibility, classifies symbol bytes in bitmaps, counts literals, runs MTF/RLE2 and determines the real n. It can decline. The untouched symbols then feed the ordinary front. A block's end and the next start are independently discovered. |
| `runs/ranks.rs` to `open.rs` | Queued ranks, strips, per-byte counts and mark already exist on ranks success. No ordinary run-record pass on that success. | `construct_ranks` copies 3 words per strip to mutable edges, builds starts, induces the dictionary and wires edges. Rank caps, link widths and dictionary capacities are different tests. The older first-pass price cannot be spent a second time. |
| `open/interval_rle.rs` to `open/out_tail_tour/program.rs` | `edited_length` has the final length after dictionary edits. The links name the words. | `record` chases links and writes two-byte codes into linked pages, storing first, last and tail count per segment. `capture` swaps slots, widths and long bytes into the program. No deep copy of the dictionary at publication. A failed attempt still has an independent fallback. |
| `Decoder::plan` to `Pool::take` | A plan gives end bit, level, output length and expected block CRC. A movable Buffer owns its tape and boxed program or ordinary pre-RLE bytes and runs. | A planner publishes under the mutex. A worker reacquires it for work. Only a contiguous length prefix permits a unique destination interval. `front` advances on assignment, before actual completion. A ready finish wins, otherwise up to 4 × workers plans can be outstanding ahead of that prefix. Waiters are notified on prefix progress. |
| `Buffer::finish` to buffer recycling | The recipient may be a different worker. It has the actual destination and stored CRC. | `Program::emit` reads the code pages, widths and dictionary to recover bytes, folds CRC over completed tiles and checks the actual length. A settled fallback already has a CRC and only copies. Other cases plan runs then execute them or CRC a literal scratch before copy. No final whole-vector assembly on direct success. Finished buffers return to a shared free stack, separate from worker-private decode scratch. |
| `Decode::epoch` to `budget::attempt_with` | All assigned ranges are complete at the join. State holds the planned prefix, pending buffers and exact next need. | Growth rebinds an unassigned tail and may move a prefix. It does not plan those blocks twice. On final success `valid` walks the bit chain, checks real stream headers, each start, level, end and combined CRC, including end markers and concatenation. Vector shrink and scratch release precede return. |
| Refusal to public API | No speculative output or guessed error is trusted. | Ordinary streaming re-reads the input and owns the exact failure or success. This is essential on false magics and damaged streams. There is no evidence of whole-attempt fallback in the matching successful direct instrumentation. The release rows have no per-block counters. |

A normal run does not copy the complete Program across cores by value.
How much tape or dictionary data crosses caches, who consumes it, how often
each refusal is reached, the number of waits, time of the last prefix and
the cost of recounting or rereading any representation on 0.5.38 have no
matching counters here. The earlier `local-finish-schedule` trace and
`epoch-edge-scratch-ownership` results do not establish these i9 splits.
The dead-end register and the held arms remain in force.

Next checkpoint is a priced set of interventions against these separate
budgets. No candidate has been built or timed for this ledger.
