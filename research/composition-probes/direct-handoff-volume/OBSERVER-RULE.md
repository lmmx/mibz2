# How large is the observer inside the gap?

26 December. Retrospective on the 0.5.33 i9 bundle only, building
on [the two clocks](CONTEXT.md) and [output lifetimes](ROLES.md).
[The original account](../../explorations/stage-counters-i9/README.md)
already gives approximate whole-process ratios and extrapolates
empty reads for the entire call. [The cost map](../../cost-map/plan.py)
removes a disposal allowance from historical other overhead in
release profiles. Do not count either as a new observation.

Evidence searches at `a60552acc7de` include `other_overhead`,
`stage_whole`, `empty_reads`, `counter reads`, `instrumentation cost`,
`empty bracket`, `non-multiplexed` and `stage-counters-i9`.
The journal's old 71.2 worker-ms direct overhead and the first-call
27.62–28.36 elapsed worker-ms are already known.

1. Verify the two clocks' brackets, decoder hash, scope, retention
   and event encodings again. Use the 64 task-counter differences
   per guard. The calibration's wall timer covers an extra read.
   Use enabled ns and unscaled counters, separately per pass, role,
   layout and call. Price each recorded window at its role's average
   empty read. Report estimates for the original three groups
   (block B, discovery M, other O), independently of the calibration
   itself which occurs before the guards start charging. The real
   reads are interleaved with work. An empty read omits stack,
   lookup and accounting operations, and is neither a measured
   actual charge nor a bound.
2. On the three **first** direct calls per layout, take ratios of
   sums. Predict 10–25% of enabled O in window charges, below 10%
   for the caller, above 15% for the combined helpers and <0.1%
   for M. At twice the empty-read price expect remaining enabled
   O to exceed 10 worker-ms per layout mean. Expect B to carry
   over three times the charge of O and the entire gap charge
   (M+O) plus actual calibration to be below 0.7 ms per place.
   Preserve signed residuals. Report all failures.
3. Examine the direct **core** passes. Predict at least 85% of
   the increase in mean O enabled time and at least 85% of the
   extra instructions on the six later calls come from the caller.
   Check the same contrasts for cycles, branches and branch misses.
   Do not infer that all of this is output disposal. Retain the
   active caller ms after subtracting one and two read charges,
   with roles separated. A count of instructions does not identify
   a kernel, scheduler or source line.
4. Outside control on all three routes, default and JCC32. Compare
   the mean of the six **later** instrumented sums to the difference
   of means across all seven fresh processes and seven `read_only`
   controls on that layout. No arbitrary pairings. The whole-process
   driver never checks a hash in these measured cells. It always
   frees the direct and serial output by its wall reading, and
   never collects streaming blocks. Preserve the execution and
   lifetime differences and verify the four CSV event run times
   before interpreting them. Compare cycles, instructions, branches,
   branch misses and enabled duration if coverage permits. No ratio
   of one top-down pass to a different pass.
5. Expect raw direct instruction and cycle sums within 5% of the
   corresponding independent control, and one charge to move the
   absolute instruction discrepancy closer to zero in **both**
   layouts. To test whether that result is robust to startup noise,
   take every later sample against every difference of individual
   whole and file-control readings. These are sensitivity cases
   sharing samples. Predict improvement for instructions in over
   75% on each direct layout, and no such generalization for
   cycles. Keep the other two drivers as checks. Report the
   implied multiple of empty-read price that reconciles the two
   means even if negative. Neither these differences nor their
   uncertainty become credits on 0.5.38 or on any candidate.
