# 2 MiB output pages, admitted by free blocks and populated once

Investigation `decoder-composition--output-extent-admission`, 1 January 2027, 13:19 to 13:45 UTC. Research only: nothing
in `src/`, the queue or a release changes. Source: published 0.5.42 (`139e39d32f`) with [extents.patch](extents.patch).
All timings are from a 4-vCPU VM with the direct route forced at 4 workers. **There is no i9 result.**

**Verdict: STOP, by the rule frozen in [PREDICTIONS.md](PREDICTIONS.md) before any timing.** The output was exact and
the page faults went, but the held-out file gained 1.8%, not 3% or more. Part of the saving comes back later as slower decoding.

## Result

Call time over P (shipped, on the i9's 4 KiB pages), 16 paired rounds a cell, 95% interval.

| | x4, default | x4, aligned | c04, default | c04, aligned |
|---|---|---|---|---|
| **A, the design** | 0.934 [0.918, 0.950] | 0.909 [0.867, 0.952] | **0.982 [0.973, 0.992]** | **0.972 [0.964, 0.980]** |
| H, the advice alone | 0.945 [0.932, 0.958] | 0.933 [0.891, 0.978] | 0.978 [0.955, 1.002] | 0.968 [0.959, 0.976] |
| P2, the null | 0.997 | 0.980 | 1.000 | 0.998 |
| A's system CPU, ms | -168 | -202 | -72 | -78 |
| A's user CPU, ms | **+75** | **+67** | **+55** | **+55** |

| rule | result |
|---|---|
| 1 exact | pass: every arm equals one-thread `decode` on x4, c04 and x1, both builds |
| 2 speed | **fail**: c04's interval reaches 0.992 in the default build (limit 0.97), and its aligned point is 0.972 |
| 3 mechanism | pass: 99.5% of x4's output faults gone |
| 4 fragmented | pass, loosely: 0.958 [0.850, 1.080], slowest call 1.18, never admitted |
| 5 just above the line | pass: 0.938 [0.895, 0.984], slowest 0.98, always admitted, no compaction stalls |
| 6 guard | pass: x1 0.933 [0.904, 0.963]. Peak memory on x4 +0.8% |

Rule 4's ratio is not a clean comparison. A refused call fell back to this VM's own 16 KiB pages and P is held to 4 KiB, which
favours A. It shows that the admission test refuses, not that a refusal is free.

## What it showed

- **Asking for free blocks is enough to avoid the fragmented-memory loss.** That answers the owner's first
  condition for reopening. The second, a held-out screen, is what failed, so the third does not arise.
- **One owner an extent no longer matters much.** A over H is 0.988, 0.973, 1.005 and 1.004. H took 400 huge pages on x4, the
  same as the extents, so on 0.5.42 workers rarely collide in one. That was the gain R had in December.
- **The price the model lacked.** Populating ran at 7.1 to 7.3 GB/s a worker. The added user time comes to 5 to 6 ns for each
  64-byte output line on x4 and 10 ns on c04. That fits zeroed lines having left the near cache before the block is written. No
  cache counter was read, so the cause is an inference.
- **On the i9 this design is worth about nothing.** With those figures in [the account](results/price.txt), 210.7 core ms
  of kernel time becomes about 118 of zeroing and 67 to 136 of slower writes: 1.5 to 2 ms saved at x4's rate, a loss of 3 to
  4 ms at c04's. The i9's L2 is an eighth of this VM's, so the second figure is unlikely to be smaller there. No i9 run is proposed.

## After the verdict: middle-sized pages (exploratory, not preregistered)

If early zeroing is the cost, pages small enough to be still in L2 when written should keep the gain. The VM's
kernel can give plain memory such pages by a host setting. Shipped 0.5.42, no code change, 12 rounds a cell, default build:

| page size allowed | x4 | c04 | user CPU, ms (x4, c04) | system CPU, ms |
|---|---|---|---|---|
| 16 KiB | 0.901 [0.849, 0.957] | 0.896 [0.854, 0.940] | -60, -16 | -93, -68 |
| **64 KiB** | **0.892 [0.871, 0.914]** | **0.892 [0.833, 0.955]** | -12, -25 | -136, -65 |
| 256 KiB | 0.936 [0.894, 0.980] | 0.987 [0.930, 1.046] | -24, +20 | -71, -32 |
| 1 MiB | 1.006 | 1.001 | | (almost never granted) |

Both files gain about 10%, and no user time comes back at 16 or 64 KiB. Each row had its own P, and the
setting applies to all of the process's memory, not only the output.

## Successor: 64 KiB output pages

- **Prior evidence.** The table above. C4's 210.7 core ms of kernel time in chase and spelling (`880a799eab`). A2's link from such time
  to first writes (`82fe6e7a54`). Against it: requesting 4 KiB pages in 128 KiB batches read 0.991 and 1.010 on the
  i9 (`docs/journal/2026-12-22-direct-prefault-128k-readback.md`), so fault entry alone is cheap there.
- **Remaining defect.** 205,000 separate page allocations a call. Batched requests keep them, and 2 MiB pages trade them for
  early zeroing.
- **Mechanism.** One 64 KiB allocation replaces sixteen and is zeroed just before it is written. Linux offers this from 6.8, which
  the i9 runs, but only where the host enables `hugepages-64kB`. The i9 had every size but 2 MiB set to `never`
  (`docs/journal/2026-12-23-contended-first-touch.md`). **The library cannot turn it on.** With `always` no code changes. With `madvise`
  the library would have to ask, which is new `unsafe` and needs its review, and that request would also invite 2 MiB pages.
- **Falsified if**, on the i9 with the setting on against off, x4 and c04 at ten threads: the call-time ratio's interval is not wholly
  below 0.97 on both, or system CPU falls by less than a quarter, or user CPU rises by more than a third of what system CPU saves.
- **Exposed gain.** The VM's 44% cut of system CPU on x4, applied to 210.7 core ms, is 92 core ms: 7.7 ms of 104.0 after the overlap
  factor. The model has no i9 price for a 64 KiB page, and carrying a VM share over has failed twice. Forecast 4 ms, range 0 to 9.
- **60 minutes:** a dry-tested recipe that sets, checks and restores the setting, and counts faults and pages of each size.
  **90 minutes:** registered for review, or stopped. It changes a host setting as root and leaves default hosts as they are, so
  it needs Louis's decision first. A gain would be advice to users, not a faster default.

## Rank, wiring, traversal and the rest of output: no candidate

[price.py](price.py) on the same account. Five percent of the call needs 62.2 core ms.

| if it were free | core ms | wall ms | what removes it, and what is known |
|---|--:|--:|---|
| rank front and pass 1 | 38.7 | 3.2 | below 5% even if free |
| induction | 118.1 | 9.9 | A1: every simulated miss in it and wiring removed free is 56.1M of the 79.1M cycles needed. Moving the 16-row cutoff: an oracle was worth 2.78% at best on older prices (not repriced) |
| wiring | 97.3 | 8.1 | literal bands are 81.6% of its rows, 6.6 ms at most if charged by rows. Writing them from the front (`program-retained-ranks B`) and joining them (`psi-closure-decay`) both stopped |
| chase | 138.7 | 11.6 | C4: grouped visits with free construction save 5.3 to 6.8 ms here, and nothing known builds the groups for under 0.9 cycles a row |
| spelling | 167.6 | 14.0 | C4: no long words at all is 4.8 to 5.5 ms, and the bytes still have to be written |
| CRC and RLE1 | 47.9 | 4.0 | below 5% even if free |
| kernel time in chase and spelling | 210.7 | 17.6 | this page |

Reaching 5% in the first three together takes a quarter of all their work. I found no mechanism that is both new and priced to do
that, so A1's and C4's stops stand and nothing was built. This is a search of the record, not a proof that none exists.

## Not done

Damaged input, the library suite and a safety review on the patch, which adds two `madvise` calls. It is not proposed for adoption.

## Reproduce

Apply `extents.patch` to `139e39d32f`, build `--example extents` with and without
`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`, build `frag.c`, then run `screen.py`.
x4 is the pinned `wikidata.bz2` four times over. c04 is `examples/windows` on `prefix/wikidata-20261214/c04.bin` at bench-data
`21f17ee6f9`. Raw rows and summaries are in `results/`.
