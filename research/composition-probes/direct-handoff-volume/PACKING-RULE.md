# Can shrinking the planning work change the uncovered part?

26 December. Extend [the dispatch replay](DISPATCH.md) with the
matched [per-call counts](INDIVIDUAL-RULE.md), conditional on
complete validation. The high-overlap synthetic group has
published two small individual increases in instructions, none
in the charged score. It contributes **no** work or prices here.
Search terms included `last plan`, `service time`, `queue replay`,
`critical path`, `repacking`, `service demand` and `tail amplification`.
No scheduling, window or fallback intervention.

## Budget

The published S forecast on ×4 at ten is 1.107 ms off the starting
time, rounded as in [the price table](prices.txt). Suppose one could
actually remove that much *in the mean work per place*. What else
would moving the completions do to empty capacity? This is a test
of placement **within the queue** at the same total worker saving.
It does not turn a cost model into a wall forecast or revise the
hardware rule. In particular, the 16.41% discount already used for
the first price cannot also be claimed as scheduling loss.

* On one 431-block copy, allocate **2,767,500 worker-ns** over the
  232 rank wires in proportion to their signed control minus S
  change in Ir or U for either layout. Include increases, if any.
  Use exact fractions and largest remainder with source position
  breaking ties. An equal saving per wire is the null allocation.
  Require a positive sum and strictly positive resulting plans.
  Repeat the same vector on each of the four copies. Preserve
  every finish, all the small blocks and the four full blocks
  without rank wiring. No production choice uses these numbers.
* Repeat the [five service assumptions](QUEUE-RULE.md) at one,
  eight and ten direct places on ×1 and ×4. Twenty requested is
  the same as ten here. At one and eight public dispatch normally
  would **not** use the direct route. Report the modeled change
  in wall and in the three empty-capacity components, with sign.
  Verify the exact identity for **each** replay. Work saving
  per place plus reduction in empty capacity per place equals
  wall saving. At one the work saving must be exact.
* Pair all five saving allocations on the same 64 ×4 jitters
  at ten from the previous replay, applying the fixed saving after
  the jitter. Use the two U allocations separately on the earlier
  2 and 5 ms plan pulses at **every** one of 932 positions. Add
  the same single pulse before and after the change. Preserve
  runs in which order changes worsen timing. Verify all old baseline
  outputs against the earlier replay or exact published summaries.

## Predictions

Use actual observed integer ns for decisions. At ×4 ten with
unmodified historical prices, expect each saving within 0.30 ms of
1.107 ms, with no early vacancy. Expect every shape and allocation
at ×4 ten to improve, but at least one to differ by over 0.20 ms
from the work amount. On ×1 expect at least one loss at eight or
ten across the five shapes and allocations. No claim on which.
The exposures differ on ×1, where the work saving at ten is only
0.27675 ms.

On each paired ×4 jitter distribution expect median within
0.10 ms of the cost amount, no wall regression and a fifth-to-
ninety-fifth percentile spread above 0.40 ms. For each paired
pulse distribution expect positive median within 0.30 ms of the
work saving, at least one observation displaced by 0.30 ms or
more in either direction, and a positive saving at the last
full plan. Use nearest ranks for percentiles and the usual midpoint
for even medians. Retain all failures. If a result fails a hard
identity, scope it as invalid until reconciled.
