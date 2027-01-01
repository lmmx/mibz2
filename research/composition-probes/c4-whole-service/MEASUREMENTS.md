# Where time goes in a fresh call

## What ran

Pinned [0.5.42](https://github.com/lmmx/mibz2/tree/139e39d32f452fc86df4fcc0b93f2b9b2301da32),
both published tags. The base of the evidence branch is f08bbb9ce, with
the same decoder sources. All new runs were on the [VM](data/machine.txt)
with five logical CPUs and a four-CPU quota. W4 is the primary comparison.
W10 uses the target worker count with considerable oversubscription. No VM
GB/s estimate transfers to the i9.

Each child reads compressed bytes, times a **single** call, records faults,
process CPU ticks and VmHWM, then checks bytes. The timer includes the
candidate scan, fresh allocation, planning, RLE1 length determination,
actual page faults, all output, CRC validation, joins and shrink. It excludes
reading the compressed input, external verification, formatting traces,
hashing and destroying the returned vector. There is no dictionary reuse,
member shortcut or precomputed output index. Every timed direct attempt
accepted. The quota normally rules out C4. The benchmark uses the shipped
[measurement entry](../../../src/placed/contiguous/budget.rs) with both limits
at usize::MAX. This is the same successful first allocation as attempt_budget
on these files. Public dispatch checks separately use the repository's
synthetic shared machine. The public rows have no observable fallback bit.

Stock and diagnostic are distinct executables. The primary perturbations
are selected at runtime inside **one diagnostic binary per layout**. Both
layouts use the same Rust, lock, features and input. Only the branch padding
flags change. The [code checks](data/code.tsv) verify relevant kernel
families, including vector wiring, spelling, induction and carryless CRC.
The disassemblies differ. Never estimate a treatment by subtracting the
stock binary from an instrumented one.

## Paired traversal test

For each successful chase, run the released page traversal once or twice
on the same links and tape. The existing code restores the marked links.
When doubled, compare the full traversal result tuples and use the second
result. A second visit can be warm and the first one can acquire output
pages. The treatment charges both. Removing that extra work tests an
already parallel part of the decoder. It does not implement a saving in
production.

Each layout and round uses a counterbalanced order of the four diagnostic
cells and a stock call at one end. E is extra traversal, P is prior page
touch. The paired ratio is the geometric mean of one over two required
traversal counts, with P fixed. Differences are arithmetic means of
two-pass minus one-pass. Intervals resample paired rounds within a layout
20,000 times with seed 542. Repeats of the same 431-block file in one
decode confer no extra degrees of freedom. All rounds stay in. Intervals
describe this series and do not remove host drift.

| Workers | Layout | P | n | One / two, 95% interval | Saved wall ms | Saved worker CPU / W ms | Warm last pass / W ms |
| --- | --- | --- | ---: | --- | ---: | ---: | ---: |
| 4 | D | fresh | 12 | 1.025 [0.937, 1.130] | −56.7 | −60.3 | 145.0 |
| 4 | J | fresh | 12 | 0.865 [0.727, 1.026] | 294.2 | 271.4 | 153.5 |
| 10 | D | fresh | 8 | 0.870 [0.804, 0.937] | 309.4 | 131.6 | 71.5 |
| 10 | J | fresh | 8 | 0.878 [0.832, 0.933] | 293.9 | 112.3 | 74.4 |
| 4 | D | paid | 12 | 0.834 [0.768, 0.900] | 332.6 | 175.0 | 136.6 |
| 4 | J | paid | 12 | 0.911 [0.830, 1.007] | 155.4 | 117.5 | 134.9 |
| 10 | D | paid | 8 | 0.962 [0.817, 1.162] | 39.5 | 77.6 | 68.2 |
| 10 | J | paid | 8 | 0.858 [0.749, 0.998] | 316.2 | 95.6 | 64.3 |

**Fresh W4 is inconclusive.** In D, even the difference in worker service
reverses sign. The mean difference in time outside active jobs inside the
epoch is under 0.1 ms there. An ordered-delivery stall would not explain
that reversal. J points towards exposure but crosses one. Fresh W10
clears the registered exposure rule in both layouts. Because ten threads
share four CPU equivalents, dividing CPU by ten understates elapsed work.
For scale, dividing the observed W10 change by four gives 329 and 281 ms,
close to the 309 and 294 ms on the wall. Neither paid-preparation series
passes in both layouts. See the [paired ledger](data/pairs.tsv), including
wins, differences and intervals. No candidate gate is passed by a control.

## Larger W4 control

The [separate follow-up](FOLLOWUP.md) charged four extra traversals
per program in a second executable. Each of the [48 calls](data/dose.tsv)
used fresh output. For each layout, pair one visit with five in the
same binary over 12 balanced rounds. The comparison uses the same
interval and pass rule as the primary series. No pooling or trimming.

| Layout | One / five, 95% interval | Faster rounds | Wall saved, ms | Net worker CPU / 4, ms | Four early visits / 4, ms | Last visit / 4, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| D | 0.881 [0.731, 1.094] | 9/12 | 177.0 | 198.8 | 806.7 | 141.0 |
| J | 0.836 [0.735, 0.955] | 8/12 | 478.5 | 488.0 | 781.4 | 139.5 |

Only J passes. The D series includes the 6,301.894 ms first one-visit
call. Its process CPU ticks in the timed API include 16.04 **core
seconds** of kernel service. Over all pairs the change in API user /
kernel time per four workers is +494.2 / −296.0 ms in D and +519.8 /
−32.3 ms in J, measured as five visits minus one. These tick counters
cover the process. The worker clocks cover the parallel epoch. The
first traversal can already pay destination costs once in either arm,
so deleting its entire interval from a replay would be optimistic.

The measured change in epoch time outside active jobs is −16.2 / −6.1
ms. It is small beside both the scale of worker service variation and
the paid perturbation. The difference between arms already narrows
inside worker service. There is no reproducible two-layout W4 result,
even for this larger perturbation. This leaves the primary finding and
the 60-minute decision intact.

## Output pages and writes

P first touches a known-length prefix of the **same** fresh reservation
in W parallel parts. Each part receives one store per 4 KiB plus its last
byte. The oracle receives the exact reference length and the trace
checks it against the actual returned length. The main cell always pays
for the stores, faults, extra threads and joins. The artificial second
view subtracts just the bracketed elapsed time. It still pays the writes
in the actual decode and it changes cache state and placement. Neither
view is an estimate of the benefit of reusing a previous result.

| Workers | Layout | One pass, prepaid / fresh including payment | Excluding payment | Median preparation ms |
| --- | --- | --- | --- | ---: |
| 4 | D | 0.853 [0.738, 0.986] | 0.625 [0.547, 0.710] | 345 |
| 4 | J | 0.976 [0.851, 1.119] | 0.720 [0.634, 0.811] | 399 |
| 10 | D | 0.912 [0.786, 1.082] | 0.688 [0.623, 0.762] | 334 |
| 10 | J | 0.880 [0.799, 0.990] | 0.677 [0.625, 0.758] | 350 |

The output alone spans about 204,786 conventional pages depending on
alignment. Median W4 diagnostic minor faults stayed near 210,500 with
and without P. Those pages still have to be provisioned. The interaction
(T11 × T00)/(T10 × T01) for paid wall was 1.229 [1.111, 1.360]
in W4 D, 0.949 [0.748, 1.180] in W4 J, 0.904 and 1.024 on W10
with both W10 intervals crossing one. No common interaction explains
the whole series. [All interactions](data/interaction.tsv).

The direct path writes a u16 code tape backwards into the destination
using 512-code pages, then expands and folds CRC. A deferred rank job
first writes the tape in frames or scratch and only acquires destination
pages at finish. Among common rank block indices, the table shows fresh
minus prepaid CPU per retained visit in chase and per output byte in
spelling (excluding bracketed CRC).

| W | Layout | Route | Blocks observed both ways | Chase ns/visit | Spell ns/byte |
| --- | --- | --- | ---: | ---: | ---: |
| 4 | D | direct | 920 | 2.766 | 1.515 |
| 4 | D | deferred | 917 | 0.972 | 1.956 |
| 4 | J | direct | 925 | 1.833 | 1.270 |
| 4 | J | deferred | 915 | 1.106 | 2.088 |
| 10 | D | direct | 586 | 3.107 | 1.666 |
| 10 | D | deferred | 927 | 0.715 | 1.988 |
| 10 | J | direct | 585 | 2.477 | 1.711 |
| 10 | J | deferred | 927 | 0.619 | 2.047 |

[Routes](data/routes.tsv) sums per-index medians over the common support
before dividing by units. Claim success is selected by timing. The
preparation also changes front-end service, and deferred chase changes
even though that tape is elsewhere. The contrast locates cost but cannot
identify a pure page-fault or cache-store latency. In particular one
cannot add the full page contrast to the measured spelling bill.

Across 928 rank jobs the decoder writes 210,947,136 logical tape bytes,
then 835,165,292 final bytes and verifies that entire volume. Of those
bytes 679,026,412 come from 6,796,400 long words. The hot inline loop
copies a 16-byte slot and advances by the actual width. Such writes
overlap. The tape can share storage with final output. Neither the sum
of store widths nor the logical output length is a DRAM counter. The
fine timing separates CRC from expansion and destination stores together.
No safe timing here separates overlapping stores from the instructions
that generate them.

## Worker clocks

All entries below are medians of the one-pass fresh diagnostic calls.
These are VM CPU ms summed across workers. Medians of different columns
need not add. No comparison between code layouts is an optimization.

| Clock interval | W4 D | W4 J | W10 D | W10 J |
| --- | ---: | ---: | ---: | ---: |
| Job through read, including joined rank work | 1245 | 1312 | 1533 | 1564 |
| From read to induction, including initial allocations | 45 | 38 | 92 | 94 |
| Induction | 1090 | 1061 | 1201 | 1195 |
| Wiring | 283 | 286 | 391 | 401 |
| RLE1 edits | 95 | 86 | 132 | 102 |
| Inverse-BWT chase including tape | 1219 | 1049 | 1124 | 1125 |
| Expansion and destination stores, CRC subtracted | 3052 | 2821 | 3295 | 3138 |
| CRC | 207 | 189 | 234 | 214 |
| Other routes in full | 134 | 129 | 181 | 187 |
| All worker CPU including residuals | 7740 | 6851 | 7962 | 8170 |

The worker ledger conserves job CPU, scheduler CPU and worker CPU in
each run. A pending block can cross threads. Only subtract two CPU
timestamps on the same thread. Record CRC byte counters around the
direct post-chase or deferred finish region. The W4 D/J medians of
46,494 / 46,343 calls would charge about 8.29 / 8.27 core ms to the
timed CRC interval at the minimum observed empty-clock cost. That is a
scale check, not a complete correction. Clock overhead, trace storage,
allocator state and code layout remain. The published sampled stage
split is the independent source for physical pricing.

## Independent finishes and imbalance

Of 1,724 candidate blocks, 928 go through the instrumented rank path,
four more chase a tape without that front, and 792 small blocks take
other paths. The four additional programs are indices 270 + 431k,
each with 199,189 visits. They receive no packet saving. Each measured
call claims slices in exact block order, yet many later blocks finish
before earlier ones. There is no ordered reader waiting to deliver the
completed data. A global validation and join still remain.

| Median on fresh diagnostic | W4 D | W4 J | W10 D | W10 J |
| --- | ---: | ---: | ---: | ---: |
| Direct claims out of 928 | 535 | 600.5 | 200.5 | 194 |
| Rank finishes on another worker | 260.5 | 219 | 601 | 603.5 |
| All blocks finishing before some earlier block | 1172 | 1144.5 | 1510 | 1497 |
| Rank job CPU p50, ms | 5.77 | 6.09 | 6.60 | 6.72 |
| Rank job CPU p95, ms | 19.83 | 16.01 | 21.04 | 20.88 |
| Rank job CPU maximum, ms | 93.92 | 61.07 | 76.39 | 65.07 |
| Submitted to carved p95, ms | 8.02 | 6.65 | 40.48 | 39.25 |
| Carved to finish start p95, ms | 6.26 | 5.60 | 18.13 | 14.85 |
| Worker condition waits / W, ms | 12.76 | 6.19 | 63.18 | 52.87 |
| End idle through last completion / W, ms | 3.74 | 2.15 | 9.29 | 6.19 |
| Epoch outside active job intervals | 1.37% | 1.08% | 4.41% | 3.98% |
| Replay idle share | 0.93% | 0.45% | 2.89% | 4.06% |
| Replay direct claims | 524 | 569 | 231.5 | 220 |

A rank job includes plan and deferred finish CPU. Queue latencies are
overlapping residence times. They cannot be summed into wall time.
End idle integrates from each worker exit to the last completion and
excludes thread join overhead. Time outside active jobs is epoch elapsed
minus the sum of active job **wall** intervals divided by W, so it
includes startup, idle, lock gaps, publication, exit and joins but misses
descheduling inside jobs. W10 CPU / 10 would dramatically exaggerate idle
on the quota. The [raw clocks](data/events/) retain both time bases.

The [replay](scheduler.py) follows take, try_claim_dst, drain_pending and
worker in [contiguous.rs](../../../src/placed/contiguous.rs). At most 4W
plans can get ahead of the length frontier. A successful claim advances
the frontier before the chase, allowing another claim immediately.
A failed claim must finish chasing before submitting its plan. Advancing
the frontier releases the consecutive pending prefix in FIFO order.
Ready finishes take priority. The four other program blocks and small
blocks use the pending route. At fixed observed costs, a change in
direct eligibility changes which worker can finish a block but does not
reprice it. No lock contention, interrupts, allocator coupling or bandwidth
feedback is predicted. Equal-time events follow insertion order.

For each extra-pass trace, remove just the measured warm last visit,
keep other service fixed and reschedule. Compare saved wall with removed
CPU / W. Median conversion is **98.2% / 95.9%** at W4 D/J and
**94.6% / 96.1%** at W10. Across individual traces the range is 80.2–106.7%.
Values over 100% mean a shorter tail or less time stalled at the window.
Removing the first visit instead gives median 97.8% / 98.5% and
93.6% / 97.0%. This is conditional evidence for exposure, even when
wall pairs do not resolve the smaller dose. The differences between
actual and predicted direct shares show why a replay alone cannot
qualify a candidate.
