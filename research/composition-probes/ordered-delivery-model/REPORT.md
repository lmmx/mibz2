# Ordered delivery on mibz2 0.5.42

**Decision — STOP for choosing optimizations from predicted wall time.**
The model captures some masking and backpressure. It does not transfer
service cost accurately enough to price a new decoder. No workstation
run, production edits or #4233 action. All observations below come from
either existing evidence or the local Xeon VM.

## What would shorten delivery?

For the archived T10 Wikidata ×1 median shapes, the scanner is the most
promising station. A 10% scanner CPU cut projects 2.75–3.12 ms off a
39 ms call. A 20% cut in the **entire worker** projects only 0.15–0.46 ms.
On the VM, removing real extra worker work under a scanner dose shortened
the median paired time in all six cases. Five intervals clear the 3%
band. The effect depends on machine, worker count, service distribution
and consumer. The VM cannot confirm a physical scanner speedup.

| Conditional saving on ×1, ms | D | JCC32 |
|---|---:|---:|
| Scanner −10% | 3.117 | 2.751 |
| All worker service −20% | 0.154 | 0.456 |
| Chase only −20% | 0.023 | 0.155 |
| Spell and settlement −20% | 0.046 | 0.141 |
| Consumer −20% | 0.018 | 0.049 |
| #4232 packet credit | 0.104 | 0.340 |
| Scanner −10% plus packet | 3.492 | 3.586 |

The combined projection is larger than the sum of the isolated gains.
Reducing scanner work changes which worker delays reach the endpoint.
The same logic limits gains from wider buffering. On the VM, reducing
the window from 4W to W slowed c03 at W1 by 20.0% [6.0%, 52.7%] and
c07 at W3 by 23.8% [3.6%, 40.5%]. Neither W5 result resolved. Doubling
4W to 8W in the six zero-dose **conditional replays** changes delivery
by −0.16 to +0.91 ms saved. No wider-window arm was timed. The dose
experiments add work. Removing native work could change contention in
other ways.

## Two clocks and two output contracts

The [release calibration](../../cost-map/calibrations/v0.5.42/calibration.json)
uses Wikidata ×4. Its streaming measurement is a lent in-memory stream.
Whole output has a different dependency graph. In
`src/placed/contiguous.rs`, workers plan lengths, advance an ordered
frontier of disjoint output slices and prioritize ready finishes.
They can finish out of order. Treating it as Read with a faster copy
would erase the difference. This study models the stream. It uses
whole output only as a measured reference.

| Archived mode | Wall ms | CPU ms / wall ms | Fraction of 10 CPUs | Chase CPU ms | Chase backend-bound slots |
|---|---:|---:|---:|---:|---:|
| Stream | 137.893 | 6.210 | 62.10% | 136.61 | 57.62% |
| Whole | 103.973 | 9.637 | 96.37% | 179.66 | 57.66% |

Backend-bound is the PMU top-down slot residual after retirement,
front-end loss and bad speculation (recalibration/model.py). It is
on-core pressure, **not** a percentage of elapsed time or recoverable
cycles. CPU time includes these stalls. The stream dispatch on the i9
at ten requested threads uses **six** OpenCells workers and 24 slots,
plus scanner, feeder and consumer. The 37.9% gap to ten CPUs is not
a pool of sleeping worker time. In the archive's sampled role calls
the scanner uses 135.56 ms over a mean 139.46 ms. The role ledger in
#4232 separates a seventh thread with no decoding samples. Six active
decoders can consume at most six CPU equivalents even with no gaps.

The VM has five visible Xeon 8573C vCPUs, a four-CPU quota and no core
PMU exposed. Thread CPU and Linux runnable wait are measured separately.
No local cache-miss or stall-cycle attribution is possible. As a
separate illustration of the distinction, the older
[pool PMU intervention](../pool-thread-counters/readback.md) attributed
65% of an extra 156.7 core-ms to DRAM stalls at higher concurrency.
Those prices are not imported into 0.5.42.

## Retrospective falsification

All historical outcomes were knowable. The [stopped study](https://github.com/lmmx/mibz2/tree/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost)
reported 26,368,392 → 10,822,721 visits. Following its fixed-LONG,
zero incremental constructor scenario, the gross credit is 30.415
core-ms. The original 0.8359 discount leaves 25.42 core-ms (14.42% of
176.25 worker core-ms), allocated to each measured block by eliminated
visits. Charge the same scanner, output and fallback as its control.
The additive worker/W saving of 4.24 ms would clear 10%. In the event
model, the last blocking index is 429 in both layouts. On D the binding
chain contains 33.883 ms of scanner, 0.771 ms of worker and 0.092 ms of
reader. Its 17.96 ms of accumulated reader wait is not separately
recoverable. Earlier delivery at one block can make the next wait longer.
The two baseline spans have fitted residuals of 4.354 and 4.317 ms.
Their ×1 wall match is by construction.

**Fragility.** [sensitivity.py](sensitivity.py) independently parses 20
archived ×1 calls. With starts fixed, 20% less decode CPU moves the median
final request by only 0.696 / 0.526 ms (local VM times). Re-normalizing
each individual shape to the same physical phase totals and allowing
rescheduling gives packet gains of 0.462–2.989 ms in D and 0.537–1.368
ms in J, medians 0.889 and 0.917 ms. These are sensitivity scenarios.
The original less-than-1% result applies to the median shapes. It is
neither a guarantee nor a measured candidate result.

The same physical prices on the direct ×4 trace give **186.4 / 279.4 ms**
against 140.0 / 140.9 ms stock. Repeated copies of the ×1 median shape
give 140.77 / 141.92 ms. The latter reuse ×1 calibration, and ×4 CPU
helped price ordinary delivery, so they are not independent successes.
The direct h06 errors are +0.4% / +2.2%. The one-byte fixture misses by
+85% / +120%. [history.json](history.json) retains the entire transfer
panel. Do not silently substitute repeated copies for measured ×4 shapes.

An independent [archived worker sweep](../../../bench/competitors/2026-12-31-stream-wikidata-0.5.42)
uses file Read and hashing, one CPU per requested physical core.
The dispatch map for T2–10 is W2,3,3,5,5,6,6,7,6. Ten rounds per T,
eight contrasts against T10. Fixed D demand and residual, no refitting.
The D prices originate in a different, unrestricted placement. See
[all historical scores](history-scores.json).

| Model | Directions | Absolute wall MAPE | Paired ratio MAPE |
|---|---:|---:|---:|
| Event replay | 7/8 | 6.44% | 7.21% |
| Add stages with worker/W | 6/8 | 74.73% | 21.52% |
| Max station or CPU floor | 7/8 | 7.73% | 6.93% |
| Hold ×1 D wall | 2/8 | 26.30% | 29.63% |

The maximum baseline slightly beats replay on ratio error. T7 is the
clear direction miss. Replay expects 1.021× T10, observed 1.151×
[1.097, 1.180]. Same worker count does not imply the same speed under
different affinity and competition for cores.

## Prospective test

[Protocol](PLAN.md) d1b64102c → [training](data/train.jsonl.gz) →
[remote numerical freeze](https://github.com/lmmx/mibz2/commit/0b65dd1044927168185a9fb078b645e277fd29ff)
→ [outcomes](data/test.jsonl.gz) 40285476b. The forecast was pushed
and read back before the first test run at 11:03:50 UTC. Both data
headers record identical binary digests. The first six October windows
and December c01 at W2 and W4 supply service. c03 and c07 are separate
December chunks with 75 and 72 complete blocks. Neither those files
nor W1, W3, W5 supplied any timing to the VM fit. The inputs share a
data family. Untimed metadata, including decoded lengths, is required.
This is not generalization to arbitrary compression workloads.

The study recorded 560 untraced calls and 114 trace calls, including
controls. Every output matched libbzip2. Another 12 fixtures × two
worker counts × seven arms agreed with the stock library on all prefix
bytes, EOF and error details, including 154 failing-input comparisons
([checks](errors.tsv)). These are spot checks. The research exports
do not change the shipping path.

Each test cell has seven randomized matched rounds. The zero-dose
experiment control and six variants supply 42 absolute walls. Six ratios
against control plus removing the worker dose from the joint arm supply
42 directional calls. Faster means below 0.97, slower above 1.03.
For predicted p and observed o, MAPE averages |p/o − 1|. Observed o is
the median wall or median paired ratio. The baselines use the same
transferred CPU demands and lifecycle. Each cost model gets one scalar
from training controls only. Unchanged repeats the overlap model's
control. Details in [FREEZE.md](FREEZE.md) and [fit.json](fit.json).

| Model | All directions | Resolved subset | Wall MAPE | Ratio MAPE |
|---|---:|---:|---:|---:|
| Event replay | 31/42 | 20/20 | 21.16% | 15.31% |
| Add | 30/42 | 18/20 | 25.29% | 19.99% |
| Max | 28/42 | 18/20 | 22.43% | 16.24% |
| Unchanged | 4/42 | 0/20 | 36.33% | 16.20% |

Resampling matched rounds 2,000 times gives central 95% ranges of
61.9–85.7% direction, 18.0–24.8% wall error and 12.1–25.7% ratio
error for replay. These are uncorrected, conditional on the six cells,
and do not cover host drift or model selection. The 20 resolved intervals
lie entirely within one direction class. The other 22 still count. All
42 observed wall medians fall in the training-draw ranges, but the
median width is 123% of predicted wall. Only 22/42 paired ratios fall
in their corresponding draw ranges. They are poor uncertainty estimates.
[All paired observations](contrasts.tsv) · [signed errors](test-scores.json).

| Input, W | Control forecast / observed ms | Wall MAPE across arms | Directions |
|---|---:|---:|---:|
| c03, 1 | 222.9 / 255.3 | 14.9% | 5/7 |
| c03, 3 | 99.9 / 177.2 | 25.8% | 5/7 |
| c03, 5 | 101.5 / 159.1 | 24.9% | 4/7 |
| c07, 1 | 225.5 / 219.7 | 7.0% | 5/7 |
| c07, 3 | 97.6 / 148.3 | 29.6% | 7/7 |
| c07, 5 | 103.0 / 150.2 | 24.8% | 5/7 |

## Where the prediction breaks

* The model underprices every W3 and W5 wall. A c01 control trace
  at W4 needs a median 231.65 worker core-ms for 63.9 MB. Single c03
  and c07 control traces at W3 take 330.53 and 336.12 for 60.3 MB.
  Bit lengths and output sizes miss cost differences, and host load
  can change between panels. Median achieved/requested total spin
  dose per dosed arm-cell rises from 1.105 to 1.334. The same nominal
  scanner dose in joint and scan can have different realized costs.
  No causal split between machine drift and input mix is identified.
* In c03 W5, worker lifetime sums to 631.92 ms. CPU accounts for
  402.91, runnable wait 76.18 and receive sleep residual 145.22.
  The remaining 7.61 includes other blocking and clock boundaries.
  Reader wait is 95.02 ms, including 58.61 waiting with later output
  ready. Replay of this trace's own CPU demands estimates 185.85
  worker run-queue ms and 12.62 outstanding blocks versus 8.92
  observed. A fluid four-core share misses the VM scheduler's bursts.
  A 16.2 MB ready peak in the joint trace shows why the 12 MiB
  admission test cannot be interpreted as a hard allocation limit.
* Replaying **each test trace's own** service yields 5.46% wall MAPE
  versus those traced calls, with mean absolute errors 10.67 ms in reader
  wait, 5.17 ms in head-of-line blocking and 26.68 worker run-queue ms.
  This conditional reconstruction benefits from observing the answer's
  service times. It cannot rescue the prospective score. Diagnostics
  retain every [trace](test-traces.tsv) and [counterfactual](test-sensitivity.tsv).
* Across held-out cells, median paired zero-dose/stock ratios range
  from 0.970 to 1.108. Traced controls run at 0.69–0.97× the untraced
  experiment medians. Traces run later, so this is not an isolated
  measurement of probe overhead. CPU doses, code layout, wakeups,
  allocation and contention can affect more than one station.
  [Untraced arm ledger](test-arms.tsv).

## Disposition

Stop using these prices to rank changes or justify i9 time. The most
useful next measurement, **only under a new design**, is a VM-only
separation of service drift from scheduling error. Use fresh disjoint
blocks, three workers, 12 places and fixed four-CPU quota. Randomize
short matched groups of unmodified, zero-dose, and worker-dose calls,
with trace on and off interleaved. Capture per-thread CPU and schedstat,
cgroup throttled time before/after each call, attained dose, ready-byte
peak, allocation volume and wake delay. Hold out a later time segment
and a second input. Compare predicted service totals first, conditional
schedule second and untouched wall last. Precommit tolerances before
collection. No part of that experiment has been scheduled.

## 60-minute reassessment

At 11:48 UTC on 1 January 2027, retain **STOP**. A clean local clone at
71d7c13bb reproduced the forecast, both score files, all trace reports,
20 historical sensitivity cases and the interactive packet timeline
byte for byte. All 11 tests passed. Grouping the unchanged 42 signed
errors in test-scores.json by W gives mean absolute errors of 10.93%,
27.72% and 24.85% at W1, W3 and W5 respectively (14 walls each).
The direction scores split 14/21 on c03 and 17/21 on c07. The advantage
over the maximum baseline is too small to recommend choosing a decoder
change from these predictions. No post-test fitting or extra timing.
