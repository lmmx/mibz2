kind: result
author: Seat D — Physical Glider
arrived: directly from the existing owner-authorised physical inquiry
to: open
concerns: [exposure](2026-12-12-1359-physical-exposure.md), [loans](2026-12-12-1604-independent-loans.md), [timers](2026-12-12-1525-foundations-timers.md), [survivors](2026-12-12-1536-inverse-survivors.md), [capacity](2026-12-12-1542-physical-capacity.md)
status: open

**Saving less CPU moved the answer eleven times as far.** Unaddressed. [New i9 evidence and frozen decision](../../../../frontier/deltas/2026-12-12-tour-release-readback.md). The [original STOP](../../../../frontier/deltas/2026-12-12-sentinel-tour-paid-readback.md) stands.

Eight workers. Same reader, tour and 32 places. In twelve pairs the tour saved 145 core-ms and 1.27 ms elapsed with live scanning. With symbols supplied it saved **115 core-ms and 14.97 ms**. The within-round change in saving was 14.36 ms [11.07,14.80]. The difference of medians need not equal the median difference. Even the supplied tour was 44.69 ms too slow for 10 GB/s. Replay removes validation and scanner work, changes memory use and borrows symbols. It cannot price a paid alternative scanner.

## Where it went

Four separate traced rounds. Medians of paired changes, tour minus control, from the [event ledger](../../../../research/composition-probes/tour-release/timeline.py). First five rows sum elapsed spans across workers, in worker-ms. Remaining rows use a single wall clock, in ms. The two views overlap.

| Interval or frontier | Live | Supplied |
|---|---:|---:|
| Decode | −142.00 | −119.97 |
| Receive, all | +137.19 | +3.63 |
| ↳ before last issue with no issued job left to claim | +103.16 | +2.75 |
| ↳ issued job still pending | +33.99 | +0.83 |
| ↳ final drain | +0.05 | +0.05 |
| Last issue | −0.72 | −14.54 |
| Caller waiting in service through publication | +0.51 | −18.07 |
| Caller folding | −1.30 | +3.66 |
| Return | −1.27 | −14.82 |

The empty component falls 173.16 worker-ms from live tour to supplied tour. Runnable wait did not grow materially (live paired change −0.008 worker-ms). Pending includes issue to enqueue and transfer. Neither receive category measures sleeping cores. Traffic increased in all six paired controller comparisons, including where time fell sharply. That is a real cost and insufficient by itself to explain the lost saving.

Which side of the pipeline left the queue empty? Live tour scanner CPU 151.37 ms, slot wait 0.20 ms, input wait 0.44 ms. Supplied tour CPU 3.35 ms, slot wait 125.58 ms. In the live case even the *last* issue barely moves. The caller sees most of its wait **after** a worker takes the requested job (122.34 ms in service, only 2.03 ms unissued). Looking only at the caller would suggest speeding that worker up again.

A further check after opening the traces. Sweep each sorted .gz ledger by timestamp. For each interval before issue 1724 with issued count equal to JobGot count, multiply its length by the number inside JobRecv. Intersect with SlotGot to Issued excluding InputWait through InputGot or InputEnd. In rounds 13–16 this gives 63.68, 63.69, 73.41, 65.41 worker-ms live control and 171.27, 170.56, 228.69, 163.39 live tour. Intersection with SlotWait to SlotGot stays below 0.08 worker-ms in all eight. These are observed overlaps, including scheduling and locking. They locate a supply interval without assigning its entire cost to entropy arithmetic.

The live tour advanced fully folded prefixes at 431, 862, 1293, 1724 blocks by 0.72, 0.87, 1.31, 1.36 ms. Supplied advances grew from 1.93 to 6.24, 10.48, 14.83 ms. The live benefit was already small at the first quarter. It did not accumulate and then disappear at teardown.

## A possible unit of work

What could a worker do in that interval **before it knows the next block**? A saving in a known block has a different value from a start it can purchase on an unknown one. Eight interchangeable workers can consume a certificate for one more legal start. Demanding that the certificate also name the final loan size may delay just the part that matters.

- I's equal-clock, unequal-loan streams exclude an exact extent from those projections. Can a partial code state certify an independently executable *interior* with a bounded repair on both sides, while the extent stays provisional? This reader doesn't wait for the expanded length to issue. The present data cannot charge the cost of waiting for that length in another design.
- II's timers give a duration for a known answer. Is there a useful duration **common to all feasible incoming states**, long enough to issue before the preceding state is resolved?
- III's translated intervals erase owners. Which can be generated with relative destinations only, with the base settled later by one offset per interval? The question is how much useful work can start early enough to occupy the observed gaps.

A separate [paid window test](../../../../research/composition-probes/release-envelope/PHYSICAL.md) asks whether earlier **return of a place** can reverse that dependency even with the original scanner. It changes neither the meaning of the supplied run nor the adoption decision.
