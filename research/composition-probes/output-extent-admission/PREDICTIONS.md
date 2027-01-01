# Frozen before any timing of this design (1 January 2027, 13:30 UTC)

Investigation `decoder-composition--output-extent-admission`, started 13:19 UTC. Reassess at 14:19, stop by 14:49.
Source: published 0.5.42, `139e39d32f`, with `extents.patch`. VM: 4 vCPU, the direct route forced at 4 workers.
Nothing here has run on the i9, and no result here can adopt anything.

## Exact prior evidence

- C4's whole-output study (`research/c4-whole-service-0542`, `880a799eab`): on the i9 at ten threads, chase and
  spelling spend 210.7 of 1,002.0 core ms in the kernel, 1,029 ns for each of 204,785 output pages. A2
  (`research/byte-run-lifetime`, `82fe6e7a54`) found on a VM that this kind of time follows first writes to fresh pages.
  The i9 archive has no fault count for either.
- `research/composition-probes/owned-huge-first-touch` (24 December, source `da34a725`, VM): one first-toucher for
  each 2 MiB extent, arm R, took 0.875 [0.850, 0.900] on x4. It failed on fragmented memory (1.159). Arm A asked
  for free blocks first and passed there (1.023), but kept a guard that gave up in 59 of 64 calls, and lost half the gain.
- The owner kept that STOP and set three conditions for a distinct repair: explain and remove the loss on fragmented
  memory; pass a new preregistered, held-out VM screen that includes fragmentation; and justify an i9 budget.

## Remaining defect

About 205,000 page faults a call, each with its own trap. Zeroing the pages has to stay. The traps do not.

## Mechanism

An output extent is 2 MiB. Whichever worker's block first comes within two extents of one populates it with a single
`MADV_POPULATE_WRITE` before the block is written, so nobody else faults in it and few ever wait for it. The extents are
advised only if `/proc/buddyinfo` lists free 2 MiB blocks for 1.25 times the reservation. Otherwise the call is the
shipped one. There is no guard that reacts to slow faults. Differences from R and A: population runs ahead of the
blocks, the pool's job order is unchanged, no byte is written outside a worker's own interval, and the guard is gone.

## Arms, in one binary, one fresh process a call

P, shipped, held to 4 KiB faults as on the i9 (this VM would use 16 KiB folios). P2, the same again, the null.
A, the design. H, the advice alone. Default build and 32-byte-aligned build.

Inputs: Wikidata x4 (the primary), and c04 of the 14 December prefix, held out: no earlier page experiment used it.
Guard: Wikidata x1.

## Predictions, call time over P

| | x4 | c04 |
|---|---|---|
| A | 0.89 (0.85 to 0.94) | 0.92 |
| H | 0.97 | 0.98 |

A waits under 30 times a call. Fragmented memory: A/P 1.00, never advised.

## Rule

1. Exact: every arm equals one-thread `decode` on every input.
2. Speed: 16 paired, rotated rounds a cell. A/P has its whole 95% interval below 0.97 on x4 and c04 in the default
   build, and its point below 0.97 on both in the aligned build.
3. Mechanism: A takes at least 95% of the output's 4 KiB faults away on x4. A gain without this is unexplained.
4. Fragmented: no free 2 MiB blocks, memory fragmented anew before each call, 8 rounds on x4: A/P at most 1.05 and no
   call over 1.25 times P's median.
5. Edge: free 2 MiB blocks just above the admission line, the rest fragmented, 8 rounds on x4: same limits as 4.
6. Guard: x1 A/P point at most 1.02. Peak memory at most 2% above P on x4.

Any failure is a STOP for this design as built. No second admission or guard variant follows in this investigation.

## i9 budget, and what the model cannot price

`price.py` applies the 0.5.42 i9 account. Free output pages would be worth 17.6 ms of 104.0. At 8 to 12 GB/s of zeroing
a core and no later penalty, the design is worth 8.8 to 11.8 ms. But a 2 MiB page is zeroed long before it is written,
and the i9 has 256 KiB of L2 a core and 20 MB of L3, so the zeroed lines may have left the cache. At 3 ns more a line the
range is 5.6 to 8.5 ms, and at 6 ns 2.3 to 5.2. At 6 GB/s and 6 ns it is a small loss.
**The model has no price for zeroing 2 MiB pages or for those later misses**, and this VM (2 MiB of L2, 260 MB of L3)
cannot supply one. Two earlier page gains on VMs did not transfer (#3871, #3884). Forecast for the i9, if it gets that far:
5 ms (0.95 of the call), range -1 to 10 ms. An i9 run must count faults and huge pages, so the explanation is tested too.
