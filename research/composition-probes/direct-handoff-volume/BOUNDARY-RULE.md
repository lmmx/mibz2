# How did an earlier handoff gain reach the caller?

26 December. Historical secondary analysis before inspecting the paired
API times or work effects. The original [#3940 readback](../../../frontier/deltas/2026-12-25-front-ranks-adopt-readback.md)
already published child-wall ratios. The file list, field names, roles,
layout and 12-round grid are also known. Keep the original decision
intact. This exercise asks about **the API boundary in the present task**
and the source of the gain. No attempt, adoption or pricing change.

Searches on `a60552acc7de` included `front-ranks-adopt`, `21115bc3`,
`front-ranks API`, `API interval`, `wikidata-x8`, `caller ticks`,
`whole-child` and `size slope`. The original score at `21115bc3d44`
delegates to `program-retained-ranks/i9/score.py`, which takes `wall`.
The archived [benchmark](https://github.com/lmmx/mibz2/blob/21115bc3d4400290bd5f465c7b2c7987d012da1b/examples/ab.rs#L1388-L1402)
also reports `api_s`. The clock source is the same git blob as for the
release, the decoder revision is different. Never pool their times.

## Method

* Verify the [receipts and data](ledger.py), pinned harness, compiler,
  frozen role and build scripts, input and output identities, successful
  exits, matching clocks, round pairing and grid. Account for all 648
  records across 27 cells. Reproduce all the archived ratios of child
  walls. Run the same paired log-ratio calculation, 95% Student intervals
  on 12 rounds with 11 degrees of freedom, on the API itself. These are
  individual descriptive intervals. Do not revise the original verdict
  or select guardrails by sign. A failed contract is unresolved.
* For the ten original Wikidata cells (×1, ×4, ×8, distinct at 10
  in two layouts, ×4 and distinct at 20 in default), in addition report
  base minus ranks in ms. Use arithmetic means to add read, API, verify
  and remainder. Apply the [release proxy](LEDGER.md) to each record to
  partition the API difference into CPU-equivalent and uncovered.
  Apply the [caller](CALLER.md) and [outer](OCCUPANCY.md) inequalities
  to bound the CPU effect as well. Take the mean of within-round
  differences with the adverse endpoints paired. Include API rounding.
  Show nominal and extra-error results. Keep missing observations visible.
  The ticks and occupancy meaning require the same host and sampler
  conventions and ten decode places.
* To test the two-size extrapolation independently of the original
  release, pair ×1, ×4 and ×8 within each layout, arm and round at
  ten. Fit the straight line to 1 and 4 only. Report intercept and
  slope, observed minus predicted at 8 and the CPU and uncovered
  contributions. Compute means, then independently give medians of the
  same round-wise contrasts. This is a size diagnostic. It does not
  identify a serial duration or separate thermal effects.

## Forecasts and falsifiers

An equal absolute gain in a 126 ms API call and a 232 ms child would
make the percentage API change about 1.84 times as large. Based on the
published 0.961 child ratio, expect **0.928** at default ten ×4 (range
0.90–0.96). At ×4 JCC32 ten and default twenty expect 0.920 and 0.927
(±0.035). Expect the API point below the child point in all ten original
Wikidata cells. Expect both ×4 and distinct upper API limits below one
in each available layout and width. Count and report every miss.

On ×4, expect a default ten mean saving of 9 ms (5–13), a proxy hole
change under 1 ms absolute, and less than 2 ms absolute change outside
the API. In **each** ×4 cell, predict that even the adverse nominal CPU
saving, in ms per place, exceeds half the mean elapsed gain. Require
all three, plus a positive CPU lower limit under extra error in all
three, before crediting a robust majority of the nominal historical
gain to CPU work. Failure is unresolved attribution, even on a large
point estimate. Scheduled cache stalls and faults count as CPU work.

Expect ×8 within 5% of the two-size extrapolation of the mean API
for each of the four comparisons and the uncovered proxy residual
within 2 ms in absolute value. A miss weakens fixed-cost extrapolation.
A hit does not prove linearity beyond these sizes. None of these outcomes
decides the still-unmeasured S intervention.

Reproduction uses the [independent bytes](S-HARNESS.md) in `$S` and
the original git objects. Prepare the references in a scratch file,
compare with `boundary-inputs.txt` once available, then run the reader.

    python3 -B "$P/boundary_inputs.py" "$S" > "$S/rebuilt-checks"
    cmp "$S/rebuilt-checks" "$P/boundary-inputs.txt"
    python3 -B "$P/boundary.py"

The verifier reuses the historical paired-ratio function after checking
its exact source hash. The ×8 check hashes the two copies through the
same state. The three small-block controls recompress the independent
raw ×1 stream at their original levels. At this checkpoint the reference
generation is still running. Results will follow separately.
