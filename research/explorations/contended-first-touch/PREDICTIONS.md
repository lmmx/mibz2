# Contended first touch: registered predictions and cost model

Frozen before any i9 run of `bench-contended-first-touch-i9`. Research only: no `src/` change, no API, no release.
Decoder source: v0.5.35, `de62367f42d7912b58bc93cbffe32e556aa2a11a` (the bytes `decode_parallel` runs today).
Owner direction, 23 December 2026: find out whether the system CPU that #3895 left after 128 KiB page requests
(231 to 254 ms a call, about twice the single-thread price the PMU split measured) is page-table or mapping
contention, page allocation or zeroing bandwidth, or another cost, **before** proposing anything.

## 1. The question, and what would answer it

Fresh `decode_parallel` on Wikidata x4 (838,800,784 B, 204,786 pages) takes about 138 to 143.6 ms on the i9. Three
numbers are already known and do not agree:

| quantity | figure | source |
|---|---|---|
| kernel cycles per first-touched 4 KiB page, one core | 3,049 to 3,163 (0.58 to 0.60 microseconds at 5.3 GHz); user side adds about 890 | PMU split, #3877 Round 4 (`pmu-i9/readback/`) |
| system CPU of a plain call, ten threads | 231 to 254 ms after 128 KiB requests, 265 to 298 before; 238 ms in r2 | #3895, `fresh-output-matched.md` section 10 |
| what a kept buffer saves on later calls | 14.5 ms of 138 (#3892); 18.6 to 21.3 ms of 135.5 to 138.2 (#3903) | `output-reuse-i9-design.md`, `decode-into-readback.md` |

The single-thread price spread ten ways is 204,786 x 3,100 / 4.9 GHz / 10 = **13 ms** of kernel time and 3.7 ms of user
time. The system CPU a plain call reports, spread ten ways, is 23 to 25 ms. The first is 1x the single-thread price, the
second about 1.8x to 1.9x, and the kept buffer's saving sits between them. Candidate explanations, each with a different
consequence for what could be changed:

* **A** nothing is contended: the clock is lower with ten cores busy and the rest of the "extra" is kernel work that is
  not first touch (the free of the 838 MB after the call, scratch pages, thread and futex work, `mremap` on the final
  shrink) counted in the same rusage line;
* **B** contention inside the mapping: the per-VMA lock, or the page-table lock that every worker takes when two of them
  write into the same 2 MiB of page table (adjacent blocks), which separate mappings would remove;
* **C** contention in the page allocator or memory-cgroup accounting (per-CPU page lists refilling under the zone lock,
  LRU and charge batching), which is the same with any mapping layout;
* **D** bandwidth: zeroing and the first write of 838 MB reach DRAM faster than it can take them;
* **E** work in the call outside the fault path (shown by the kernel profile of the real public call);
* **F** user-side cost: kernel zeroing and fault entry evict the decoder's own cache and TLB state.

## 2. Design

One probe, `ft_probe`, in a throwaway copy of the pinned source (examples only; `src/` is the pinned bytes, unmodified).
The micro arms write the block lengths the capture hook reports for x1 four times: 838,765,216 B, 204,777 pages, 0.004%
under the x4 output (the hook's spelled length differs from the final length by the RLE1 expansion of a few blocks);
score.py's per-page figures use the micro cells' own page count.

**Micro arms** (memory only; no decoding). W workers write the same 838,800,784 bytes in the same 932 segments (the block
output lengths of Wikidata x1 from a `lv_capture` dump, four times; segment k goes to worker k mod W, in order). Axes:
W in 1, 2, 4, 6, 8, 10; mapping `shared` (one `alloc_zeroed` mapping, exactly `demand_zero::try_zeroed`, segment at its
prefix-sum offset, as in the direct route) or `separate` (one `mmap` per worker with a PROT_NONE guard behind it, so no
two mappings merge into one VMA; the worker's segments contiguous in its own mapping); pages `fresh` (untouched) or
`populated` (every page written once by the main thread before the bracket, with plain stores, no `MADV_POPULATE_WRITE`);
pace `0` or `burst`. The write is a 4 KiB `copy_nonoverlapping` from a 64 KiB per-worker source that stays in L2.
Workers are pinned one per physical core (first logical CPU of each core); the idle main thread sits on a sibling. THP is
not changed: the machine's `enabled` settings, all `hugepages-*` sizes and the process's `AnonHugePages` are recorded, and
a nonzero `AnonHugePages` voids the run.

**Pace.** The production decode alternates compute and writing: a worker decodes a block (about 4 ms), then spells it
into the output in one burst. A pure store loop faults about ten times as often per core as the decoder does and would
overstate any lock. `burst` spins before each segment for 4,500 ns per 4 KiB of that segment times a fixed factor in
[0.85, 1.15] per segment, the same in every arm. 4,500 ns is the warm decode's CPU per output page: 94.49 ms (the warm
best) x 10 cores / 204,786 pages = 4.61 microseconds, less the 0.03 microsecond the store loop itself takes. The spin
touches no memory, so it carries no cache interference (arm F below is therefore only partly visible); the in-situ call
carries all of it. `pace 0` is the stress case and is reported as such.

**In-situ arms.** The public `mibz2::decode_parallel` once per process (a first call) on the pinned Wikidata x4 input,
10 threads on the whole machine, and 8 threads under `taskset` on eight physical cores (the smallest affinity the direct
route admits). The result is dropped afterwards; the call and the drop are bracketed separately.

**Phases.** `time` (every micro cell, 7 rotated reps, no counters), `count` (W 1, 4, 10 cells, each counter group in its own
`perf stat --delay=-1 --control fifo` process so only the bracket counts, 3 reps: `priv` = cycles, cycles:u, cycles:k,
minor-faults, task-clock; `rfo` as #3884; `llc` = LLC reference/miss and offcore demand RFO; `tlb` = store page walks,
walk-active cycles, STLB hits; `stall` = memory stalls, L1D-miss stalls, store-buffer-full), `imc` (the same cells under
`perf stat -a` on `uncore_imc/data_reads` and `data_writes`; whole-machine bytes in the bracket), `profile` (`perf record
-e cycles:k -c 250000` (about 20,000 samples a second per core at the loaded clock, under the i9's `perf_event_max_sample_rate` of 25,000; `machine.txt` records `perf_event_max_sample_rate`) of the fresh cells at W 1, 4, 10 and of the in-situ cells, kernel symbols grouped into lock, zero,
allocator, unmap, fault path and other). Lock waits are counted where they are spent (`native_queued_spin_lock_slowpath`
and the rwsem and mutex paths), not charged to a caller. The recipe refuses to start unless `priv`, `rfo`, `llc`, `tlb` and
`stall` count; kernel symbols are optional (the first attempt, 5decc567, was refused by this preflight because the i9 has
`kptr_restrict` 1 and perf cannot resolve kernel addresses as an ordinary user; no measurement was taken, so the change below
made nothing visible to the rule): without symbols the profile phase is skipped, Q9, Q10 and Q15 read N/A, rho <= 0.7 still
reads CONTENTION_MAPPING and rho >= 0.9 reads UNMEASURED; a missing memory controller is allowed and makes the bandwidth class
UNMEASURED.

## 3. Quantities and the cost model

For a cell c with W workers: `kappa` = (cycles:k fresh - cycles:k populated) / pages; `upsilon` = the same for cycles:u;
`f` = (cycles:u + cycles:k) / task-clock, the GHz actually run; `F` = wall(fresh) - wall(populated), the first touch on the
critical path; `ideal` = pages (kappa1 + upsilon1) / f / W, the single-worker price spread W ways at the clock of the cell (kappa1 and upsilon1 from the unpaced W=1 shared cells: the paced cells' user counts hold about 22,000 spin cycles a page, so a 1% clock difference between the fresh and populated cells would move E by 0.9 ms); `E` = F -
ideal, what W co-running workers add. `c*` = W 10, shared, burst, the shape of the real call.

    wall_fresh(c) = wall_populated(c) + pages (kappa + upsilon) / (f W) = wall_populated + ideal + E
    kappa(c)      = kappa1 x (1 + lambda_lock(c) + lambda_bw(c))

Priors, with the numbers they imply: `kappa1` 3,100, `upsilon1` 890, `f` 4.9 GHz at ten busy cores, so `ideal` at W 10 is
13.0 ms kernel plus 3.7 ms user = 16.7 ms, 11.6% of the 143.6 ms call. If A and E are the whole story, `E(c*)` is about
zero and the in-situ kernel work per fault is above the micro price by the non-fault share. My probabilities for what the
data will show: A with E 50%, C 20% (visible mainly unpaced), F 15%, B 10%, D 5%.

## 4. Predictions (scored mechanically by `score.py`)

| id | quantity | interval |
|---|---|---|
| Q1 | kappa1, W 1 shared fresh unpaced | 2,800 to 3,500 cycles per page |
| Q2 | upsilon1, same; negative if the fresh copy hits lines the kernel just zeroed while the populated copy misses to DRAM (the 890 cycles the decoder paid are not this copy's) | -1,500 to 1,300 |
| Q3 | kernel cycles per page of the populated arms, W 1 (worst of four) | at most 100 |
| Q4 | minor faults per fresh page, W 1 | 0.98 to 1.03 |
| Q5 | kappa(10)/kappa(1), shared, unpaced | 1.25 to 2.5 |
| Q6 | kappa(10)/kappa(1), shared, burst | 1.0 to 1.3 |
| Q7 | kappa separate/shared at W 10, unpaced and burst | 0.9 to 1.1 each |
| Q8 | f(10)/f(1), shared unpaced | 0.85 to 0.97 |
| Q8b | (kappa+upsilon)(10) / (kappa+upsilon)(1), shared unpaced: total cycles per page | 1.0 to 2.5 |
| Q9 | zeroing (`clear_page*`) share of kernel samples, W 1 fresh unpaced | 12 to 40% |
| Q10 | lock share of kernel samples: W 1 unpaced at most 3%; W 10 shared unpaced at least 12%; W 10 shared burst at most 6% | |
| Q11 | memory controller, W 10 fresh unpaced: writes per page 3.0 to 4.6 KiB and reads/writes at most 0.5; populated reads per page 3.0 to 4.6 KiB | |
| Q12 | wall at W 10 shared unpaced: fresh 20 to 60 ms; populated/fresh 0.7 to 1.6 | |
| Q13 | burst, W 10 shared: F(c*) 6 to 22 ms; E(c*) -1 to 3 ms | |
| Q14 | in-situ 10 threads: kernel CPU in the call 200 to 290 ms; q = (cycles:k per minor fault) / kappa(c*) 1.2 to 1.9 | |
| Q15 | in-situ unmap plus other share of kernel samples | 10 to 40% |
| Q16 | the free of the 838 MB result, counted apart (it follows the call's bracket): kernel ms on one thread | 20 to 90 |

The prediction that matters: **the burst arm shows no contention (Q13 E at most 3 ms, Q6 at most 1.3), while the in-situ
call costs more kernel cycles per fault than the micro does (Q14, q at least 1.2)**: the factor of two is mostly
accounting and non-fault kernel work, not contention. The unpaced arm is expected to show lock saturation (Q5, Q10) that
the paced arm does not. If E(c*) is large, the explanation of #3895's factor is contention and the rule below names it.

## 5. Decision rule (frozen; `score.py` implements exactly this)

TAU = 3.0 ms (about 2% of the 143.6 ms fresh call); BAR = 7.18 ms (5%, the standing performance rule's gain bar).

1. A reading the rule needs is missing: **UNMEASURED**.
2. `E(c*)` < TAU (contention does not explain it). q = kernel cycles per fault of the in-situ 10-thread call over
   kappa(c*). q at most 1.25: **NO_CONTENTION_UNAVOIDABLE**, STOP, bound F(c*). q above 1.25: A = (kernel cycles of the
   call - kappa(c*) x its faults) / f / 10, the ms of kernel work the memory path does not reproduce. A below BAR:
   NO_CONTENTION_UNAVOIDABLE, STOP, bound F + A. A at least BAR and the in-situ profile's larger of unmap and other is at
   least 15 points of kernel samples above the same group's share in the c* micro profile (the fault path is classified
   first, so its own names, `lock_vma_under_rcu`, `vma_alloc_folio`, `alloc_anon_folio`, the maple-tree walk, the iret
   return, are not counted as non-fault work): **UNEXPLAINED_KERNEL_WORK**, nominate that group. A at least BAR and
   neither does, or no kernel profile exists: **UNEXPLAINED_UNNAMED**, nothing nominated, A recorded.
3. `E(c*)` at least TAU. rho = E(W 10 separate burst) / E(c*). rho at most 0.7: **CONTENTION_MAPPING** (gain E - E_sep).
   rho at least 0.9 and lock share of c*'s kernel samples at least 10%: **CONTENTION_ALLOCATOR** (gain E). rho at least 0.9,
   lock share under 10% and the memory-controller rate of the unpaced W 10 shared fresh cell at least 70% of the highest
   rate of any unpaced cell: **BANDWIDTH** (gain E). The paced c* spreads its bytes over a wall that is mostly spin, so
   bandwidth is read at the stress cell, not at c*. Limitation, stated here: a populated page costs a read for ownership
   plus a write-back, so bandwidth pressure at W 10 lengthens the populated wall as well as the fresh one and can hide
   in F and E; when both unpaced W 10 walls sit at that rate the report says so. Otherwise **MIXED**, nothing nominated.

Void conditions, before any rule: a nonzero `AnonHugePages` in any micro cell, or fewer than 0.9 minor faults per
page at W 1 (multi-size huge pages): **UNMEASURED**, whatever else the run shows. When the 90% bootstrap interval
of E(c*) straddles TAU the verdict is still the median's, and the report says that it straddles. A nomination whose gain is below BAR is STOP with the gain recorded.

A nominated mechanism is only a candidate for a later gated prototype (B5 for any `unsafe`, the performance policy's gates,
a full-decode measurement on both the pooled and the fresh route). This benchmark prices memory only.

## 6. Memory only, and the full decode

`F(c*)` is the most a perfect provisioning could take off the critical path of a decode whose compute is the spin: it is
a memory-only result. The real call's gain differs in both directions. It is smaller where blocks decode out of step
(the bursts do not line up) and larger where first-touch zeroing evicts cache the decoder needs (not in the spin). The
bound the data already gives is #3903's: a kept buffer (no first touch at all) took 18.6 to 21.3 ms off a 135.5 to 138.2 ms
call, so no change to how fresh pages are obtained, however good, can exceed that, and 116.9 ms is still 7.2 GB/s, 33 ms
above the 83.88 ms target. Whatever this finds, first touch is a part of the gap and not all of it.

## 7. Controls, and what is not measured

* Pinned workers, one per physical core; THP untouched and asserted off (`AnonHugePages` 0, faults per page near 1);
  `perf stat` brackets only the probe's region; counter groups of at most three programmable events, none multiplexed.
* Partition, segment sizes, pace and write kernel are identical in every arm; arm order is rotated each repetition.
* The in-situ bracket closes before the result is freed. The free is counted in its own cell (`insitu-10-drop`, Q16),
  so explanation A's "free after the call" is reported there and not inside q, A or the profile of the call.
* Not measured: ten-thread behaviour of the stream route; the effect of cache pollution on the decoder's own compute (only
  the in-situ call has it); other kernels (this is one i9, 6.8.0-57); huge pages and mTHP (a system setting, not a
  library change), `MADV_POPULATE_WRITE` in any size (closed by #3884 and #3895).
* Scheduling, interrupts and the other 10 logical CPUs are uncontrolled; load average is recorded per run.
