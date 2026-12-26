# Can the disposal allowance transfer to the outside control?

26 December. Companion to [the counter check](OBSERVER.md).
Separate the direct release timer from the older 0.5.33 unmodified
process. The direct process run-time means are already known as
1,432.75 and 1,485.12 worker-ms after subtracting the mean reading
control. The [cost map](../../cost-map/calibrate_release.py) gives
44.129 ms disposal in default, computed on instrumented observations
of the caller. [The reconciliation](../../../docs/journal/2026-12-23-cost-map-reconciliation.md)
warns against spreading a serial release across the workers.
Evidence search includes `release_boundary`, `release allowance`,
`whole-process check`, `call-only`, `caller overhead`, `0.5.33 timing`,
`3271d52`, `time_running` and `stage counters control`.

* For each layout rederive the difference of caller medians for
  later vs first other elapsed across all passes of direct and
  serial. Check default against the archived prices. Do the same
  with enabled readings for comparison. Expect at most 1 ms change
  between the two estimates within each cell.
* Use the direct core-pass whole driver. For each of seven processes
  call the reported wall W, and its perf run time minus mean of the
  seven reading controls P. Demand all four run times agree and
  100.00% printed coverage. Keep W and P together. Keep the actual
  processing order. These processes free the output before the
  timer ends. The difference of means from the previous analysis
  must match. No VM data.
* If elapsed disposal plus small wrapper work takes D in W, and
  the main thread is off CPU for U of that duration, write P as
  C (CPU in the API) + D − U + E. E includes the difference in
  startup, file and exit costs and possible worker cleanup outside
  the API. Thus 10(W−D) − C = 10W − P − 9D + E − U.
  At E−U zero the largest D leaving nonnegative slack is
  (10W−P)/9. Applying this test to serial instead eliminates D and
  gives W−P+E−U. The range of these controls cannot guarantee any
  bound for E or the actual D on direct calls.
* Predict a median direct threshold between 35 and 55 ms per
  layout. Predict **at least one** negative direct result in each
  layout after applying its own caller elapsed allowance at zero
  other error. Predict absolute median serial discrepancy below
  3 ms. Retain any negative values. Test sensitivity to using all
  seven individual read controls, up to 0.0005 ms of W rounding,
  50 ppm coverage uncertainty and ±5 worker-ms in E−U. Predict
  a sign change remains possible for the minimum direct result in
  at least one layout. Print the E−U needed for each row to break
  even and the change in the zero-error result if D moves by
  ±5 ms. Do not fit a clock error or a corrected allowance.
  A failure precludes treating those allowances as individual
  disposal measurements. There is no transfer to release runs.
