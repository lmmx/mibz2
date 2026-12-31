# One verified compact successor in the ordinary reader

Investigation decoder-composition--reader-scan-credit. Base v0.5.42 (139e39d32).
Research patch only. No pool, C4 edit, new unsafe, physical request or transfer of
the stopped explore--streaming-8gbs lease, budget or branch. Its two LOSS
decisions stand (954.03 + 1330.32 s). This is a separate scanner experiment.

## What the physical data actually constrain

Run `python3 ledger.py > ledger.txt` with the evidence branch fetched.
The script checks the six published archives and the release runs, reads each
batch once (the final archives are cumulative), checks agreement and reconstructs
paired D/J log ratios and cycle-t intervals. See ledger.txt for both layouts,
all guards, per-run post-EOF differences, peaks and digests. The ab harness
opens a file, builds BzReader::parallel, drains via Read into a reusable 4 MiB
buffer, hashes all bytes and marks EOF. Its final interval includes drop.
Times below are medians in ms, unrestricted i9-10900K 10T, default layout.
Medians need not add. Both stock source trees match the tag in src (the
first manifest still says 0.5.41). The first forecast used the older release.

|attempt / input|wall stock → test|through EOF|after EOF|process CPU|paired D+J wall / EOF|
|---|---|---|---|---|---|
|1 x1|39.20 → 35.35|38.196 → 35.093|.923 → .229|237.05 → 258.70|.9024 / .9177|
|1 x4|140.30 → 127.95|139.172 → 127.543|1.128 → .428|908.55 → 981.40|.9047 / .9091|
|1 h06|39.50 → 30.85|38.723 → 30.607|.834 → .228|218.25 → 251.95|.7903 / .8015|
|1 text|16.00 → 15.00|13.078 → 14.589|2.897 → .406|56.35 → 74.70|.9449 / 1.1218|
|2 x1 (#4229)|39.10 → 38.00|38.099 → 37.818|.943 → .155|236.15 → 245.05|.9690 / .9887|
|2 x4|140.00 → 143.00|138.864 → 142.864|1.155 → .156|906.75 → 931.65|1.0010 / 1.0082|
|2 h06|39.55 → 31.80|38.727 → 31.624|.813 → .161|218.00 → 242.20|.7985 / .8121|
|2 text|16.00 → 13.60|12.980 → 13.215|3.051 → .366|56.35 → 73.60|.8490 / 1.0182|

First miss was +8.21 ms against 27.14. The original five debits with only
8% damping after the first counted overlapping critical paths as cash and
transferred an in-memory delivery gap. Even at the achieved CPU cost that
forecast needs 9.53 busy core equivalents versus 7.32 (ratio of medians).
Second miss was +5.55 to +8.68 ms versus .75–.83 times 39.1. Reducing
258.7 to 245.05 CPU-ms at the old occupancy predicts 33.49 ms. Falling to
6.45 cost about 4.51 ms relative to that. This is accounting, not causal
identification. At 8 GB/s (26.213 ms) v2 needs 9.35 equivalents, or 169.0
CPU-ms at observed occupancy. The observed CPU includes caller, feeder,
faults, synchronization and any duplicated work. It is not a decoder floor.
The strict 4 MiB cap, variable sizes, ordered head blocking, removed repairs
and changed worker starts all changed together. H06's occupancy of 7.62 and
persistent delivery win support sensitivity to block mix. Neither run counts
cap stalls or proves a cache cause. H06 is a slice, not the 3,532-block set.

Attempt 1 lost pattern (wall ratio 1.087) and hid a text delivery loss.
Attempt 2 met the registered timing tolerances, yet text EOF CI is
[1.0146,1.0219] and x4 EOF [1.00008,1.01636]. Its frozen RSS rule lost
(x1 +21.2%, 8.55 MiB, x4 +38.7%, 19.36 MiB, h06 +23.5%, 8.64 MiB,
text +10.9%, 6.22 MiB). The current policy weighs bounded memory >10%
against substantial gains and 64 MiB, without changing that verdict.
A h06 or teardown win cannot be booked as x1 delivery.

## Resource bounds

The 13:25 recalibration is x4, 10T, preloaded Cursor, ordinary parallel
decoder, fill_buf with one byte touched per line. Six rounds, 36 clock calls.
The untimed hash and this timed consumer differ from ab. Compare three
separate accounts, never sum them.

* Raw clock samples average 139.462 wall. Six spelling workers total 705.00
  CPU-ms (117.50 each, 84.25% busy). The seventh thread labelled worker
  by model.py is 8.81 ms residual with no spelling, consistent with the
  feeder. Scanner 135.56 (97.2%), caller 16.65. Worker absence totals
  131.77 core-ms and caller absence 122.82, including lifetime gaps.
  At fixed scanner demand eliminating **all** worker work, caller demand
  or exposed waits alone saves at most 3.91 ms x4 (2.80%, 6.19 GB/s ceiling
  at this sampling boundary). At unchanged worker service, perfect scan
  removal cannot beat 117.50 ms (7.14 GB/s), even before startup and drain.
  At 8 GB/s six workers can spend only 629.10 ms, requiring at least 10.8%
  less worker service as well as 22.7% less scanner time. At 10 GB/s the
  corresponding cuts are 28.6% and 38.1%.
* Unsampled 137.893 ms, normalized CPU 856.27. Useful worker stages sum to
  about 694 ms x4, or 173.4 per x1. Rank front 173.61, induction 124.31,
  wiring 62.65, chase 136.61, spelling 133.60, CRC 46.45, remainder
  MTF/pass1/RLE/fallback 16.42. Perfect six-way removal individually frees
  at most 7.23, 5.18, 2.61, 5.69, 5.57, 1.94, .68 ms per x1 **of worker
  service**, still subject to scanner overlap. Huffman 133.05, other/libc
  15.19, driver 14.37. Physical chase backend bound 57.62% includes
  dependencies and execution resources. Even attributing all those slots
  proportionally to memory gives only 3.28 ms/x1 of six-way chase service
  as a sensitivity, not a stall-time measurement.
* Release Callgrind x1 ledger simulates 46.39–46.49M D1 and 23.42–23.52M
  L2 misses (2.97 and 1.50 GB of 64-byte line equivalents respectively,
  nested, not additive). Chase alone accounts for 10.38M L2, spelling
  4.48M. Real DRAM traffic, RFO, coherence and bandwidth saturation are
  unidentified. The ordinary Read contract adds a logical 209.70 MB copy
  (419.40 MB read+write) plus 209.70 MB hash reads per x1. At 8 GB/s that
  is 24 GB/s logical caller traffic, excluding worker writes. Cache reuse
  precludes pricing these as DRAM passes. No IMC transfer from fresh output.

The pinned 0.5.42 release confirms 39.10 / 38.205 ms wall / EOF. Matched
Cursor parallel Read vs lent, subtracting preload per observation, gives
38.052 vs 38.081 x1 and 139.049 vs 138.702 x4 despite 7.2 / 24.7 CPU-ms
differences. This changes delivery, buffer lifetime and backpressure. The
different parallel_in_memory engine gives 34.075 vs 29.786 and 123.809 vs
105.691. In #4229 cand-lent-D **also** changes File to preloaded Cursor
(4.091 ms serial read) and trades overlapped input for a different schedule.
37.65 vs 38.00 wall and 233.75 vs 245.05 CPU cannot isolate copy. Even the
33.373 ms inner span omits a cost the public file path overlaps.

Fitting EOF(n)=F+nS to stock #4229 x1/x4 gives S=33.588 ms (6.24 GB/s)
and F=4.511 ms including startup, drain and nonlinearity. Erasing that
whole fitted intercept saves at most 11.5% of x1 wall in this model,
leaving 34.53 ms with post-EOF intact. Erasing the .943 post alone gives
about 5.5 GB/s and no delivery benefit. The analogous v1/v2 candidate
(S,F) are (30.817,4.276) and (35.015,2.803). No timestamp isolates spawn,
first byte, individual waits, memory stalls or copy on File. For scale,
transplanting only the clock scanner floor (33.89 ms/x1) leaves at most
4.21 ms of x1 EOF and 3.31 ms of x4 EOF above it, conditional on equal
service. This envelope overlaps F. No extra serial fs::read debit.

### Cross-checks and limits of inference

`bash research/composition-probes/reader-scan-credit/replay.sh` from
the repository root replays both original scorers at their pins. The
two report digests are in replay.txt. Both apply a second RSS condition
in addition to the 1.10 rule. A primary saving below 15% elevates the
1.05–1.10 tier too. Hence the full memory lists are h06, runs, records,
random, x1, x4 and text in attempt 1, then x1, x4, h06, text, runs and
random in attempt 2. The first also fails pattern. In neither scorer is
the descriptive reached_8gbs flag itself the acceptance test.

The release File runs on CPUs 0–9 record six workers, a scanner, main
at one 10 ms tick in 10/10 samples and at most 0.1 ms of **summed sampled**
run-queue delay. The sampler reads /proc, misses exits and quantizes CPU.
It cannot identify how long the caller blocks on an empty frontier.
The matched preloaded x4 reader shows coarse main medians of 80 vs 50
ms including about 20 ms of preload. The implied 60 vs 30 ms CPU demand
is well inside ~139 ms of elapsed service in both cases. Treat 30 ms as
a scale for the combined delivery change, never a recoverable wall debit.
The pipeline at 8 GB/s would allow 104.85 ms x4 for the caller alone.
Even erasing all its work cannot break the unchanged scanner limit above.

At nominal ten-core capacity x1, stock #4229 leaves
391.0 − 236.15 = 154.85 core-ms unused. Attempt 1 candidate leaves 94.8,
attempt 2 candidate 134.95. This includes nonparallel regions, unavailable
work and parked or unstarted threads. If all CPU could run on ten equal
cores, zero residual would give 23.615, 25.87 and 24.505 ms respectively.
These optimistic work bounds leave only .34 and 1.71 ms of slack for the
two candidates at 8 GB/s. Even perfect packing would require work cuts
for 10 GB/s (209.70 CPU-ms). SMT, frequency and contention change the
prices. The simple CPU/10 model is a sensitivity, not a physical proof.

The ordinary default has 24 slots at this i9 cell, a 12 MiB ready trigger
with floor eight and a bounded free-output list. Measured 6W x4 decoder
work (694 ms) plus Huffman (133 ms) is already 827 ms, leaving 12 ms
at a 10 GB/s ten-core budget before any consumer or overhead. This makes
a joint work reduction necessary at those prices. At the profiled service
rates, the 117.50 ms worker floor alone allows at best 33.89 ms x1 with
4.51 ms fitted fixed and no post-EOF cost, or about 34.83 ms including
post (29.375 + 4.511 + .943). These are lower bounds on time conditional
on holding the fitted intercept, not expected savings.

### Proportionality check on the historic comparisons

The paired CPU intervals in ledger.txt use the same balanced cycles as
wall time. Section 2d compares the conservative wall saving and upper CPU
cost. In attempt 1 the x1 endpoints are 9.20% versus 9.17% (no clear
margin). In attempt 2 they are 2.12% versus 3.42%. Text spends up to
33.23% / 32.04% more CPU for 4.85% / 14.67% conservative wall savings
with actual delivery slower. H06 has a different trade, 20.35% / 18.43%
savings versus 15.65% / 10.37% CPU cost. This isolates an opportunity to
retain where work composes, without extending h06's verdict to the mix.

The same release's measured core counters also constrain decoder choices.
On x1-equivalent work rank front retires 598M instructions at IPC 2.93
(70.47% retiring), while chase is at 1.50. Induction and spelling have
2.33M and 2.37M branch misses per x1 with 32.91% and 32.20% bad
speculation respectively. The stage mix argues against pricing a blanket
storage shrink as a uniform worker gain. To save 8% x1 at constant fixed
costs requires S ≤ 30.46 ms. That leaves about 1.08 ms above the measured
worker floor for **all** new imbalance, bandwidth effects and dispatch
once the scanner is hidden. At 8 GB/s with those same fixed costs the
six-worker allowance falls to 124.55 CPU-ms x1 and the scanner allowance
to 20.76 ms. A steady x4 projection is much more generous than that
single-file objective.
