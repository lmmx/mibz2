# Which writes did the single caller pay for?

## What the workstation measured

The two tags resolve to 139e39d32f452fc86df4fcc0b93f2b9b2301da32.
Replaying the six 4 kHz CPU-clock rounds in the 31 December bundle gives
[the original prices](results/i9.txt). The clocks are scaled to the
unsampled median wall, 228.325 ms, using 5,563.55 ms of sampled calls.
The route is **decode on Wikidata x1** with 431 blocks, 11,854,933 input
bytes and 209,700,196 output bytes. It is distinct from decode_parallel(1),
the four-copy ten-thread run, and readers. See
[driver.rs](../../cost-map/recalibration/driver.rs) and
[attribute.py](../../cost-map/recalibration/attribute.py). The clock stops
at the return, before the driver's hash and final free.

* RLE1 costs **45.595 ms CPU**, of which **10.681 user and 34.914 kernel**.
  The overall 228.323 CPU ms include 9.531 ms separately in CRC.
* Perf assigns a kernel sample to its first user frame. This gives the
  interrupted or served code, not a kernel function or a page-fault
  counter. The saved clock cells contain stage and kernel flags. They
  cannot identify how many of those 34.914 ms are fault handling. The
  conditional all-fault price would be 0.682 µs per 4 KiB of output.
  Treat that as a scale, not a measurement of latency.
* The [release](../../../src/lib.rs) routes compact symbols, inverts
  into block scratch, then calls finish. The [AVX2 loop](../../../src/rle.rs)
  reserves n+64 without setting the vector length, scans 62 positions,
  copies literals and fills runs into the **final** vector. There is no
  later block-to-whole copy on this path. Common 64-byte stores advance
  62 bytes, overwriting two on the next stride. A separate CRC reads
  the appended range before accepting it. A run or CRC error rolls back
  this block, then the owned result drops. Stream validation stays in
  the scanner. The general parallel path separately copies completed
  blocks through whole::assemble.
* The source can zero **scratch** when its length grows. This is separate
  from both output reservation and the kernel clearing an anonymous page
  on demand. The diagnostic at the four Open resize sites saw 232 calls,
  170,095,304 logical bytes grown in 6.04 ms and 220 minor faults, including
  the first allocation. This is an instrumented observation, not 170 MB
  of DRAM transactions. It agrees with the earlier
  [small-block separation STOP](../calling-thread-scratch-zeroing/README.md).
  That test already removed nearly all this zeroing and saved only 1.3%
  on the reader. Its verdict stands.

## VM evidence

[Raw rows](results/train.csv), [means](results/train.txt),
[capacity transitions](results/ops.log), [mapping trace](results/trace.log).
EPYC, 4 KiB pages, THP madvise, glibc 2.41. Instrumented one-thread calls
on CPU 2, seven after the first in each process. These exploratory modes
were grouped by process, so use them to locate cost, not to compare
whole-decoder speed. Times below in ms. The outer total includes the
nested probes. The instrument pulls the AVX2 entry reserve forward
immediately before the unchanged kernel's now redundant capacity check.
Growth inside a run remains in append. Rusage user/system accounting
is coarser than these intervals and may be charged late. Use accumulated
values alongside wall and event counts, never as a per-block stopwatch.

| Storage | Preparation wall | Append wall | Append system | Append minor faults | CRC wall | Total wall |
|---|---:|---:|---:|---:|---:|---:|
| Stock growth | 2.95 | 138.77 | 86.83 | 50,978 | 27.23 | 553.58 |
| Known final size + 1024 | 0.04 | 123.93 | 70.73 | 51,196 | 25.40 | 533.92 |
| Same, one write per page | 111.38 | 28.85 | 0.90 | 0 | 29.11 | 602.49 |
| Same, explicit full zero | 113.71 | 43.34 | 1.32 | 0 | 29.78 | 616.59 |
| Clear prior result | 0.01 | 24.15 | 0.04 | 0 | 23.53 | 400.74 |

All had zero major faults. In the two advance-write cases **51,196**
minor faults move to preparation, with 96.60 and 93.75 ms system time.
Compared with just reserving, touching pages saved 95.08 ms in append,
at a cost of 111.38 ms earlier. Therefore first writes dominate the
fresh append here. The changed timing, amount of CPU noise and extra
stores prevent attributing that entire difference to the kernel. Even
reuse leaves about 816 minor faults and 3.04 ms system across the whole
call. Disposal is outside the reported call and averages 14.22 ms on
stock, 12.35 ms system. It is substantial but cannot explain this stage.

On the first traced call the large output mapping grows from 901,120
bytes to 230,404,096 through eight successful moving mremaps, with no
second 210 MB user-space assembly. On the second, early growth uses
the heap and the large mapping starts at 3,600,384. Consistently, later
stock reserves have about 659 minor faults per call. A changed address
does not establish a copy of all earlier bytes. The host may have
different allocation rules. Trace durations include tracer noise.

### How much is really expansion?

Replay uses the actual inverted blocks captured at finish and verifies
both ordinary and planned expansions against the decoded bytes. Of
209,706,557 inverted bytes, 12,029 runs consume 60,145 and emit **53,784**
(0.0256% of output). **209,646,412 are literal copies.** Net contraction
is 6,361 bytes. The CRC still covers all 209,700,196 bytes. Scanning
for runs costs work even when no bytes repeat.

In eight rotated passes with a reusable block-sized destination, mean
times were 10.62 ms for the stock combined AVX2 scan/copy/fill, 8.07
for a straight copy of the inverted bytes, 6.85 finding runs alone,
0.070 for filling the preidentified runs alone (0.023 empty timing
control), 7.60 for copying spans and expanding from an existing plan,
16.38 to find and size that plan with a colder source. Source warmth,
ordering and overlapping operations differ. These are counterfactual
costs, not additive components. The tiny fill time excludes detection.
Hot scratch and a 210 MB linear destination are different experiments.
The [additional census](results/census.txt) and [counts](results/census.log)
include contraction and expansion workloads. Their capture call retains
all pre-RLE bytes and is excluded from whole-call timing comparisons.

Page-count correction to PREDICTIONS.md, leaving its prices and gates
frozen. The byte count is 51,196.337 pages of volume, spanning 51,197
or 51,198 pages depending on alignment. The pre-reserved VM vector incurs
one minor fault at acquisition and 51,196 on first writes. Page volume,
pages spanned and faults at a particular site differ.

### Does the archived cost disappear after the first invocation?

[Raw call slots](results/i9calls.txt) from `python3 by_call.py i9.tgz`
show mean sampled RLE1 kernel ms of 36.125, 34.958, 35.542 and 35.167
respectively in slots 0 through 3, six rounds each, before normalizing
to unprofiled wall. The corresponding *other* kernel total is 1.13–1.29
ms. The kernel cost follows fresh outputs across calls. This is evidence
against a process startup explanation. The bundle has no returned-storage
arm and cannot say how much of that kernel charge it would recover.
