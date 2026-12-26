# Can the individual worker paths coexist?

26 December. [One-pair bounds](PATH.md) and [fixed planner
optima](LOCALITY.md) give bounds far apart. The latter may keep
7.90–16.98 MB more local on the four ×4 orders at ten. Individually
movable switched jobs name 34.65–76.79 MB. The stronger question
is whether an assignment **of every job at once** can do materially
better, or whether keeping one handoff local displaces another.
This is a paper limit. No new scheduling intervention, proposal to
change the recorded order, clock or workstation data.

Searches at `a60552acc` include `worker assignment`, `same-worker`,
`chain cover`, `path cover`, `matching bound`, `path packing`,
`compulsory handoff`, `ordered jobs`, `worker continuity`,
`finish priority`, `idle capacity` and `scheduled reuse`.
Keep the earlier negatives in [the first review](LOCALITY-RULE.md).

## Frozen calculation

1. All 52 orders, original releases, same four boundaries per block,
   same workers available and one place per indivisible job. Every
   job can choose a worker. Independently maximize (A) payload on
   the same worker and (B) payload on the same worker with **no
   intervening job on that worker**. For each compare to its own
   original count. An assignment maximizing B may sacrifice A or
   vice versa. Do not add gains. No shared-cache interpretation
   beyond the logical opportunity.
2. Choose a predecessor for each job. It can follow a worker arrival
   or the end of a different job if the intervening idle capacity
   permits. Each predecessor can be used at most once. A complete
   matching of starts gives disjoint worker paths in order. B rewards
   the direct match from the plan to its finish. A also rewards any
   chain of intervening matches that connects those two jobs. Test
   this representation against exhaustive small orders. Keep the
   original bitstream and the order facts outside the solver.
3. Require a complete legal assignment as a lower bound and a
   separately checked **integer upper bound**. One approach for A
   assigns a potential of V to a plan and zero to its finish for a
   reward V. A connecting path must sum to V in potential drops.
   Count only positive drops over all possible connecting edges,
   charge edges to their chosen predecessors, then apply the
   ordinary matching price bound. Give each path its own potentials.
   Assignment branches may split the proof. No reliance on floating
   point tolerances, a numerical solver status or unproved
   infeasibility. If bounds do not meet, report the interval.
4. Compare both values with the one-pair bounds and A with the
   certified fixed-plan optimum on every input, including the one
   worker identity. Require every witness to preserve worker release,
   event types, block numbers, single occupancy and legal transitions.
   Buffer capacities could change with new planners. No assumption
   they would realize the same order in a running decoder.
5. On the four ×4 request-ten cases, predict the A increment is at
   least 1.25 times the fixed-planner increment but below 80% of
   the sum of individually movable switched bytes, with at least
   two over 21.08 MB. Expect B to capture at least half of its
   individually possible increment (all no-intervening-job stock
   less observed immediate locals) and to give less incremental
   stock than A. B cannot reach 21.08 MB by the preceding bound.
   Predict <25% of the move-by-move A allowance survives on each
   long-prefix order. A missed fraction remains a miss.
6. Retain 34 MB per ms, full and quarter exposure, and the original
   U debit of 0.620 ms for sensitivity at ten. Predict every ×4
   request-ten optimum remains below the debit at one-quarter
   exposure. More freedom than U might have much higher cost. No
   claim that every logical byte kept saves even one transfer.
   Report partial and full exposure separately. Do not change any
   hardware verdict, existing stop or the first three builds.
