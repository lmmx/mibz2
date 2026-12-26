# How much of the gap had to be active?

26 December, after [the two clocks](CONTEXT.md). The CRC sign error
makes it important to remove individual stage offsets from the
argument. Use the same search and kernel evidence as that check.
The totals of both clocks are already known. Freeze the implications
before computing the bounds per record.

**Containment.** A guard reads the first group sample during
calibration, takes 64 differences and then credits the following
differences to the stack. Its final read precedes the last elapsed
mark. All of these counter intervals are inside the call even if an
individual mark moves relative to its counter reading. Establish
this in the pinned source including scope ends and drop order.
Keep interpretation conditional on the perf context clock. The
desired conclusion is about whether the decoder's task contexts were
active. It neither measures instructions retired nor excludes time
on profiling.

Let A be the enabled duration summed across guarded and calibration
windows. For the caller and the background separately let b be the
recorded block elapsed sum, m the scan, o the other elapsed, x the
unbracketed capacity, and L their sum. Compute

    activity outside b ≥ max(0, A − b)
    activity within o ≥ max(0, A − L + o)
    capacity without active task contexts ≤ L − A

These are overlap inequalities, independent of the attribution of
any one event to any one stage. Use each role's own capacity and
sum lower limits after applying the maximum. Show the control with
the roles combined. Verify inequalities on synthetic small intervals,
including mismatched marks. In stress checks, charge the displayed
wall precision ±0.5 µs, and reduce A by 100 ppm and separately by
1%. Also allow the block and other recorded lengths to be adverse
by 100 ppm in the first stress and by 1% in the second. These are
scenarios. A negative feasibility slack needs explanation. Use
the six first records and keep the later ones out of the conclusion.

Based on the first-call means, predict the nominal minimum active
part exceeds 39% of the gap in both layout means, with at most 8 ms
per place across the whole call for packing, and the caller alone
guarantees over 5 worker-ms of active other work per call. At 100 ppm
expect every call to show over 35% active outside the blocks as a
fraction of its gap. At 1% expect over 10% on each layout mean but
no guarantee of 39%. The split of that guaranteed activity into
setup, profiling, destruction, queue bookkeeping and scanning remains
unresolved. Compare fractions as ratios of totals.
