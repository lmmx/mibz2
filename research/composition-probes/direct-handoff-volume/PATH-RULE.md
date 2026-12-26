# Which transfers are forced even if planners can change?

26 December. The [fixed planners](LOCALITY.md) result constrains
a preference at finish pickup. Relax that strong assumption. Keep
the **order** of every plan issue, publication, finish pickup and
return, but allow every worker ID to change. This is a question
about individual possibilities in a fixed order. No changes to
admission, queue, decoder, job durations or API. No timing sample.

Searches at `a60552acc` include `worker coloring`, `interval coloring`,
`worker path`, `idle interval`, `worker handover`, `same thread`,
`owner handoff`, `movable finish`, `fixed order`, `forced transfer`
and `planner affinity`. Keep [the earlier stops](../../../frontier/dead-ends.tsv).
In particular the [early-length experiment](../local-finish-schedule/README.md)
changes the available order. That is outside this calculation.

## Rule fixed before making the path queries

1. Reuse all 52 [recorded orders](RECYCLE.md) and the same logical
   payload. Release each worker when its first recorded job starts.
   A worker may be idle at any point after release. Each plan or
   finish has exactly one worker for its entire interval. Also
   compute the more generous limit with everyone available at
   the start. Verify all order, width, release and receipt checks.
2. Regard a worker as tracing a path through the ordered transitions.
   A job edge connects start to end. Between successive transitions
   keep one idle edge for each available place without a job. With
   worker arrivals at releases this gives an integral flow. For each
   block test for a path from publication to pickup and for one that
   bypasses its finish. Report the bytes for which the same worker is
   impossible, optional or compulsory. Among the optional handoffs
   ask which have a path with no intervening job. Show this also for
   the observed local bytes. Count every position but never add
   scenarios as though their optima were jointly feasible.
3. Prove the equivalence in both directions. Independently enumerate
   every assignment of the small [gate fixtures](volume/test_gates.py)
   where feasible, including both arrival assumptions. Compare the
   exact sets of possible relations. Demonstrate full legal witness
   schedules for the largest observed movable and largest observed
   optional local block in each order where present. Check every
   original pair classification. The fixed-planner certified gain
   cannot exceed the volume of individually movable transfers. At
   one place there are only compulsory local finishes.
4. In all four request-ten ×4 orders, predict >25% of switched
   payload still has no path with the original releases, positive
   compulsory local mass and a movable volume at least 1.5 times
   the [fixed planner gain](volume/certificate.txt). Predict that
   fewer than half the movable bytes allow an empty path (no
   intervening job). At least 90% of immediately available local
   volume should be identifiable without waiting for any other
   worker's initial release. Test this as the ratio of all
   no-intervening-job bytes with original releases to the same
   quantity with everyone available at entry. Compare ×1, forced
   one and eight, public ten and twenty, held 256 and distinct.
   On the long prefix predict >50% of switched payload has no
   path in each order. No extrapolation of a failure to the i9.
5. The sum of individually movable switched bytes is a generous
   ceiling on the net improvement at fixed order. If below 21.08 MB
   it cannot meet the prior debit even at the assumed full transfer
   price. If much larger than the known feasible improvement it is
   worth tightening the simultaneous limit. No alteration of the
   hardware gate, transfer prices or chosen candidates.
