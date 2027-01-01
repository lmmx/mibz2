# B2 — Critical path and overlap

**1 January 2027 · Inquiry, no new validation yet.**

The latest [release model](https://lmmx.github.io/mibz2/benchmarks/performance-model/) yields 9.02% mean absolute relative timing error on eight held-out route/file combinations, worst 20.59%. All eight predictions are too fast. A decoded-byte-only extrapolation fares much worse (39.70% mean absolute error), but this is not sufficient evidence of a reliable absolute model. The per-stage cost accounting is necessary, not sufficient: in the [two-sweep STOP](https://github.com/lmmx/mibz2/pull/4232), an exact 58.96% reduction in dependent visits projects only 0.27–0.86% elapsed-time gain on ordinary ordered Read.

Represent dependencies explicitly: input arrival/discovery, scanner, worker service time/block variability, runnable work and waiting, buffers and ordering constraints, caller delivery and cleanup. Predict the exposed path from a change, not the sum of saved CPU times. Capture actual event timestamps and use controlled perturbations to validate overlap, separating on-core hardware stalls from absent runnable work. A hardware counter slot class is not a wall-time attribution.

Compare the executable model with a bytes-only and additive-stage baseline; freeze predictions before independent input/worker-count tests, report timing error, directional accuracy, uncertainty, signed bias and residuals. Identify what changes when ordered delivery is removed (whole-output/in-memory versus streaming), and where forecasts remain unidentifiable. No changes to production or frozen #4233 gates.

## Evidence and stopping rule

Start from the exact published release, pin the source and build configuration, and keep each investigation on its own branch. Record what was counted, what was measured, what is forecast, and what remains unknown. Freeze the forecast before a candidate or held-out timing trial. Use matched default and JCC32 layouts where appropriate, complete output/error parity and memory guards. Preserve negative results and existing frozen verdicts. Assess the best remaining mechanism after roughly 60 minutes; stop by 90 minutes if no material, falsifiable gain remains. Research that needs a physical measurement can finish with a dry-tested recipe and precise handoff instead of waiting for the machine.

A VM screen is not an i9 qualification. A model improvement is not a decoder speedup. A reviewed candidate must pass the normal independent review, registration, workstation and release process before adoption. Account for the shared workstation and do not disturb an active run; do not use a new research line to block a release already qualified. Ordinary engineering steps need no additional owner sign-off, but correctness and evidence integrity are non-waivable. Assess performance trade-offs proportionately and keep the originally scored verdict.

## Original investigation brief

Build an executable overlap-aware performance model from exact published mibz2 0.5.42. The 10T Wikidata model shows ~62% CPU occupancy in streaming versus ~96% in whole output. The stopped inverse-BWT study eliminated 59% of dependent visits but predicted <1% elapsed-time gain because ordered delivery masked the worker savings. This is a crucial failing case for a simple sum-of-costs model.

Represent actual dependencies, scanner/worker/consumer service times, block variability, runnable-but-waiting work, queue occupancy and ordering constraints. Predict exposed critical-path changes when work or buffering changes; separate on-core hardware stalls from idle worker time. Use real measured events and controlled perturbations, not fabricated stage durations or assumed perfect overlap. Test the model against frozen historical experiments, then freeze genuinely prospective predictions for disjoint workload/worker-count combinations. Compare to simple baselines and report directional accuracy, relative wall-time error, uncertainty and model failures. Derive which potential stage improvements would actually shorten delivery.

Do not change production decoding or #4233's gates. Reassess at 60 minutes; by 90 push executable model, tests, reproducible study and a precise next measurement handoff or STOP. No unreviewed i9 work.
