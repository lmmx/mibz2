# CPU clock compatibility test

26 December. Follow-up to [the failed H proxy](WIDTH.md), before
computing correction requirements. The mean contrasts, negative H
count and all earlier misses stand. Searches through `a60552acc`
included `negative occupancy`, `wrapper CPU`, `RUSAGE_CHILDREN`,
`before exec`, `CPU inflation` and `CPU tax`. The saved cooperative
grid drops the outer and per-thread readings. Do not estimate a
per-call overhead from batch effort or subtract local timing.

**Test.** Define E = P − C where C is CPU actually scheduled on
behalf of this call within T. E includes wrapper CPU, the difference
between serial CPU and elapsed outside the API, sampling error,
possible post-return work, and any other clock mismatch. Without
extra assumptions E can have either sign. Assuming at most N places
per call requires P − NT ≤ E ≤ P, up to clock rounding. For each
layout, show the signed range of P − NT by request and an example
interval of corrections compatible with **every** eligible row using
a common E. This is an identifiability check, not an overhead model.
Also test E = 0 with nominal rounding.
Positive lower limits assume correct admission and width, without
active thread overlap beyond N, including teardown.

For comparing two calls use e = E₁₀ − E₈. The charged component of
the excess over ideal scaling becomes s − e/10, with
s = (P₁₀ − P₈)/10 and d = T₁₀ − 0.8 T₈. For the mean increase to be
zero requires mean e = 10 mean s. For the mean active component to
tie the rest requires mean e = 10 mean(s − d/2). Report both paired
breakpoints in worker-ms. Compute the 95% paired t intervals on
the **original** 16-round contrasts, including the covariance in
s − d/2. Show a rounding sensitivity on the lower endpoints with
±0.054 worker-ms Q, ±0.05 ms W and ±0.0005 ms T per observation.
These are sensitivity thresholds for an additive shift. They do not
give a confidence interval for a changing unknown correction.

Show algebraically feasible assignments with all the difference on
each side, if they exist. No corrections will be treated as actual
estimates or used to change a decision. Include the grid at widths
8, 10 and 10 in both layouts. Retain all samples.

**Predictions.** Based on the printed means, expect E = 0 infeasible
on at least 60 rows after rounding, the smallest common E in 15–60
worker-ms by layout and a feasible common correction with E ≤ 60.
Expect lower breakpoints after rounding above 60 worker-ms for the
positive contrast, above 20 for the majority, on both layouts against
both controls. Expect feasible alternative allocations in every cell.
A failed prediction narrows the interpretation, it cannot rescue
the missing clock or identify cache contention.
