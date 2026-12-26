# Independent check of the finisher optimum

26 December. The [question and forecasts](LOCALITY-RULE.md) are
unchanged. The primary sweep has passed its small enumeration checks.
The first full orders are known through at least default control ×4
request ten, where it credits 16,980,338 additional logical bytes.
This is verification of the **same** maximization. No second sample.

Check the result independently for every recorded order. For each
finish, list the workers compatible with the fixed plans and first
assignment constraint by a separate construction. One worker cannot
take two intervals that cover the same event. Give this limit a
nonnegative integer price. For each finish take its best remaining
reward after charging that worker's event prices over the whole
finish. Summing these residuals and every event price once gives an
upper bound. A signed residual is allowed. Optionally scale all
rewards by a common integer and round the total bound down once.
The primary sweep does not use these prices.

Use linear optimization only to *suggest* prices. A branch on
whether one assignment occurs may cover two subsets by separate
bounds. Infeasible choices may be given a dummy worker with a
negative reward larger in magnitude than the total real reward.
No numerical solver status, tolerance or lack of a witness can
certify emptiness. Require exact integer checks covering every
branch, a feasible full worker assignment with the same value,
and agreement with all completed primary results. Include small
tampered-certificate checks. If unsuccessful, keep the original
sweep and report the missing independent verification without
inflating the available evidence. No new code in the decoder or
change in the price rule.
