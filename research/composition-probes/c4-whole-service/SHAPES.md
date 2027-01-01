# Check what can transfer

First physical replay, 11:06 UTC, in the commit containing this note.
The direct transfer of W4 medians to ten workers gives 104.129 ms (D)
and 104.666 ms (J) in the worker epoch **alone**. This already exceeds
the observed 103.973 ms call. Raw W10 and the counts-only sensitivity
leave positive time for the candidate scan. Keep all results.

In the W4 transfer the first four large plans individually receive
4.28–8.39 core ms of rank cost. The interval from successful read to
induction includes initial buffer acquisition and misses the rank work
done in the joined front itself. Charging that short interval all the
physical rank and pass-one samples overweights startup. Test a single
accounting correction. Keep the published stage totals, use joint
front + rank-setup weights for both of those costs, and change nothing
else. This is a sensitivity on already collected traces. No new timing
or product intervention.

The feasibility check is the 103.973 ms wall less modeled epoch less
at least the scan CPU / 10. Mark every transfer that yields a negative
remainder as incompatible. Use no incompatible projection for the central
numbers. Retain the complete sensitivity and unit-conversion numbers.
The residual in compatible cases stays fixed across counterfactuals.
The test is necessary and insufficient for accuracy.
