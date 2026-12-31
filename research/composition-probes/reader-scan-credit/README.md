# One verified compact successor in the ordinary reader

**Stop here.** The serial scanner set a real limit. A second compact
decoder took roughly half the symbols but exposed too much waiting.
Neither build layout reached the required x1 gain. Keep the release.
See the [prospective forecast](FORECAST.md), [experiment and decision](RESULTS.md),
[independent review](REVIEW.md) and [reproduction instructions](REPRODUCE.md).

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
first manifest still says 0.5.41). Compare the src tree 89a1343d5f at
15d3d5821, 6cc803495 and the release tag. The first forecast used the
older release.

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

The [first forecast](https://github.com/lmmx/mibz2/blob/7cd5ba61c667/research/composition-probes/streaming-8gbs/README.md)
priced 4.30 ms for pooling plus 92% of 3.10 for fusion, 2.90 for storage,
1.10 for startup and drop, and 1.50 for delivery. That gives 27.14 ms
from 39.35, an 8.21 ms miss. Fusion, residency and copy all affect how
quickly workers make ordered output available. Counting each reduction
in elapsed time independently prices shared critical paths several times.
The control baseline was within .15 ms. Work and useful parallelism were
the large misses. The forecast expected ten active cores and a CPU
reduction from fusion. Aggregate CPU grew 8.8%. At that cost the forecast
needs 9.53 busy core equivalents versus 7.32 (ratio of medians).

The [second forecast](https://github.com/lmmx/mibz2/blob/3f8d18710709/research/composition-probes/streaming-8gbs/RESULTS.md)
used the prior result and in-memory controls. It predicted 29.5–32.5 ms
(.75–.83 of stock, rounded), missing by 5.5–8.5 ms. Reducing
258.7 to 245.05 CPU-ms at the old occupancy predicts 33.48 ms. Falling to
6.45 cost about 4.52 ms relative to that. Even keeping v1 occupancy would
have missed the upper edge. The forecast required 7.54–8.31 at the
observed CPU price. X4 needed 7.76–8.63 for 108–120 ms and obtained
6.52. On h06 the 31.80 ms observation came closer to 27.5–30.5.
These identities explain the arithmetic without isolating the causal
cost of each edit. At 8 GB/s (26.213 ms) v2 needs 9.35 equivalents, or 169.0
CPU-ms at observed occupancy. The observed CPU includes caller, feeder,
faults, synchronization and any duplicated work. It is not a decoder floor.
The 4 MiB ready trigger, variable sizes, ordered head blocking, removed repairs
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

### Where the time went

For an **additive** decomposition take the within-round stock minus
candidate difference in each layout, then average both layouts and all
rounds. Positive numbers save ms. This is a second estimator alongside
the registered log ratios. Within-round wall minus EOF includes the last
sample, dropping buffers and joining threads. EOF is the read returning
zero, after hashing the final chunk. It is the closest available delivery
mark. No separately measured time to the first output byte is available.

|attempt|input|wall saved|saved through EOF|saved after EOF|
|---|---|---:|---:|---:|
|1|x1|3.823|3.143|0.681|
|1|x4|13.560|12.833|0.726|
|1|h06|8.285|7.674|0.611|
|1|text|0.870|−1.604|2.474|
|2|x1|1.179|0.397|0.782|
|2|x4|−0.055|−1.072|1.017|
|2|h06|8.185|7.470|0.715|
|2|text|2.412|−0.241|2.652|

Post-EOF accounts for 18% of the first x1 gain and **66%** of the
second. The latter EOF difference has a 95% cycle interval of
[−0.002, 0.796] ms. The paired geometric EOF ratio 0.98867
[0.97864, 0.99879] narrowly excludes parity. Both place the delivery
change far below forecast. For text, both mean differences and log
ratios show a regression before EOF in both attempts. The first
candidate's 7.39 occupancy in its receipt is the median of per-run
ratios. Using 258.70/35.35 above keeps the work identity exact on
reported medians. The analogous two estimates for v2 are 6.43 and 6.45.

The [v2 source at its registered pin](https://github.com/lmmx/mibz2/blob/3f8d18710709/research/composition-probes/streaming-8gbs/patches/streaming-8gbs-v2.patch)
also explains why 4 MiB cannot predict either occupancy or RSS.
`claim_locked` blocks new claims beyond the head once that many bytes
are ready. Claimed jobs can still finish. The caller can take an unclaimed
head but steals other jobs only below 2 MiB. With 900 kB outputs and no
drain the fifth completion crosses the trigger. The first attempt waited for 8 MiB
and at least twelve ahead. Neither trigger limits all live bytes.
Completion charges `d.len`, while Open can retain a 1,424,304-byte
initialized allocation per output. Eight such free buffers alone span
10.87 MiB in v2. On reuse, `take_buf(ROOM)` tests capacity against
`ROOM + 16` even though its fresh allocation has length ROOM. An
exact-capacity allocation will reserve more on that path in **both**
patches. Allocation capacity, initialized length, output bytes and RSS
are different. The original L3 forecast table calls ROOM 933 KiB.
The pin uses 900,000 + 16 + 512 × 1,024 = 1,424,304 B (1,391 KiB).
The receipts contain no counts of those reserves,
resident pages, or crossings of the trigger. Assigning the entire miss
to this threshold would require a controlled comparison.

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

Treating each of six rounds as the independent unit gives approximate
95% intervals on x4 time above the scanner of 3.54–4.28 ms and above
the six-worker service floor of 20.01–23.92 ms. These are one-at-a-time
headrooms under the profile's measured demands. One cannot save both.
The direct file sampler sees 20 ms on the scanner and 110–120 summed
ms on workers in x1. With 10 ms ticks, just six truncated worker counts
can hide almost 60 ms even before missed exits. The finer x4 clock
profile has different input and consumer semantics, so its service
prices are conditional transfers to the file path.

### How much traffic could fit

The valid 7 December [i9 bandwidth run](../i9-bandwidth-budget/README.md)
supplies actual prices for homogeneous, large working sets. The amended
run is checked separately in ledger.py. At ten threads the measured
medians give these **alternative** budgets for one x4 decode.

|access|logical GB/s|GB in 104.85 ms (8 GB/s)|GB in 83.88 ms (10 GB/s)|
|---|---:|---:|---:|
|streamed reads|32.95|3.454|2.763|
|ordinary stores|16.14|1.693|1.354|
|ordinary copy, both sides|21.49|2.253|1.802|
|libc memcpy, both sides|32.58|3.415|2.732|
|random lines, 32 chains|22.79|2.389|1.911|

For scale, a single-thread large memcpy measured 35.42 logical GB/s.
Moving 419.40 MB there costs 11.84 ms per x1. Adding a separate cold
hash read at 21.07 GB/s would price another 9.95 ms. Their sum exceeds
the coarse sampled demand of the actual caller. The real reusable 4 MiB
destination and recently written source and hash lines can be cached.
Under an all-cold copy assumption the single caller alone tops out at
17.71 GB/s of decoded output, or 9.62 GB/s with those two cold passes
serialized. This stress calculation gives no measured copy saving.
At 8 GB/s any total actual traffic above 4.12 streamed-read-equivalent
bytes per decoded byte would exhaust that ten-thread read rate. The
corresponding budget at 10 GB/s is 3.29. No matching uncore measurement
identifies the public reader's fraction of either budget.

The pinned 0.5.42 release confirms 39.10 / 38.205 ms wall / EOF. Matched
Cursor parallel Read vs lent, subtracting preload per observation, gives
38.052 vs 38.081 x1 and 139.049 vs 138.702 x4 despite 7.2 / 24.7 CPU-ms
differences. This changes delivery, buffer lifetime and backpressure. The
different parallel_in_memory engine gives 34.075 vs 29.786 and 123.809 vs
105.691. In #4229 cand-lent-D **also** changes File to preloaded Cursor
(4.091 ms serial read) and trades overlapped input for a different schedule.
37.65 vs 38.00 wall and 233.75 vs 245.05 CPU cannot isolate copy. The
lent prediction was 26.0–28.5 ms. Even the 33.373 ms inner span misses
it after omitting a cost the public file path overlaps.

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
two complete reports ([first](receipts/7cd5ba61c667.json),
[second](receipts/3f8d18710709.json)) are checked byte for byte.
Their digests are in replay.txt. Both apply a second RSS condition
in addition to the 1.10 rule. A primary saving below 15% elevates the
1.05–1.10 tier too. Hence the full memory lists are h06, runs, records,
random, x1, x4 and text in attempt 1, then x1, x4, h06, text, runs and
random in attempt 2. The first also fails pattern. In neither scorer is
the descriptive reached_8gbs flag itself the acceptance test.

The 13:02 i9 release sweep measures the ordinary x1 File contract
directly (ten runs per cell). Use the top-level runs.jsonl only, since
the recorded subdirectory repeats it. Width denotes requested threads.
The 1T path is sequential and the 12–20T masks allow SMT.

|width|workers observed|wall ms|EOF ms|post ms|CPU ms|sampled run-queue ms|
|---:|---:|---:|---:|---:|---:|---:|
|1|0|211.90|211.391|.467|212.90|0|
|2|2|117.90|117.138|.698|223.85|100.00|
|4|3|64.60|63.577|.963|232.90|29.35|
|8|6|40.00|38.861|1.026|235.15|1.55|
|10|6|39.10|38.205|.996|234.15|0|
|12|7|44.80|43.828|.938|247.50|0|
|16|8|45.35|44.167|1.242|261.75|0|
|20|8|45.80|44.627|1.226|261.50|0|

Going from eight available CPUs to ten with six workers saves .66 ms
through EOF. At higher requests the different masks and larger worker
counts cost both CPU and wall. These comparisons do not isolate worker
count. They show why an assumed ten busy cores is a poor starting point.
Run-queue entries are medians of per-call sums across observed tasks.
They exclude time blocked waiting for work or ordered results.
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
costs requires S ≤ 39.10 × .92 − 4.511 − .943 = 30.52 ms (or 30.46
subtracting the same 3.128 ms saving directly from the fitted slope).
That leaves about 1.1 ms above the measured
worker floor for **all** new imbalance, bandwidth effects and dispatch
once the scanner is hidden. At 8 GB/s with those same fixed costs the
six-worker allowance falls to 124.55 CPU-ms x1 and the scanner allowance
to 20.76 ms. A steady x4 projection is much more generous than that
single-file objective.
