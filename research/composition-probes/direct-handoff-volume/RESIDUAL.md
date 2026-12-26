# Most of the extra system charge follows the destination

The 0.5.35 i9 decoder spent more system CPU than the
[paced writer](PACED.md) predicted from the number of faults.
In the [earlier reuse study](LIFETIME.md), **80–97% of this excess
on ×4 disappeared with destination reuse**. Above the same reference,
extra user CPU on warm output offset **42–73%** of the reduction.
This leaves **1.67–3.07 ms** of the measured wall contrast beyond
the paced control price. There is no independent 4.9 ms credit to
add on top of a page saving.

[Rule](RESIDUAL-RULE.md) at `5e651edaf` · [Code](residual.py) ·
[Signed results](residual.txt). Reproduce with
`python3 -B "$P/residual.py" | diff -u "$P/residual.txt" -`.
The reader rechecks both archives and the two published scores.

## Process usage across the same boundary

For each repetition, take fresh less populated on the copy control,
with page preparation and free outside the interval. Charge K system
CPU, U user CPU and H = W T − K − U. Subtract the timed spin sum S
from U in this control only. H includes clock errors and the
controller's time affects both CPU readings. S is elapsed and can
include preemption. Each entry is the difference of means divided
by the difference in mean minor faults, in µs/fault. Use all
seven time-only calls. The mapping here is shared.

| Workers | Pace ns/page | k | u | h | Total |
|---|---:|---:|---:|---:|---:|
| 1 | 4,500 | 0.757 | −0.140 | −0.000 | 0.617 |
| 8 | 4,500 | 0.846 | −0.186 | −0.011 | 0.649 |
| 10 | 4,500 | 0.908 | −0.275 | −0.018 | 0.615 |
| 10 | 0 | 1.338 | −2.195 | −0.078 | −0.935 |

At ten with pacing, 0.907650 µs times 218,254.4 average faults
in the seven real decoder calls predicts 198.10 worker-ms of
system time. Measured mean K was 243.40. Call this difference
**45.30 worker-ms** residual K. The older
[counter calculation](../../../docs/journal/2026-12-23-contended-first-touch.md)
got about 49 worker-ms using kernel cycles and clock rates from
different calls. This analysis uses only process usage. At the
extreme individual paced prices, 0.8415 and 0.9705, the mean
residual moves to 59.74 and 31.59 worker-ms. Choice of control
matters. The unpaced shared rate would exceed the decoder's
system cost per fault.

## What happens when the decoder keeps a destination

These are independent archived calls of the staged decoder. Compare
fresh less kept, with other resources either made fresh (0 − B)
or retained together (SW − BSW). Take the mean of laps 2–6
within each process before matching rounds, 12 default and 8 JCC32.
At the fixed reference, remove k, u and h times each arm's
fault count. The three residual **differences** then sum to ten
times the wall difference above the reference. K, U and H columns
are worker-ms. Brackets are descriptive paired 95% t intervals
holding the reference fixed. Share uses the mean residual of the
fresh arm as denominator.

| ×4 | Residual K fresh → kept | Δ residual K [interval] | Share | Δ residual U | Δ residual H | Wall above reference (ms) |
|---|---:|---:|---:|---:|---:|---:|
| Default 0 − B | 55.54 → 9.76 | 45.78 [40.66, 50.89] | 82% | −33.42 | 4.31 | 1.67 |
| JCC32 0 − B | 54.63 → 10.94 | 43.69 [37.15, 50.24] | 80% | −24.17 | 0.89 | 2.04 |
| Default SW − BSW | 47.03 → 1.67 | 45.36 [39.06, 51.65] | 96% | −19.20 | 4.26 | 3.04 |
| JCC32 SW − BSW | 49.19 → 1.46 | 47.73 [41.79, 53.67] | 97% | −21.42 | 4.43 | 3.07 |

For example, default 0 − B saved 231.13 worker-ms of K, cost
89.67 of U and reduced H by 0.73. Together that is 14.22 ms.
The reference predicts 12.55 ms for 204,210 fewer faults. Their
difference is the first row's 1.67 ms. Even at the highest of
the seven primary k readings, the four ×4 residual K differences
are positive by 30.82–34.86 worker-ms. Their break-even prices
are 1.121–1.141 µs/fault.

The held 1,200-block file showed a 53.01–58.98 worker-ms change
in residual K, 78–96% of the starting excess. The sign and
majority transferred. The user offset was just 26% in default
0 − B. The remaining 2.95–4.61 ms exceeded the ×4 forecast in
three of four cells if applied there. No threshold was fitted
or imposed on that quantity for the second file.

## Negative control

The **first** calls all get fresh pages. On them the eight mean
residual K contrasts were between −5.12 and +7.17 worker-ms,
all with intervals spanning zero. Subtracting these first contrasts
from repeat contrasts gives 36.52–50.43 worker-ms on ×4 and
53.35–61.77 on the distinct prefix. Each conditional paired
interval is positive. All predeclared checks held.

This is consistent with a larger per-fault cost during real decode
or with other work that changes when pages are reused. It cannot
separate those explanations. The armed comparisons also change
allocation, shrink, physical traffic and the state left by prior
calls. They preserve the full charge for decoding in both arms.
No control is an intervention on a public fresh-vector call.
The original stop on page requests remains.
