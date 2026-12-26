# Can a different choice of finisher keep the data local?

26 December. Price U in the [initial list](PRICES.md) let a worker
prefer its own ready result, with a charge for lookup and freedom
lost. The [observations](RECYCLE.md) give actual ownership and
intervals in event order. A worker can be halfway through another
plan when its own finish falls due. That part of the handoff
cannot be removed simply by changing finisher identity while
keeping that plan.

Searches at `a60552acc` included `plan owner`, `finish owner`,
`same worker`, `local-finish-schedule`, `owner affinity`, `finish
affinity`, `stolen finish` and `carrier locality`. Compare the
[earlier null result](../local-finish-schedule/README.md)
and [records 263–264](../../../frontier/dead-ends.tsv). Early
length or omniscient scheduling changes when finishes can run.
Here there is **no change to those instants**. Neither stopped
teardown nor those earlier experiments are being reopened. This is
an offline limit for recorded orders. No implementation, VM clock
or new workstation proposal.

## Before testing intersections

* Check all 52 orders again with the full block, lifecycle, queue
  and source receipts. Keep all four transitions in their original
  order, with one fixed worker per plan. Every finish is indivisible.
  The reassigned finish must fit entirely between that worker's other
  jobs. Require each worker be used no earlier than its first recorded
  assignment. Only the worker of a finish changes, at both pickup
  and return. Never insert extra service capacity. No worker's
  local knowledge of the future is assumed. The optimum is allowed
  to use all of it.
* Price the same logical bytes as the [inventory](VOLUME.md).
  Maximize the sum of payload assigned to the original planner,
  not the number of jobs. Report separately how many transferred
  bytes occur when the original planner is already planning or
  writing at pickup, has no recorded job then, has any fixed plan
  clash during the finish, or could do the full finish without
  moving *any* other assignment. Classify an enclosing finish
  using the original trace, keep overlapping tests separate.
  Choosing only legal nonoverlapping moves in original idle
  intervals gives a constructive lower bound on the gain.
* For an upper bound let each planner retain the best set of its
  own compatible finishes, ignoring where the remaining jobs would
  go. Compare the two with the **exact coupled optimum**. Use a
  sweep or equivalent, check existence by constructing a complete
  assignment, recover the original order except worker IDs, and
  check all bounds and transfers. Require agreement with brute force
  over every small schedule in [the gate checks](volume/test_gates.py)
  and additional conflict cases. A resource limit should yield bounds
  and an unresolved optimum, never a rounded claim of optimality.
* Evaluate each input, width, layout and arm separately. Single worker
  has no opportunity. On the four ×4 request-ten calls, expect >50%
  of transferred payload to overlap a **plan** on the original worker,
  >80% to overlap *some* recorded job on it. Predict a positive optimal
  saving in bytes on each but <21.08 MB, and at least one case where
  independent upper and coupled optima differ. Expect the best gain
  <15% of the switched payload on all twelve multi-worker ×4 orders.
  Show held 256 and distinct, without predicting the same proportions.
* In the original sensitivity 34 GB/s means 34 MB per ms and the
  charge is 0.620 ms. Credit each additional byte kept to the fraction
  1, 1/4 or 0 of a completely exposed transfer, including the extreme
  where retaining it saves nothing. Price gross, subtract the charge,
  discount only positive gains as before. 17.34 MB wholly exposed
  would cover the original gross forecast of 0.510 ms. 21.08 MB
  would cover the debit alone. Expect a loss at one-quarter on
  all twelve orders. This exercise prices the **increment**, never
  all local work and never a measured change in bus traffic.
* If the optimistic fixed-order opportunity is small, keep U behind
  the three selected candidates. An unexpectedly large possibility
  would merit checking overlap of storage touched and actual owner
  history. Only a separate timed test could establish a gain.
