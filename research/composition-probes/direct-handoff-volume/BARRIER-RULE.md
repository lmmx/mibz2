# A sharper bound on the historical gap

26 December 2026. Retrospective. The aggregate rows and caller magic,
other and residual columns of [the ledger](ledger.txt) are already
known. This is a forecast of arithmetic consistency and the usefulness of
an identification bound. No repeated measurement. No new arm.

For each of the same six first calls only, use the separate caller and
worker elapsed fields. Require the same job, pin, decoded identity, pass
and 1 + 18 thread guards. Check that discovery and block service do not
overlap on that source. Let subscripts 0 and 9 denote the caller total
and the equally divided total of the nine others. A scan interval must
last at least `L = max(M0, M9)`. The disjoint following service interval
must last at least `D = max(B0, B9)`. Use per-call bounds before means,
no average substituted inside the maxima. Test

    T − B/10 = M/10 + (L − M/10) + (D − B/10) + (T − L − D)

and derive feasible bounds for discovery and for everything wholly
outside these two intervals. The middle terms are mandatory imbalance
given unchanged work totals **by role**. Do not assign them to a
specific event. Neither term is extra to the previously measured gap.

Expect L set by the caller, with 0.9–1.5 ms of excess scan capacity
per place in each layout mean, below 1 ms from the corresponding
block imbalance, and 7–9 ms remaining after both lower bounds. This
would make a reduction of over 9 ms by removing only outside work while
preserving these per-role times inconsistent with this instrumented
historical case. Report misses. If any term is negative beyond the
1 µs timer resolution or any accounting check fails, invalidate the
bound. It cannot establish a newer release's gap.

Separately, `ThreadState::new` at the instrument pin `3c8918fa` collects
64 empty counter reads before its first stage stamp. All guards are
nested inside the timed interval. Split those exact calibration spans
out of the unbracketed X column in the original accounting. Expect below
0.2 wall-equivalent ms (2 worker-ms) per call. Require the intervals fit
both caller and worker residuals, and the counts to match the guards.
Costs of calibration outside the timed reads remain unknown. These
columns overlap the bound above. No empty-read price extrapolation to
hot-loop reads or clock overhead deduction.
