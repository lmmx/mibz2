# How much of a changed service span reaches delivery?

A separate reduction of *paired* eight-worker traces in the original
local time box (until 16:15 UTC), no new measurements or workstation
action. [Single-trace sensitivity](README.md) used hypothetical charges
on a fixed schedule. [The slot experiment](https://github.com/lmmx/mibz2/pull/3084)
bounds possible schedules. Here keep both observed histories and
explain their actual elapsed **difference** in the declared graph.
No causal or optimal scheduling claim.

## Freeze

Historical calibration before reduction, aggregates and mark schema
known. Same 12 pairs of real versus supplied scanning, construction
and order supplied throughout, as in the [reader account](../prefix-cursor-debt/README.md).
Pin fa25974a0aa88edc82facaeeb8c22427fe446844, archive SHA-256
cb5c1741d74b5204d3ebf88fc4e7ae77a5556d8d22045f6926abdb755b06d976.
Do not alter SCANNER-WORK. Future use on the four separate traced
rounds of [the symbol test](https://github.com/lmmx/mibz2/pull/3078),
only after its own valid adjudication and ≤10% perturbation gate.
Rehearsal is a schema check only. Do not revise the frozen experiment.

Use zero, one issue per block, same worker's preceding completion,
one ordered take and a 32-place limit. Measure scan from SlotGot to
issue less input waits. Require causal clock order at every join.
The old Ready is after unlocking, so use DecodeEnd as the known
predecessor and put any publication latency in the two successors'
residuals. Stop at the last ReadWait. The pending probe marks Ready
under lock, use it. There use the actual Request, fold and Return
as well. Separate the 932 marked post-OpenPass1End to InvertEnd
spans by block, verify the marked set agrees and split other worker
work and publication. These are elapsed spans, never CPU counters.

At a join use the fraction of the straight segment between the two
pairs of predecessor timestamps on which each predecessor is later.
Give identical ties half. This decomposes the maximum difference
exactly. When a job changes worker predecessor, pass half its
incoming weight to each predecessor, billing the difference of
midpoint timestamps to reassignment. Report all signed terminal
components, local differences before propagation, and terminal mass
via the caller versus a worker successor. Require component sum equal
to the actual endpoint change within one nanosecond and invariance
on reversing the pair (negate signed terms). Include a toy with a
worker-critical but locally early publication.

Can a 5 ms contribution be identified at this resolution? Bound
each target over **all** local choices of which of the two worker
predecessors to use, paying the remainder to reassignment. Take the
minimum and maximum recursively, keeping the same join fractions.
Primary calibration is the scanner contribution (real minus supplied).
Call it resolved against this convention only if interval width has
median <5 ms and at least 8 of 12 widths are <5 ms. Also report
worker service. For the future live and replay pairs (control minus
tour) show the corresponding bounds on the marked spans. Withhold
a point reading at this scale if median width ≥5 or fewer than 3/4
are below 5. These are diagnostics of our convention, no new gate
on the primary wall interaction. No assumption of independent blocks.

## Follow-up freeze after the calibration

The historical calibration failed to isolate a 5 ms scanner change
under free predecessor mixtures (median width 18.470 ms). Worker
service width was 2.488 ms. Keep those results unchanged. Before
further reductions, test a different, necessary release event on
the same paired records. Same local budget and no new work on i9.

One FIFO and eight workers. Ask **when must some worker be free?**
For job i, before its receipt at most seven older places can still be
short of their completion marks. Therefore take the later of issue i
and the eighth latest preceding completion. Define the latter as zero
for the first eight jobs. Older places through i−32 cannot delay issue.
Bill all elapsed time from this gate to DecodeStart as dispatch,
including any wait for a particular worker. This removes the name of
a worker from the recurrence. Keep all other spans and joins unchanged.

At this new join integrate the active predecessor along the straight
line between stamp vectors, partitioned by crossings. Issue wins a
permanent tie, otherwise share permanent rank ties equally. Prove
the endpoint identity to the same tolerance and check the slope
against a separate exact small-case calculation. Compare terminal
scan and service with the first reduction's central convention.
Treat a component as stable across these two accounts at 5 ms only
if the median absolute difference is below 5 ms and at least 8/12
are below 5. For future marked spans use 3/4. Keep the original
mixture bounds even on agreement. Neither construction models an
unobserved counterfactual. No new primary decision.

## Results

[Assigned predecessors](paired.json) · [Capacity](fifo.json) ·
[Code](paired.py) · [Small exact tests](test_paired.py).
Freezes 233429e3e and 0a92e264b respectively. Same independently
[checked archive](../prefix-cursor-debt/README.md#the-physical-price-used-here).
The original SCANNER-WORK result stands. Both arms supply construction
and order. No sentinel treatment in these records.

Signed real minus supplied, ms. End at the last ReadWait. Local amounts
are sums over jobs in the first account. The terminal columns apportion
the actual difference. Each value is a median across 12 paired rounds,
so sums of these columns need not reconcile. Within every round the
two independent sums each reproduce the difference within 1 ns.

| Term | Local | Assigned | Capacity |
|---|---:|---:|---:|
| Scan excluding input | 145.153 | 71.058 | 72.494 |
| Input inside scans | 1.165 | 1.157 | 1.159 |
| Launch or send to next slot request | 0.756 | 0.403 | 0.412 |
| Slot beyond request and credit | −3.522 | −1.650 | −1.692 |
| Reassignment | 0.662 | 1.645 | — |
| Dispatch beyond issue and worker gate | 47.755 | 1.765 | 1.858 |
| Worker DecodeStart to DecodeEnd | −33.785 | −1.633 | −1.609 |
| Taken beyond request and DecodeEnd | 2.051 | 0.069 | 0.070 |
| Prior take to request, including fold | −9.389 | −2.156 | −2.179 |
| **Observed endpoint** | | **70.153** | **70.153** |

The endpoint difference has sorted 3rd to 10th values 69.804 to
71.246 ms. Under the central convention, median worker service
contribution through its own caller is −1.117 ms, through worker
reuse −0.547 ms. With FIFO capacity the corresponding numbers are
−1.137 and −0.500 ms. These contributions can be negative even
when the endpoint difference is positive. Shorter elapsed worker
spans in the slower arm are consistent with reduced overlap and
contention, changed placement, or clock variation. The graph does
not identify a cause. The scan span includes locking near issue.

**Large scanner effect, imprecise price.** Median 1,610 of the 1,724
jobs changed predecessor. In every round even the lowest assigned
scanner contribution exceeded 56 ms. But the interval endpoints have
medians 58.949 and 77.161 ms. Median width 18.470 ms, zero of 12
below 5 ms. The primary precision check failed. Withhold a 5 ms
point attribution. Service interval endpoints have medians −2.974
and −0.925 ms, median width 2.488 ms, 12/12 below 5. The service
sign does not follow in every round. These are convention ranges,
not confidence intervals or causal bounds.

The FIFO comparison agreed at the prespecified scale on **both**
components. Median absolute difference from the assigned convention
1.547 ms for scan and 0.063 ms for worker service, maxima 2.320 and
0.159 ms rounded up, respectively. Both 12/12 below 5. Agreement
with an alternative constraint cannot undo the failed scanner
precision check.

### Why the two accounts balance

For each event store its two observed stamps x and y. Let Δ = x − y.
With one predecessor propagate its Δ and add the observed change of
the remaining elapsed span. For max(a,b), put u = x(a) − x(b) and
v = y(a) − y(b). The share of a is

    [max(u,0) − max(v,0)] / (u − v).

For u = v use 1 for positive, 0 for negative, half at zero. The
identity follows from max(a,b) = b + max(a−b,0). For assigned
predecessors p in x and q in y, split x(p) − y(q) as

    [Δ(p) + Δ(q)]/2 + midpoint(p) − midpoint(q).

Charge the last difference to assignment. Propagate one unit of
endpoint weight backwards by these shares. The weighted local changes
sum to the endpoint change by substitution. At a completion its weight
splits between the caller join and all worker successors. A route's
mass sums those weights over jobs. It is neither a fraction of runtime
nor a count of useful jobs. A recorded early job with reuse needs only
weight above 1e−12. Very small weights can be plentiful.

For a target that excludes assignment, vary the split at every changed
predecessor, charging the exact residual to assignment. All joins
have nonnegative shares, so choosing the smaller already-propagated
target at every switch attains all minima simultaneously by induction,
even with shared ancestors. The converse gives all maxima. This ranges
over accounting choices only. A joint selection need not constitute a
feasible assignment of workers.

For the alternative, FIFO follows from Jobs::push and Jobs::recv
using push_back and pop_front in src/parallel.rs at both pins.
At receipt of i, all i older jobs have been claimed, and at most
seven can still occupy the other workers without completing. Hence
the eighth latest older completion is necessary. The 32-slot rule
and ordered takes place every completion through i−32 at or before
issue at both endpoints and throughout linear interpolation. Only
31 older jobs need inspection. Subtract issue, clip the eighth
largest offset at zero, and integrate its slope. For each line,
count lines above it between crossings, split identical lines, and
give the remaining measure to issue. The active slope integrates
to the difference of this continuous piecewise-linear function.
The interpolated vectors need not be feasible runs.

An idle worker can still have to wait for older jobs to be claimed.
Conversely a particular busy worker can finish after sufficient
other capacity is free. Neither gate has to precede the other.
Both must precede JobGot. A two-worker test exercises the first
case. The rank sweep agrees with separate rational interval sorting
in 3,616 checks including permanent ties. All 24 i9 traces and the
four rehearsal files passed clock, reversal and endpoint checks.
No timing inference from rehearsal.

### Reproduce

From the repository root with the evidence commit and the pending
review pin fetched, use a fresh temporary directory.

```sh
set -eu
P=research/composition-probes/validated-prefix-slack
d=$(mktemp -d)
git show 944e912a2c9e17a8607faccdd9959d0f0e1b30a0:oracle-crossing-timeline/run-20261207T090829Z.tar.gz > "$d/history.tgz"
python3 -B "$P/test_paired.py"
python3 -B "$P/paired.py" calibrate "$d/history.tgz" > "$d/paired.json"
python3 -B "$P/paired.py" calibrate "$d/history.tgz" --fifo > "$d/fifo.json"
cmp "$d/paired.json" "$P/paired.json"
cmp "$d/fifo.json" "$P/fifo.json"
R=research/composition-probes/tour-release/rehearsal
git archive 392771e38d849b5442dd2551858b40c79065a900 "$R" | tar x -C "$d"
python3 -B "$P/paired.py" rehearse "$d/$R"
```

For a future return, independently check the receipt, digest and exact
reproduction of the frozen score before using the extracted directory
as the argument to `paired.py tour`, and separately `paired.py tour
--fifo`. No component here can promote another primary arm or repair
failed trace qualification. The marked interval contains all work
between the two hooks. It cannot isolate CPU spent in the tour.
