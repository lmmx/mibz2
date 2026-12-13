# How long can one undispatched worker spend on an upcoming piece?

Secondary question frozen after the [issue totals](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md)
and local spelling check, before opening the distribution of individual
gaps. Historical reanalysis only. No review or adoption verdict.

Use the four LT traces and LC controls from [this exact return](../../../frontier/deltas/2026-12-12-tour-release-readback.md).
For each worker intersect JobRecv through JobGot with zero pending,
before final issue, inside the scanner's SlotGot to Issued interval.
Exclude scanner input waits. Keep each maximal contiguous intersection,
tag it by next block, split on entering input wait, losing an empty queue
or leaving either span. Check the aggregate against the earlier sweep.
No worker reuse after a dispatch. Do not join fragments across a break.

In one accounting let the upcoming work be available immediately at
SlotGot. In another, give it the **last half** of that interval in
wall time. A clock fraction is neither an entropy fraction nor evidence
that the piece is discoverable then. For each surviving duration d use
q floor(d/q) as the time available in whole uninterrupted quanta of q.
Use 2, 8, 32, 64, 128 and 256 microseconds. Count just the 233 changed
blocks per copy separately. Also compare each uncut d with the actual
DecodeStart to DecodeEnd duration of its own forthcoming block. At
most one such whole job can be charged per block.

The discrimination: can at least 50 worker-ms fit as 32 µs pieces
on changed blocks **after halfway**, in every LT trace? This is the
same material scale as the earlier-release trigger. Below that in
all four, reject this opportunity at that grain. Mixed, call unstable.
If even the immediate version misses, report that. If late pieces can
fit but whole forthcoming jobs cannot cover 50 worker-ms in any pair,
prefer looking for independently startable interiors at that scale to
releasing another entire block into the old schedule. Keep all cells.
No extrapolation to an altered schedule, conversion to elapsed gain,
or assumption of actual CPU availability. Floor packing is an ideal
count inside observed receives. Wakeups, contention, preemption and
any effect on the scanner are unpriced.
