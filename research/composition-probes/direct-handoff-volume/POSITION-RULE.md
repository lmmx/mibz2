# Which plans held the front?

26 December. The [state counts](GATE.md) are known, including the
split between missing Programs and other routes. This follow-up
uses the same 52 complete orders at the same predicate, with no
elapsed weight, candidate, input-based scheduling or position data
provided to the decoder.

Searches at `a60552acc` include `large fallback`, `non-program`,
`late plans`, `slow plans`, `straggler`, `balanced blocks`,
`worst plan`, `head-of-line`, `length skew`, `heavy blocks` and
`forced fallback`. See the [earlier questions on ordering](../../../docs/journal/2026-11-24-algorithm-level/leads/queueing-discipline.md)
and the [fixed-price replay](DISPATCH.md). An uneventful price
replay and gates in actual orders can coexist. Test what changed
without repricing either input on the small machine.

## Before indexing the missing fronts

Use only **early** intervals with a vacant previously used worker.
For D places, W = 4D and N blocks, only i < N−W can be the missing
plan of such an interval. Validate every match against the previous
phase counts, source, order hashes and recorded block data. Show
the counts for all widths, arms and inputs. No assumption of
independence between repetitions, layouts or orders.

1. Split the known 38 non-Program gates on the long prefix and 11
   on held 256 at a `pre` length of 4,096. Expect ≥90% each to
   involve the larger cases. Expect at least three distinct such
   positions to recur on more than one of the four full-prefix
   traces. Report the intersection with the held prefix positions.
2. Verify the four repeated copies and align their indices *only*
   in the retrospective reader. Expect the 233 ×4 gates to involve
   at least 40 and at most 165 different one-copy positions. A few
   fixed expensive plans and the last block alone would be
   inadequate if this holds. Report the largest repetition and
   top ten shares. Include the confirmation rate on the 28
   sole-planner events, without counting them as new gates.
3. Use [the existing one-copy plan and finish prices](dispatch.py)
   for ×4 and ×1 only. Within eligible Programs of each order,
   rank by decreasing (a) plan price and (b) plan price divided by
   the sum of the next W−1 plan prices. Ties use increasing block
   number. Take the top ceiling quarter of each list. Ignore actual
   observations when choosing the lists. Expect (a) to cover
   >35% of the 233 and (b) to cover more than (a). Report both
   on the one-copy checks and the sole-planner subset. No predictor
   is a scheduler or a future speed measurement.
4. Test whether ordinary prices could produce the observed order.
   If v places are without jobs immediately before publication i,
   at least W−D+v later plans have both started and published
   during i. Check this on every early gate. Within each ×4 gate
   collect every plan or finish strictly enclosed by plan i and
   find the greatest total historical price of a **disjoint chain**
   ordered from return/publication to the next assignment.
   Include all qualifying earlier finishes as well as later plans.
   An interval overlapping i at either edge contributes zero. Verify
   against an independent quadratic recurrence and every individual
   worker's chain. Compare the result with the price of plan i.
   Under identical price-to-residence ratios this quotient cannot
   exceed 1. If ratios vary from c to kc for any c > 0, it cannot
   exceed k. These are necessary conditions. A value under k does
   not show that such a schedule exists.
5. At the original prices predict >90% of the 233 have a chain
   ratio >1 and ≥50% a ratio >2. Predict a higher median on
   sole-planner gates. Stress all four previously defined price
   variants. Expect >75% at ratio >1 under each. If any closure
   fails, withhold the associated inference. No projection of
   clock, contention, scheduler rate or stalling probability to
   the workstation from these order constraints.
