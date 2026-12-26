# Is the gap bigger than the bandwidth margin?

26 December. Before computing within-record rates and transfer
thresholds on the 0.5.35 [first-touch archive](../../explorations/contended-first-touch/README.md).
[The ledger](LEDGER.md) already reports independent 10-worker medians
of 1,442.09 MiB read and 1,850.50 MiB written. [The original analysis](../../../docs/journal/2026-12-23-contended-first-touch.md)
reports the highest mixed memory-controller rate as 33.9 GB/s, from
median reads plus median writes divided by a separate time trial
median. A [different calibration](../../../frontier/deltas/2026-12-07-i9-bandwidth-budget-result.md)
measured logical throughput for streams of one kind. Do not use that
as a bound on mixed physical bytes. [The first-call analysis](../../../docs/journal/2026-12-22-first-call-output-memory.md)
also explains why a warm-page store is a poor model of a fresh one.

Searches through `a60552acc` included `contended-first-touch-i9`,
`output page faults`, `cache contention`, `memory bandwidth`,
`uncore_imc`, `data_reads`, `data_writes`, `controller traffic`,
`DRAM ceiling`, `traffic per output`, `IMC`, `memory-controller`
and `bandwidth floor`. The stopped first-touch, page and placement
experiments stay closed. This asks about the total traffic budget,
without assigning any of it to a particular object.

## Audit and limits

* Reauthenticate the original receipt, archive, compiler, runner
  and decoder sources, full grid, units, counters and cell types.
  Reproduce the published score with the documented one-line reader
  correction for in-situ rows that lack `map_pages`. Check ordering,
  unit lines and recording coverage. The earlier in-situ probe checks
  length, with no output digest. Distinguish 10 unrestricted, 8 on
  eight cores with different decoding, and drop-only. Width 8 here
  does not give the eight-direct arm of [the older study](WIDTH.md).
* For every memory-controller sample, sum physical read and write
  counters in binary MiB, convert to decimal GB, and divide by its
  own operation bracket (call or micro). Compute medians of the
  three **ratios** for each condition. Use the maximum of the
  micro-cell medians as a reference B. Report the highest individual
  rate and the old mixed-run figure too. Check CSV running time
  against the operation bracket separately. If these times are
  inconsistent, report their difference and keep explicit which
  rate each clock implies. Include every recorded row.
* Let M be the median of the three total bytes in the in-situ
  ten-thread region. Compare M / B to the 83.8800784 ms objective.
  Compute needed traffic reduction M − B × target, the required
  service rate for constant M, and the background rate within these
  calls which alone could explain the discrepancy. Also give worst
  observed combinations (smallest M and highest rate), and adverse
  sensitivities at 10% less traffic, 10% higher rate, then both.
  Repeat on eight as a route contrast. Report the six individual API times
  in seconds and bytes directly from the controller records separately
  from the seven time-only calls.
* The controller is system-wide, including prefetch and other users.
  Pending dirty lines and bracket skew can matter. Rates observed
  on write-heavy traffic are examples, never a hardware maximum.
  No summing time for bandwidth with already overlapping CPU work.
  No extrapolation from old to new as measured. No prescription to
  change stores or allocations based on this analysis.

## Forecast

The aggregate priors are known, but their matched clocks are new.
Expect B of 32–36 GB/s, an in-situ rate of 23–28 GB/s (65–85%
of B), and 3.3–3.6 GB per region at ten. Expect 8 to transfer
0.2–0.6 GB more. Expect the implied nominal shortfall at ten to
be 0.45–0.8 GB, positive even on the most favorable observed pair.
Predict one 10% adjustment at a time still leaves a shortfall.
Both together may erase it. Forecast the nominal rate threshold
at 40–43 GB/s. If any denominator or order fails, leave that
comparison unpriced. If no difference survives either single
sensitivity, drop any priority for a fresh controller reading.
Otherwise require such a reading before calling a traffic reduction
necessary on the current build. This is not a second timing request.
