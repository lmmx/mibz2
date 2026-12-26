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

## 2. New reading: the caller works alone for 2 ms at the end of every call

`model/serial_gap.py` takes wall minus CPU/10 per call: time when some worker is not running. Arms that free scratch
inside the call against arms that keep it, first calls only, where nothing else differs:

| | x4 | 1,200 distinct blocks |
|---|--:|--:|
| nothing kept - scratch kept | 2.04 [1.80, 2.29] ms | 4.11 [3.74, 4.53] |
| threads kept - threads and scratch kept | 1.91 [1.69, 2.13] | 3.59 [3.13, 4.05] |
| output kept - all three kept | 2.40 [2.23, 2.58] | 4.22 [3.87, 4.58] |

`Decode` is dropped by the caller after the join: ten decoders and up to 43 program buffers, one thread. At 0.15 to 0.2 us
a page that is what 14,000 pages should cost. #3912 and #3921's replication stopped worker-owned freeing on a 4-CPU VM,
where even a free release (`leak`) gained nothing, and #3912 recorded that "the i9's 2-3% on first calls is therefore
still unexplained". These rows fit serial time: CPU a worker moves by -0.5 to +1.1 ms on x4, not by 2. The bundle was not collected for this question, so
this is a retrospective reading of archived rows, by an analysis chosen after seeing them.

## 3. Pages beyond the output, this source (counted on a VM, `census/`)

| | 1 worker | 10 workers, x4 | 10 workers, x1 |
|---|--:|--:|--:|
| all allocations of 32 KiB or more | 1,202 | 15,003 | 12,422 |
| page tapes (`program.rs:118`) | 126 | 4,284 in 39 | 3,459 in 39 |
| rank queues and word arena (`ranks.rs:342`, zero-filled whole) | 348 | 3,480 | 3,480 |
| links (`open.rs:765`) | 227 | 2,188 | 1,963 |
| run-order symbols (`mtf.rs:934`) | 125 | 1,616 in 15 | 966 |
| word spelling, slots | 100 | 1,850 in 54 | 1,360 |

x1 pays nearly the same scratch as x4, so it is a fifth of all its faults. The i9 count at 0.5.35 was 13,700 to 14,700.

## 4. Unknown, and not invented

- DRAM traffic, L3 misses and stage cycles of 0.5.38 on the i9. A2's registered run would give the first two.
- What the kernel does in the 1,040 cycles a fault above the micro-benchmark. `kptr_restrict 1`, no profile.
- The i9's L3 replacement policy, and so the size of any saving that depends on lines surviving in it.
- How many program buffers are alive at once on the i9 (43 on a VM with ten threads on four CPUs).
- Whether the serial time in section 2 is the same at 0.5.38. The freed pages are about as many.
