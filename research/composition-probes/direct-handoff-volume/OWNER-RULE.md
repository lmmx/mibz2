# From aggregate owner changes to bytes

26 December, before any publication-size observations from
[the storage audit](VOLUME-RULE.md). Searches through `a60552acc`
included `changed_bytes`, `cross-worker`, `ownership traffic`,
`transfer fraction`, `same core`, `handoff bytes`, `total variation`,
`queue volume`, `outstanding plans` and `outstanding bytes`.
[The existing local-finish result](../local-finish-schedule/README.md)
already found large changes in the number of cross-thread finishes
with unresolved timing. No schedule or route intervention here.

## What can be inferred

The [registered meter](i9/meter.rs) collects only a count c and total
output y for jobs finished on a different Rust thread from the planner.
That does not imply a different CPU. Conversely, a thread keeping a job
can migrate. The queue does not copy a whole Program on publication.
Bound the amount of **logical data named by those jobs**, separately
from active hardware traffic. Never add the bound to bandwidth or time.

Use the already frozen ten files and both roles. Require the volume
audit to agree with the independent per-block proof. Primary estimates
use the total published stock as defined there. Also show tape only
and the whole width/slot/long tables. Where the denominator is zero
report that directly. No use of local scheduling to infer an i9 rate.

* For each positive stock normalize its per-block vector by its sum.
  Compare to two proxies, uniform job count and output length. Report
  worst absolute error in share over all producer/consumer partitions,
  and exhibit a partition attaining each maximum. Use total variation,
  one half of the sum of absolute differences.
* With count c and output y, give rigorous bounds over all partitions
  satisfying both observations. Use finite affine inequalities on
  residuals `stock − b × length`. Count alone bounds stock by sums of
  the c smallest and c largest entries. Intersect with and never
  exceed that range. Require sound integer rounding. Check every
  pattern on small deterministic synthetic examples by enumeration.
  Require rejection of claims inconsistent with cardinality or
  the minimum and maximum y at that cardinality. Interior claims need
  not have integer solutions. This is a bound, no claim of existence.
* For a workload-independent test of the method, give the reader c
  and y from the first third, half and two thirds of each file (round
  down by count). Require the actual stock to be enclosed in every
  case. Also give a lower bound for a changed set covering at least
  half the output, even if c is unknown. This can use fractional jobs
  from lowest stock per byte upward, by cross multiplication. This
  also applies to a pooled share over repetitions of the same workload.
* Before using any diagnostic report, validate the **whole** bundle
  against the original pin's scoring code. Check output counts and
  lengths and presence of the right worker fields before calculating
  each bound. A later i9 report, if eligible, would use the actual
  c and y for each repetition. No submission, new success criterion,
  attempt or rerun of any timed arm.

## Predictions

On ×4 expect total-stock error above 35 percentage points with job
count alone, below 12 points with output. Expect output to be a
better proxy than count on both ×4 and the long distinct prefix.
For the long prefix expect below 25 points by output. On ×4, knowing
at least half the output changes hands should put at least 38% of
stock among those jobs. The registered prediction about crossing
half by output is untested. For all three ×4 cuts expect the
two-observation interval for stock to span less than 25 percentage
points and at most half the count-only span. Predict a wider range
for tape on the long prefix than ×4 when using the half-file cut.
Report every miss. Use exact byte bounds in preference to proxies
even when a proxy is close.
