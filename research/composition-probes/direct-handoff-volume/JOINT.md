# Assign the planning and writing jobs together

26 December. [Questions and prices](JOINT-RULE.md) ·
[Full-path bound](CHAIN-RULE.md) · [Order and releases](PATH.md).
Fixed event sequences from the VM. Reassign worker identities, allow
every worker to do either job, keep every release and all queue
transitions. These are bounds on logical reuse. The decoder never
made these counterfactual choices.

## Immediate reuse

If planning has to be the last job on that worker before writing,
the best assignment keeps an additional **6.37–13.82 MB** of
logical input to the writer on that worker. The one-pair fallback
had 9.86–17.62 MB left. At the stated 34 MB/ms, even crediting the
entire gain once gives at most **0.407 ms**. The budget for the
simple U policy alone was 0.620 ms. This is an optimistic price
for a much more powerful scheduler. The fixed orders do not test
a policy which changes the order.

Wikidata ×4, request ten, decimal MB. “Room” counts all pairs that
could individually stay local without an intervening job, less the
observed local payload under this same condition. “Kept” is the
largest jointly possible total. Divide gain by room for the fraction
attainable together.

| Layout | Arm | Seen | Room | Kept | Gain | Fraction | Full / quarter exposure, ms |
|---|---|---:|---:|---:|---:|---:|---:|
| default | control | 41.424 | 17.621 | 55.246 | 13.822 | 78.4% | .407 / .102 |
| default | S | 48.338 | 14.468 | 59.725 | 11.387 | 78.7% | .335 / .084 |
| JCC32 | control | 52.521 | 9.856 | 58.894 | 6.373 | 64.7% | .187 / .047 |
| JCC32 | S | 40.073 | 17.577 | 52.364 | 12.291 | 69.9% | .362 / .090 |

All four immediate fractions met the half-room forecast. The
certified fixed-planner gain in [the earlier calculation](LOCALITY.md)
uses a different objective. The same plan can already be local under
that objective and count as **new** here by moving its intervening
job. No adding or subtracting these gains.

## Matching and prices

A worker arrival and every job completion offer one possible next
start. A gap in which everybody is busy breaks every idle link.
Connect each start to all previous supplies that could still be idle.
Pick a distinct predecessor for every start. Taking an earlier
predecessor cannot cause a conflict with a different job on its path
because both the start and end of every job stay in their original
positions. The assignment propagates all the way back to one real
worker release. Restore the worker IDs and replay the queue and
buffer returns before accepting any witness.

For immediate reuse give the edge from planning to writing the
corresponding reward. Each predecessor can pay only once, so
subtract a nonnegative price per predecessor from its edges,
maximize each start separately and add all prices once. This
certifies a schedule when the integer upper bound equals the
achieved value. The [verifier](volume/together.py) also supports
longer paths by summing positive potential drops for each pair.

The [enumerated orders](volume/test_together.py) and
[asymmetric examples](volume/test_joint_prices.py) check the
matching representation. The [whole-path verifier](volume/chain.py)
retains visited nodes only while their paired rewards remain
reachable. [Tests](volume/chain-test.txt) check the path bound
under 1,878 arbitrary price and edge restrictions and compare the
optima to enumeration of 497,571 labelings over 175 instances.

Status at 10:53 UTC. All 52 immediate maxima have witnesses and
integer certificates. The original delayed-reuse search was
discontinued locally on the 23-choice component of the first
eight-worker order. Its first potential bound was 6,126,068 bytes.
The whole-path calculation closed it at 4,329,258. Work on bounds
for the larger components and a combined proof archive continues.

### Two ends of the same path

On two of the larger pieces the single-direction representation
accounted for almost all the states. [Build a prefix and a
suffix](volume/meet.py) from a worker entry to a common sink. The
only useful exterior information besides the boundaries is the set
of endpoints with partners still possible in the open interval.
Add the price of each new job once. Give credit for a pair when
its **second** endpoint is selected, whichever direction that is.
The path can stop exactly when a direct edge joins the boundaries.

The [path enumeration](volume/meet-test.txt) agrees on every path,
predecessor and reward across 99,801 path checks and 1,878 graphs
including restricted choices. The same 175 asymmetric examples
also check the assignment maxima. With original job numbers
in [the column generator](volume/find_meet.py), switch to growing
the suffix once the left boundary is at least the pivot.

| Piece, counted from zero | Forward moves | Pivot | Two-ended arcs including stops | Two-ended states |
|---|---:|---:|---:|---:|
| default control ×4, request 10, piece 11 | 38,288,941 | 1508 | 1,189,113 | 77,365 |
| JCC32 control ×4, request 20, piece 2 | 4,953,755 | 0 | 119,041 | 3,088 |

Both beat the forecast of 90% fewer transitions even including
stops only on the right. Not every pivot works this well. The first
piece exceeded 3,828,894 transitions when starting in reverse or
switching at 1488 or 1476.

In a branch, an extra signed price on a pair is valid if we know
whether the pair pays in that branch. Subtract it whenever the pair
pays in a candidate path. Add it back once if the branch requires
payment, zero times otherwise. No assumption about the sign of
the resulting reward. The [price tests](volume/chain-test.txt)
check 5,634 orientation choices and 1,878 fee choices with signed
prices. Upper verification takes only the price lists, branch
splits and pivot. Every maximum still needs its own legal witness.
