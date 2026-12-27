# Ledger: what a fresh output costs, observed on the i9

Source `29ce1ebc` (v0.5.38 and #4027). i9 rows come from bundles on `origin/evidence`; `ledger/read_evidence.py` checks
their SHA-256 and prints `data/i9-observations.json`. "Transfers" says whether a figure still holds for this source.

## 1. Observed on the i9

| quantity | value | source of the row | transfers? |
|---|---|---|---|
| `decode_parallel`, x4, fresh, 10 threads | 125.77 ms (20 threads 126.02; x1 36.4) | 0.5.38 release bundle | current |
| whole process, x4 | 1,314 core-ms, 926 MB peak | same | current |
| kernel time in the call | 251 to 254 core-ms for 219,900 faults: **1.14 us a fault** | decode-into, 0.5.35 | price yes; count 220,700 now (VM) |
| kernel cycles a fault | 5,308 in the call; 4,270 in a paced ten-worker micro-benchmark | first-touch | yes |
| writing a page just zeroed / already populated | 1,053 / 2,133 user cycles | first-touch | yes |
| DRAM a page: fresh / populated | 1.06 R + 4.12 W / 4.01 R + 3.99 W KiB | first-touch | yes |
| DRAM, whole call, 0.5.35 | 1,442 MiB R + 1,850 MiB W | first-touch, in the call | **no**: 0.5.38 unmeasured |
| L3 misses, whole call, 0.5.35 | 54.8 M; L2 misses 180 M | same | **no** |
| later calls, nothing kept / output kept / scratch kept / all kept | 137.9 / 123.4 / 132.0 / 116.3 ms | output-reuse, 0.5.35 | differences roughly; not levels |
| caller's free of the output, after the call | 38 to 45 ms, 0.2 us a page | decode-into | yes, and outside the call |

## 2. Serial time at the end of the call: a replication

`model/serial_gap.py` takes wall minus CPU/10 per call: time when some worker is not running. Arms that free scratch
inside the call against arms that keep it, first calls only:

| | x4 | 1,200 distinct blocks |
|---|--:|--:|
| nothing kept - scratch kept | 2.04 [1.80, 2.29] ms | 4.11 [3.74, 4.53] |
| threads kept - threads and scratch kept | 1.91 [1.69, 2.13] | 3.59 [3.13, 4.05] |
| output kept - all three kept | 2.40 [2.23, 2.58] | 4.22 [3.87, 4.58] |

**Not new.** `local-finish-schedule` read the same rows on 23 December (4.2 ms serial or idle, 2.2 with scratch kept; its
`i9_gap.py`). What is added here is the interval, two more contrasts, and a cause that fits the size: the caller drops ten
decoders and up to 43 program buffers alone, and 14,000 pages at 0.15 to 0.2 us are 2.1 to 2.8 ms.

Freeing by the workers was built twice and stopped twice, on a 4-CPU VM (#3912 and `local-finish-schedule`).

- On x4 those tests could not have seen it: the release there takes 0.56 ms of 288 (6,500 pages, four workers), and the
  interval was 1.5% wide on each side. On the i9 it is 1.6% of the call.
- On text they could, barely: 1.0 ms left the tail and the call did not get shorter, 1.004 [0.984, 1.024], with CPU up 2.2%.

So the size is known on the i9, and whether workers can absorb it there is not. Only the i9 can say. It is not a route
to reopen here without a new premise.

## 3. Pages beyond the output, this source (counted on a VM, `census/`)

| | 1 worker | 10 workers, x4 | 10 workers, x1 |
|---|--:|--:|--:|
| all allocations of 32 KiB or more | 1,202 | 15,003 | 12,422 |
| page tapes (`program.rs:118`) | 126 | 4,284 in 39 | 3,459 in 39 |
| rank queues and word arena (`ranks.rs:342`, zero-filled whole) | 348 | 3,480 | 3,480 |
| links (`open.rs:765`) | 227 | 2,188 | 1,963 |
| run-order symbols (`mtf.rs:934`) | 125 | 1,616 in 15 | 966 |
| word spelling, slots | 100 | 1,850 in 54 | 1,360 |

The rank-queue buffer is zero-filled whole on first growth and never reached in full. Two checkers in wave 1 replaced the fill
with a demand-zero allocation and counted whole files at ten workers: 3,480 pages fall to 2,093 to 2,224 on x4 and to 1,765 to
1,795 on x1. So **1,260 to 1,390 pages (x4) and about 1,700 (x1) are cleared, faulted and freed for nothing**, on the first call
in a process only: later calls get recycled heap memory, which `calloc` clears in full. The same trial left the links at 2,185
to 2,208 pages, so those are used.

**Corrections, 26 December.** This section first said "about 122 pages used by any later block, 2,260 wasted". That came from
four short windows; over a whole file one worker reaches 301 of the 348. It also said the fill was handed to A2 (#4104). A2's
patch does not touch it. The same change was built in call-scratch-acquisition (#3987, branch `claude/project-thread-pioo0h`),
which Louis parked on 24 December. It stays parked and is not built here.

**These pages are paid in every call.** The i9 counts 219,516 faults in later x4 calls against 218,451 in first ones (0.5.35): what
the caller frees goes back to the kernel. A VM reuses some of it.

x1 pays nearly the same scratch as x4, so it is a fifth of all its faults. The i9 count at 0.5.35 was 13,700 to 14,700.

## 4. Unknown, and not invented

- DRAM traffic, L3 misses and stage cycles of 0.5.38 on the i9. A2's registered run would give the first two.
- (Corrected in wave 3. The gap below was not measured at equal load, and "it is mostly memory being busier" was refuted as an explanation: it
  remains unexplained. The 4.9 ms is against the 0.5.35 baseline, 4.3 ms against the other one on file. Batching 32 faults took 2.6 to
  10.2% off kernel cycles, not 2.6 to 7.5. Reordering first touches at 4 KiB does not recover it.)
- Why a fault costs 1,040 cycles more in the call than in the micro-benchmark (49 core-ms, 4.9 ms of wall at 0.5.35,
  `docs/journal/2026-12-23-contended-first-touch.md`). **It is in the faults, not beside them:** with output, scratch and threads
  all kept, the same pool, locks and wakes run on 342 faults and 1.9 core-ms of kernel time (output-reuse, `BSW`, later calls). So
  everything the kernel does that is not a fault is worth at most 0.2 ms of wall. Batching 32 faults at a time took 2.6 to 7.5% off
  kernel cycles and gave it back in user time (prefault-128k).
- What a store that hits L3 costs on the i9 (5 to 7 cycles is derived), and what clearing a 2 MiB page costs there. The signs of
  hosted links and of 2 MiB output rest on these two.
- The i9's L3 replacement policy, and so the size of any saving that depends on lines surviving in it.
- How many program buffers are alive at once on the i9. 39 to 43 on a VM with ten threads on four CPUs; 24 to 30 on ten equal cores
  in three simulations that include the file's short blocks. (This entry first said 14 to 17, and that the page counts above are 2,500
  too high. That replay had left the short blocks out. A short block takes a whole program buffer and keeps it until the front
  reaches it: 792 of x4's 1,724 blocks do.)
- Whether the i9 boots with `init_on_alloc` on. It decides whether a 2 MiB page is cleared once or twice there.
- Whether the serial time in section 2 is the same at 0.5.38. The freed pages are about as many.

## 5. The strip-constructor run (added 27 December)

`bench-strip-constructor-lb64-i9`, 128 rounds, 0.5.38's source, x4, ten workers: stock median 126.8 ms in the default layout; H81 less stock -1.05 +- 0.37 ms, b2v9 less stock -0.96 +- 0.39 ms, both
layouts averaged. LB64 less b2v9 +5.21 +- 0.42 ms of wall and +47.6 +- 4.2 ms of processor time. Paired spread 3.3 ms in one layout, 2.3 for the average of two. `i9-4111/`.
