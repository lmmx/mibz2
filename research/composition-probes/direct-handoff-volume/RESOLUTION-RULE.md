# What size of change could twelve pairs resolve?

26 December. A secondary analysis of old i9 runs, frozen before
computing paired API dispersion or splitting it between work and
occupancy. Prior medians, individual 0.5.38 calls, published #3940
child ratios and earlier ledger projections are known. This has no
effect on [S's registration](i9/RULE.md), its one attempt or its
gate. It cannot establish a new speedup.

Evidence search at `a60552acc7de` covered `paired dispersion`,
`minimum detectable`, `round variance`, `cooperative noise`,
`same binary`, `null pair`, `scheduler noise` and `thread task ticks`.
The [general policy example](../../../docs/journal/2026-11-07-general-plan-policy.md#L767)
uses the observed round dispersion and critical value to ask what would
be visible. Here the critical value and decision come from the registered
API test alone. The target is small, about 0.88% for S, 0.37% for T,
0.31% for D. A correct mechanism can still be hard to distinguish.

## Data and forecast

* Compare ×4 on [release 0.5.38](CALLER.md) at 20 requested over 10 by
  round. Both run the same ten-place path. This is a check of spread at
  a common effective width, with distinct requested widths and order
  effects still possible. It is not a randomized A/A. Also show ×1.
* Use all 12 matched pairs from each of the three ×4 [#3940](BOUNDARY-RULE.md)
  comparisons. Different revisions in these pairs, different harness
  ordering from S. Show the other seven original Wikidata comparisons
  for context. Preserve all rows and reproduce the raw decision
  intervals first. Do not fit these results to the projected changes.
* For each grid use api_s and the same Student log-ratio interval. With
  s the sample SD of paired logs and h = 2.2009851601 s / √12, a point
  ratio must be **below exp(−h)** to yield an upper endpoint below one.
  Report the corresponding minimum reduction, its ms at the local
  control geometric mean and each of the three frozen ratios times
  exp(h). Compare child and API spread separately. This calculation
  holds dispersion fixed. It is neither power nor a transfer guarantee.
* Predict the API hurdle exceeds 0.88% in at least two of the four
  ×4 comparisons and 0.37% in at least three. If the first condition
  holds, regard failure to clear the primary upper limit as a material
  risk at the priced effect. The original interpretation of any
  measured result remains binding.

## Is this variation in CPU work or unused capacity?

For each pair let d = ln(Tb/Ta), k = d/(Tb−Ta), with k = 1/Ta for
ties. Use the [same proxy](LEDGER.md) for per-place CPU C and
uncovered capacity H. d = k ΔC + k ΔH. Allocate the variance of d by
its covariance with each term, normalized by Var(d). These fractions
sum to one, may be negative or above one and are descriptive only.
They depend on the CPU attribution and include shared measurement error.
Also compute the range for the CPU fraction by taking the simultaneous
least and greatest linear contributions allowed by the [clock limits](CALLER.md)
on each ΔC, with d and k held at recorded values, including rounding
on C. This bounds attribution to true CPU of the recorded change under
those assumptions. It leaves any API rounding remainder in the complement.

Forecast proxy CPU fractions above one half on at least three of the
four ×4 comparisons. Treat a majority attribution as supported there
only if each nominal lower limit exceeds one half. Expect at least one
wide bound to prevent that conclusion. Keep the two goals separate.
A CPU-heavy mean gain does not require CPU-heavy scatter. Report misses,
invalid grids and sensitivities. No additional data collection.
