# B1 — Recalibrate the actual cost planner and expose memory latency

**1 January 2027 · Inquiry, no new calibration yet.**

The [0.5.42 performance model](https://lmmx.github.io/mibz2/benchmarks/performance-model/) has recent stage measurements, but the older registered cost planner profile is 0.5.35 and all 17 registered prices are invalidated at the observed source. The ideal-parts oracle receipt derives from 0.5.24; the historical 10 GB/s floor estimates are from 0.5.33. Neither should be treated as a current prediction. The page also records a missing physical wiring price, unnamed first-touch residual, and the inability of a single L3 latency curve to explain the Open walk and lazy kernel's different exposure to latency.

Map each term to its current operation, scope, work count and provenance. Retire irrelevant prices and build runnable calibration probes for instruction demand, cache traffic, L3 request rate and exposed stalls for individual kernels. Use controlled perturbations to check whether the measured change affects wall time, distinguishing actual hardware measurements from Cachegrind estimates and overlapping costs. Rebuild useful floor estimates rather than refresh a number's date. If kernels have different request rates or overlap, use a defensible model that expresses the distinction.

Freeze held-out predictions on disjoint inputs and report signed bias, error and uncertainty; do not fit the holdout. Make the planner/exporter refuse silently invalidated prices. Return a ranked short list of actionable cost-reduction opportunities and identify the measurements required before relying on them.

## Evidence and stopping rule

Start from the exact published release, pin the source and build configuration, and keep each investigation on its own branch. Record what was counted, what was measured, what is forecast, and what remains unknown. Freeze the forecast before a candidate or held-out timing trial. Use matched default and JCC32 layouts where appropriate, complete output/error parity and memory guards. Preserve negative results and existing frozen verdicts. Assess the best remaining mechanism after roughly 60 minutes; stop by 90 minutes if no material, falsifiable gain remains. Research that needs a physical measurement can finish with a dry-tested recipe and precise handoff instead of waiting for the machine.

A VM screen is not an i9 qualification. A model improvement is not a decoder speedup. A reviewed candidate must pass the normal independent review, registration, workstation and release process before adoption. Account for the shared workstation and do not disturb an active run; do not use a new research line to block a release already qualified. Ordinary engineering steps need no additional owner sign-off, but correctness and evidence integrity are non-waivable. Assess performance trade-offs proportionately and keep the originally scored verdict.
