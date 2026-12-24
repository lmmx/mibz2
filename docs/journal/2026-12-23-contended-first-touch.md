# 23 Dec 2026 — Is the first touch of a fresh output contended? Barely: the factor of two was mostly accounting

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

Per page, spin removed from the user cycles (`readback/extras.txt`, `spin_us` of each cell), paced shared cells:

| cycles per page | one worker | ten workers |
|---|---:|---:|
| fresh page, kernel | 3,725 | 4,270 |
| fresh page, the copy | 1,013 | 1,053 |
| populated page, the copy | 1,379 | 2,133 |
| clock | 5.29 GHz | 4.90 GHz |

A fresh page therefore costs 4,738 cycles alone and 5,323 with ten workers, 12% more: about 2.4 ms of ten-way wall over the
output, before the lower clock. The rule's E subtracts a populated baseline measured at the same W, and the populated copy
is itself about 750 cycles dearer at ten workers (the populated arm moves 8.0 KiB of DRAM traffic per page against 5.2, and
runs at 48% of the ceiling at this pace against the fresh arm's 28%), so the subtraction hides most of the kernel's rise:
E = −0.5 ms. Holding the populated baseline at its one-worker cost instead gives about +3.2 ms, on the other side of TAU. So
"no contention" is not robust to the baseline; **co-running adds a small cost, 2.4 to 3.2 ms (1.7 to 2.2% of the call), partly
hidden by the baseline** — below the 7.18 ms bar either way, and separate mappings (no shared page-table pages, no shared VMA)
recover only 0.8 ms, so a shared-mapping lock is not a material part (allocator locks cannot be seen without a profile). The measured wall difference between a fresh and a
pre-populated output is F = 12.5 ms (fresh 115.2 ms against populated 102.8 ms, seven repetitions each within 1 ms); the
single-worker price spread ten ways at this clock is 13.0 ms.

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
F + A = 17.3 ms (12.1% of the fresh call). The three in-situ repeats give q = 1.239, 1.259 and 1.262, so the line is
straddled; both branches of the rule end in a STOP (a q of 1.25 or less would have given the bound F = 12.5 ms). E is
baseline-sensitive, as the limitation registered in PREDICTIONS.md section 5 said it would be (both unpaced walls sit at 96%
and 95% of the highest memory rate): the verdict is robust, the word "no" in "no contention" is not.

Where #3895's "twice" came from, as one chain of kernel CPU for a fresh x4 call (perf cycles over the clock at which each cell
ran, `readback/extras.txt`):

| step | ms CPU | change |
|---|---:|---:|
| the PMU split's single core: 3,100 cycles per page at 5.3 GHz | 119.8 | |
| this run, one worker, κ = 3,511 at 5.21 GHz | 137.9 | +18.1 (the micro's κ is 13% above the decoder-derived figure, a different write pattern; cause not measured; Q1 missed by 11 cycles) |
| one worker, paced, κ = 3,685 at 5.29 GHz | 142.6 | +4.7 |
| ten workers, paced, κ = 4,214 at 4.90 GHz | 176.1 | +33.5 (κ up 14%, clock down 7%) |
| the real call: 218,452 faults × 5,308 cycles at 4.89 GHz | 237.0 | +60.9 (13,666 faults beyond the output's pages, 11.8 ms at κ(c\*); and a residual of 239 M kernel cycles above faults × κ(c\*), 49 ms) |

The call's rusage system CPU, 248 ms, agrees with perf's 237 ms. The factor of two is therefore a one-core price taken at a
higher clock (+18 ms for this micro's dearer κ, itself unexplained), a real but small co-running cost at ten busy cores (the
14% rise in κ is about 20 of the 33.5 ms, the rest is the clock), and 61 ms of CPU the call does besides first-touching its
output. The last step splits into 11.8 ms of extra faults and a 49 ms residual, which is A = 4.9 ms of wall once spread ten
ways, 3.4% of the call, below the bar. The residual is an inference, cycles above faults times the micro's κ: faults that
cost more inside the real call (unpinned, a colder cache) would look the same, and there is no profile to separate them.

Separate mappings changed nothing material. At ten workers the paced cell's F is 11.8 ms with separate mappings against 12.5
ms shared, E −1.3 against −0.5 ms (the intervals overlap): a shared-mapping penalty of about 0.8 ms, 0.6% of the call. The unpaced cells are 33.1 and 33.2 ms. The hypotheses, as registered: page-table or mapping contention (B) is
absent at the bar; allocator contention (C) and bandwidth (D) cannot be told apart without symbols, and the unpaced arm is
bandwidth-bound on both sides; at the production pace the fresh arm's controller is at 28% of the ceiling (the populated
baseline's at 48%) and κ grows only 14%.

## Memory-only result against a possible full-decode gain

Memory only: first touch on the critical path of a ten-worker, decode-paced write of 838 MB is 12.5 ms, 8.7% of the 143.6 ms
fresh call; the single-worker price spread ten ways at this clock is 13.0 ms. The in-situ call adds a 4.9 ms residual
(unnamed) beyond it, 17.3 ms together by the rule's reckoning, and 13,666 extra faults, 1.2 ms of ten-way wall at κ(c\*), so
18.5 ms (12.9%) with them. That is the size
of what the kept-buffer experiments measured directly (#3892: 14.5 ms; #3903: 18.6 to 21.3 ms), consistent with it though not
a strict maximum (#3903's saving is above 17.3 ms), and no kept-buffer arm ran here, so it is not shown that the residual is
what a kept buffer removes. Within 4 KiB pages, kernel 6.8 and THP `madvise` — huge pages are not priced — nothing in this
data points at a provisioning of fresh pages that would remove more than the single-worker price of the first touch. Even
removing 17.3 ms leaves 126 ms (6.6 GB/s) against the 83.88 ms target. Full decode was not re-timed here; the in-situ call's
135.9 ms (134.9 to 141.3 over seven calls) is only the reference.

## What went wrong on the way (disclosure)

The first signalled attempt, at `5decc567`, started and ended `failed` after a minute without taking a measurement. Its own
preflight refused to spend the attempt because kernel symbols did not resolve: the i9 has `kptr_restrict` 1, so an ordinary
user's `perf record -e cycles:k` shows unresolved addresses. Counters and the memory controller counted. The recipe was
changed with no data in hand (symbols optional; a missing profile reads `UNEXPLAINED_UNNAMED` or `UNMEASURED`, never a
nomination; the sample period moved to 250,000 because the machine's `perf_event_max_sample_rate` is 25,000), reviewed again
(6482272801) and re-pinned; a new pin, not a same-pin retry. Earlier, a first pin had no live queue row at its commit and was
refused by the signal's validation before anything ran. A third, smaller slip: the scorer's report crashed on the in-situ
memory-controller rows after the run (a missing `map_pages`); the verdict function was unaffected and is the one the review
read. The report is fixed (`score.py`, one line) and its output is in `readback/`.

## What was not measured

* **No kernel profile**, because of `kptr_restrict` 1 (owner's machine setting, recorded on the run card): Q9, Q10 and Q15 are
  N/A. So the 49 ms residual of kernel CPU above faults × κ(c\*) in the real call (A) is unnamed, and which part of the 14%
  rise in κ at ten workers is lock waiting, zeroing stalls or cache effects is unseparated. The fresh page's own cost rises
  12%; the fresh-minus-populated sum stays flat only because the populated copy gets dearer too.
* The call's own free is outside the call: 25.0 ms of kernel time on one thread (633 cycles per page), counted in its own cell
  (Q16 hit). A benchmark that includes dropping the output pays it.
* Huge pages and multi-size THP were held off by design; a `madvise` request from the library is not priced here.
* The eight-thread in-situ cell (`taskset` on eight cores) took 189.7 ms against 135.9 ms at ten threads; it is descriptive,
  was not registered as a test, and was not examined.
* Predictions: 18 of 25 scored lines hit, 2 missed (Q1: 3,511 kernel cycles per page against 2,800 to 3,500; Q8b, an
  ill-defined ratio because the populated baseline is bandwidth-bound), 5 not measured without symbols (Q9, Q10a to c, Q15).
  Two hits sit on an edge (Q12b 1.57 against 1.6; Q14b q 1.26 against 1.2 to 1.9). The registered measures of the prediction that mattered held (E at most 3 ms, the paced κ ratio at most 1.3; E is baseline-sensitive, see above): no
  contention in the paced arm, and the in-situ call costing more kernel cycles per fault than the micro.

## An unregistered lead, not a nomination

The controller figures say a recycled output pays 4 KiB per page of read-for-ownership that a fresh page does not (8.0 against
5.2 KiB per page), and the populated copy is about 750 cycles dearer per page at ten workers than at one. The reusable-buffer calls (#3899) write spelled words, not whole pages, so full-line stores may not be
available, and no timing shows that read on the critical path (the populated paced arm's 102.8 ms is 10.6 ms above its spin).
Recorded for the output-reuse work; nothing here supports changing it.

## Decision

STOP. Contention is below the bar (2.4 to 3.2 ms of co-running cost, baseline-dependent); the excess of #3895 is mostly
accounting; within 4 KiB pages the removable part is of the size #3892 and #3903 priced. Raw rows are on the evidence branch (`contended-first-touch/run-20261223T164557Z.tar.gz`, sha256
`6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8`, receipt
`receipts/bench-contended-first-touch-i9/20261223T164552Z-4ec4a8a9d54f/`).

## Owner decisions after the readback (23 Dec 2026)

* `kernel.kptr_restrict` stays as it is and the run is not repeated: the unnamed residual (49 ms of CPU, 4.9 ms of wall) is
  under the registered 7.18 ms bar and the STOP stands.
* The read-for-ownership observation stays here as a lead (a recycled output reads 8.0 KiB of DRAM per page against 5.2 for
  a fresh one, and its copy is about 750 cycles dearer at ten workers). It is not a work item for the reusable-buffer API
  (#3899) and is no reason to delay that decision; no separate experiment.
* The eight-worker in-situ cell (189.7 ms against 135.9 ms at ten) is preserved as descriptive evidence only; the primary
  target is ten-thread fresh whole-output throughput.
* The cost map keeps the measurement as parts, reconciled with #3924's release profile rather than as a competing table:
  `first_touch_matched` in `research/cost-map/results/release-prices.json` (built by `calibrate_release.py`, listed in
  `price-provenance.json`, explained in `research/cost-map/README.md`). It holds the single-worker kernel and copy cycles per
  page with their clock, the ten-worker values, the 2.4 to 3.2 ms co-running increment with its populated-baseline caveat, the
  12.5 ms critical-path figure, and the unnamed 49 ms-CPU residual. The model's first-touch term (the 1-thread decoder-derived
  3,049 + 892 cycles per page, 37% of `spelling` on `decode_parallel`) is unchanged: no coefficient was fitted to this corpus
  and no universal floor is claimed. No new timing was taken.
