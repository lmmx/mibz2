# 23 Dec 2026 — Is the first touch of a fresh output contended? No: the factor of two was accounting

Follow-up to [the PMU split of the long visit](2026-12-22-long-visit-residual.md) (#3877), which priced one core's
first touch at about 3,100 kernel cycles per 4 KiB page while [#3895](2026-12-22-direct-prefault-128k-readback.md)'s
ten-thread system CPU was about twice that. Research only: no `src/`, API or release change. Predictions, cost model and
the decision rule were frozen before the run (`research/explorations/contended-first-touch/PREDICTIONS.md`); the run is
`bench-contended-first-touch-i9` at `4ec4a8a9d54f`, the v0.5.35 sources unmodified (`de62367f42d7`), on the i9-10900K
(kernel 6.8.0-57, THP `madvise`, every multi-size setting `never` but 2 MiB `inherit`, `AnonHugePages` 0 in every cell,
1.000 minor faults per page at every W).

## One worked example

One 4 KiB page of the output, written by one of ten pinned workers at the pace the decoder gives it (4.5 microseconds of
compute per page, then a block's worth of writes), into the one shared mapping `alloc_zeroed` returns — the production
path:

| | cycles in the kernel | cycles in the copy | total | clock |
|---|---:|---:|---:|---:|
| the same page, one worker alone | 3,685 | −392 relative to a populated page | 3,293 | 5.29 GHz |
| ten workers, shared mapping | 4,214 | −1,095 | 3,119 | 4.90 GHz |
| ten workers, ten separate mappings with guard gaps | 3,867 | −976 | 2,891 | 4.90 GHz |

(A fresh page costs the user's copy *fewer* cycles than a populated one: the kernel has just zeroed those lines, so the copy
hits cache; a populated page misses to DRAM. "Relative" is fresh minus populated.) The kernel's share rises by 529 cycles
from one worker to ten, and the copy's falls by 703: the sum does not rise. Spread ten ways at the lower clock the whole
first touch costs 13.0 ms, and the measured wall difference between a fresh and a pre-populated output is 12.5 ms (fresh
115.2 ms against populated 102.8 ms, seven repetitions each within 1 ms). Ten workers contend for nothing the page-table or
the allocator is charging for.

## The most surprising result

**The pre-populated output is the slower one when nothing paces the writers.** Written as fast as ten workers can (no spin),
the fresh output takes 33.2 ms and the populated one 52.3 ms. The memory controller says why. A fresh page moves 1.05 KiB read
and 4.12 KiB written; a populated page moves 4.01 KiB read and 3.99 KiB written, because plain stores to a line not in cache
read it for ownership first, and the kernel's zeroing (`clear_page`, full-line stores) does not. Both arms sit at the
machine's DRAM ceiling: 32.6 and 32.1 GB/s against a highest reading of 33.9 GB/s, and 838 MB at that ceiling is 31.9 ms
(fresh) and 49.4 ms (populated), matching the walls. So the "first touch" in the unpaced arm is not a cost on top of the
write; it is a different, cheaper way to put the bytes in DRAM, and the baseline a pre-faulted comparison supplies is
bandwidth-bound. It is why the unpaced arm cannot decide anything (F is −19 ms there) and why the paced arm is the one that
counts: at the production pace the same fresh traffic runs at 9.4 GB/s, 28% of the ceiling.

## What was decided, and by what

The frozen rule applied mechanically (`readback/score.txt`; an offline rerun from the bundle):
**`NO_CONTENTION_UNAVOIDABLE`**. E(c\*) = −0.5 ms (90% interval −0.8 to −0.0; TAU is 3.0), so contention does not explain the
excess; q = 1.260 (the in-situ call's kernel cycles per fault over the micro's κ(c\*)), just above the 1.25 line, so the rule
looked for the kernel work the memory path does not reproduce: A = 4.9 ms, under the 7.18 ms bar (5% of 143.6 ms). STOP, bound
F + A = 17.3 ms (12.1% of the fresh call). Both branches of the rule end in a STOP; a q of 1.25 would have given the bound
F = 12.5 ms.

Where #3895's "twice" came from, as one chain of kernel CPU for a fresh x4 call (perf cycles over the clock at which each cell
ran, `readback/extras.txt`):

| step | ms CPU | change |
|---|---:|---:|
| the PMU split's single core: 3,100 cycles per page at 5.3 GHz | 119.8 | |
| this run, one worker, κ = 3,511 at 5.21 GHz | 137.9 | +18.1 (the micro's copy pattern costs 13% more kernel cycles than the decoder-derived figure; Q1 missed by 11 cycles) |
| one worker, paced, κ = 3,685 at 5.29 GHz | 142.6 | +4.7 |
| ten workers, paced, κ = 4,214 at 4.90 GHz | 176.1 | +33.5 (κ up 14%, clock down 7%) |
| the real call: 218,452 faults × 5,308 cycles at 4.89 GHz | 237.0 | +60.9 (6.7% more faults than output pages: scratch; and 239 M kernel cycles that are not faults) |

The call's rusage system CPU, 248 ms, agrees with perf's 237 ms. The factor of two is therefore a one-core price taken at a
higher clock, a copy that is a little dearer in the kernel, ten busy cores at a lower clock, and 61 ms of CPU the call does
besides first-touching its output. Only the last 61 ms is not the page-fault path: A = 4.9 ms of wall once spread ten ways,
3.4% of the call, below the bar and unnamed (see below).

Separate mappings changed nothing material. At ten workers the paced cell's F is 11.8 ms with separate mappings against 12.5
ms shared, E −1.3 against −0.5 ms (intervals touching at −0.7 and −0.8): a shared-mapping penalty of about 0.8 ms, 0.6% of
the call. The unpaced cells are 33.1 and 33.2 ms. The hypotheses, as registered: page-table or mapping contention (B) is
absent at the bar; allocator contention (C) and bandwidth (D) cannot be told apart in the unpaced arm without symbols, but
neither shows at the production pace, where the controller is at 28% and κ grows only 14%.

## Memory-only result against a possible full-decode gain

Memory only: first touch on the critical path of a ten-worker, decode-paced write of 838 MB is 12.5 ms, 8.7% of the 143.6 ms
fresh call; it equals its single-worker price spread ten ways. The in-situ call adds 4.9 ms (scratch faults and other kernel
work), 17.3 ms together. That is the most any change to how a fresh call obtains pages could remove, and it matches what the
kept-buffer experiments measured directly (#3892: 14.5 ms; #3903: 18.6 to 21.3 ms) without needing a second explanation:
**what is removable is exactly what the reusable-buffer API already removes**, and nothing is left for a different
provisioning of fresh pages inside the whole-span cost. Even removing all 17.3 ms leaves 126 ms (6.7 GB/s) against the
83.88 ms target. Full decode was not re-timed here; the in-situ call's 135.9 ms (134.9 to 141.3 over seven calls) is only the
reference.

## What went wrong on the way (disclosure)

The first signalled attempt, at `5decc567`, started and ended `failed` after a minute without taking a measurement. Its own
preflight refused to spend the attempt because kernel symbols did not resolve: the i9 has `kptr_restrict` 1, so an ordinary
user's `perf record -e cycles:k` shows unresolved addresses. Counters and the memory controller counted. The recipe was
changed with no data in hand (symbols optional; a missing profile reads `UNEXPLAINED_UNNAMED` or `UNMEASURED`, never a
nomination; the sample period moved to 250,000 because the machine's `perf_event_max_sample_rate` is 25,000), reviewed again
(6482272801) and re-pinned; a new pin, not a same-pin retry. Earlier, a first pin had no live queue row at its commit and was
refused by the signal's validation before anything ran. A fourth, smaller slip: the scorer's report crashed on the in-situ
memory-controller rows after the run (a missing `map_pages`); the verdict function was unaffected and is the one the review
read. The report is fixed (`score.py`, one line) and its output is in `readback/`.

## What was not measured

* **No kernel profile**, because of `kptr_restrict` 1 (owner's machine setting, recorded on the run card): Q9, Q10 and Q15 are
  N/A. So the 49 ms of non-fault kernel CPU in the real call (A) is unnamed, and which part of the 14% rise in κ at ten
  workers is lock waiting, zeroing stalls or cache effects is unseparated; the sum of kernel and user cycles per page does not
  rise, which is why it does not reach the wall.
* The call's own free is outside the call: 25.0 ms of kernel time on one thread (633 cycles per page), counted in its own cell
  (Q16 hit). A benchmark that includes dropping the output pays it.
* Huge pages and multi-size THP were held off by design; a `madvise` request from the library is not priced here.
* The eight-thread in-situ cell (`taskset` on eight cores) took 189.7 ms against 135.9 ms at ten threads; it is descriptive,
  was not registered as a test, and was not examined.
* Predictions: 18 of 25 scored lines hit, 2 missed (Q1: 3,511 kernel cycles per page against 2,800 to 3,500; Q8b, an
  ill-defined ratio because the populated baseline is bandwidth-bound), 5 not measured without symbols (Q9, Q10a to c, Q15).
  Two hits sit on an edge (Q12b 1.57 against 1.6; Q14b q 1.26 against 1.2 to 1.9). The prediction that mattered held: no
  contention in the paced arm, and the in-situ call costing more kernel cycles per fault than the micro.

## An unregistered lead, not a nomination

The controller figures say a recycled output pays 4 KiB per page of read-for-ownership that a fresh page does not (8.0 against
5.2 KiB per page). The reusable-buffer calls (#3899) write spelled words, not whole pages, so full-line stores may not be
available, and no timing shows that read on the critical path (the populated paced arm's 102.8 ms is 10.6 ms above its spin).
Recorded for the output-reuse work; nothing here supports changing it.

## Decision

STOP. The excess is not contention and not removable inside the whole-span cost; the removable part is already what #3892 and
#3903 priced. Raw rows are on the evidence branch (`contended-first-touch/run-20261223T164557Z.tar.gz`, sha256
`6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8`, receipt
`receipts/bench-contended-first-touch-i9/20261223T164552Z-4ec4a8a9d54f/`).
