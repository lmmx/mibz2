# How a one-event discrepancy enters the packing sensitivity

The aligned ×1 S split has 981,218 simulated conditional misses
against 981,219 in the original profile. The first unmatched
dump setting also reports 981,218. The non-split comparison of
self events puts the difference of one in the allocator. The
default layout's input path spelling differs but its absolute
event totals agree. The [check](INDIVIDUAL-RECONCILE.md)
requires reconciling totals and marking differences.

Apply [the replay rule](PACKING-RULE.md) to the two instruction
vectors after confirming equality to the original profiles, the
default charged score if it reconciles and the uniform vector.
Keep the charged JCC32 vector as a **separate diagnostic** using
its own verified split only. Show every original replay prediction
on it as well. No replacement of the old profile and no new run.

One count of Bcm at the historical charge changes U by twelve.
Test all 232 hypothetical assignments of a single extra miss in S,
one per simulation, using the same signed allocation to work and
integer rounding. This need not be how the discrepancy arose.
Compare the assigned per-block amounts and identify every
distinct vector. Separately verify the unmodified ×4 replay at
ten places on each distinct vector. Expect a maximum absolute
change of at most 2 ns on an individual plan after allocation,
and under 1 µs on the modeled wall vs using the measured split
as is. Test the two limits independently. A change in order of
issue near a tie could violate the second one even if the first
holds. A split result can remain diagnostic even if every
sensitivity is small.
