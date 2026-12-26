# Does collecting after wiring lose locality?

26 December. A diagnostic on the original S profile binaries. The
[operation counts](S-COUNTS.md) leave a specific risk. The ordinary
AA collector sees endpoints immediately after writing. S reads
11.95% as many on ×1 and 9.04% on the held 256, but waits until
the writer finishes. Much of the new search can miss a private
cache. Searches at `a60552acc` included `endpoint locality`,
`scattered destinations`, `AA collector`, `L2 reuse`, `cache simulation`,
`D1mr`, `DLmr`, `callgrind`, `write allocate` and `reuse distance`.
The prior reuse work on skipped visits and sparse anchors prices
different reads.

## Experiment

Recheck input and executable digests and routes. Original profiling
binary, control and S, rustc 1.99.1, default and JCC32, ×1 and the
held 256. Use the same single-worker, forced direct, full-output
check and toggle only `handoff_wire`. Cache and branch simulation
in Valgrind Callgrind 3.24.0. Keep instrumentation on throughout,
collection on only in the counted region. Set fixed 32 KiB
eight-way I1 and D1, 64-byte lines. Two alternative *unified*
second-level models, 256 KiB four-way and 2 MiB sixteen-way,
same line size, no hardware prefetch, collect dirty misses.
These are separate two-level simulations. No model of a real
shared cache, address hashing, page placement, coherence,
prefetch, overlapping requests, kernel activity or timing.
No timing data from the VM.

Before interpreting cache fields require exact program bytes out,
matched original Ir and branch counts for each binary and file,
inclusive region equal to all aggregated events, correct route,
same collection counts and declared geometry. Retain any disabled
edges separately as in the prior check. Count read and write
miss **events**. The simulator can collapse two lines touched by
one operation to one miss event. A dirty miss is a subset, not
another read miss. Treat model changes separately.

## Forecast and decision

For each of four comparisons at 256 KiB predict

* S reduces whole-region load references by at least 15%. Its
  D1 read misses increase. The extra read misses in the lower
  cache are positive but below 1.4 times S's endpoint reads.
  Count reads in all code in that boundary including metadata.
* Sparse recovery accounts for at least half the increase in
  lower-cache read misses. Expect 25–90% as many recovery read
  misses as S's endpoint read count. This quotient is **not** the
  miss probability of the endpoint instructions.
* Total data misses in the lower cache rise by <12%. Report
  dirty replacements separately. At 2 MiB expect the recovery
  read misses to be <20% of their 256 KiB count and whole
  lower-cache data misses within ±5% of control. Report absolute
  changes at both settings, especially if a denominator is small.

### Cost test on ×1 only

Hold the original [post-count price](results-S/blocks.txt) fixed.
The nominal net before composition is 1.340218 ms of ×4 wall.
At the paper 4,881 MHz and ideal ten-way distribution it corresponds
to 16.35 million core cycles per copy. How many **extra exposed**
cycles per additional lower-cache data miss would spend this amount?
Report it for net data misses, for net data misses plus dirty
data replacements, and for **all** sparse recovery data misses
without offset. Report nonpositive counts as such. Stress at
32, 100 and 200 extra cycles. Repeat for the heavier endpoint
price with 1.080358 ms remaining. Do not further price D1 hits
or alter the original forecast. The original prices already
cover ordinary access costs.

Predict positive break-even above 60 cycles for all three nominal
counts at 256 KiB, or no positive excess. A lower value makes the
locality caveat material to the untested benefit. An adverse
simulation cannot decide the independent [wall test](i9/RULE.md)
and does not license a retest or tuning. Report misses.
