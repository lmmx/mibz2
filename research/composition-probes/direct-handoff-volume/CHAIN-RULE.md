# Price complete paths in the joint check

26 December. Supplement to [the unchanged matching question and
forecasts](JOINT-RULE.md). The immediate-reuse problem is a matching
with rewards on its edges. For the other objective the first
potential method was loose. In particular, on default control ×1
at eight, the largest component spans 23 nontrivial starts, 331
possible predecessor edges and 29 rewards. Its first upper estimate
was 6,126,068 bytes against a feasible 2,115,587 in that component.
The numerical suggestion gives fractional choices. Splitting a
single predecessor edge at a time proved expensive. No success
criterion or orders changed.

Use a second way to upper-bound A only. Contract every start with one
possible predecessor, retaining its worker identity. Within each
remaining choice component each entry can head one path, possibly
empty. Every other node must occur on exactly one path. For an
arbitrary signed integer price on each such node, add the node
prices once, then for each entry add the greatest net reward along
**one whole path** after subtracting those prices. Any joint
schedule is covered, since summing the subtractions removes each
price exactly once. Use a fixed integer scale on rewards and floor
the final bound just once per component. No assumption of integrality
of the relaxed optimum.

Generate prices by optimizing the bound or an equivalent linear
program. Verify the maximum for every entry in integer arithmetic.
It suffices to retain previous sources whose reward endpoints can
still be reached from the current node. Intervals outside a path
cannot earn its rewards. Check the representation and both optimum
bounds against the same small assignments. Require a legal assignment
and a matching bound, or state the interval. A split on a start's
predecessor is still legal. Retain failures of the first approach
and use the unmodified full-order verifier and comparison prices.

## Search refinements

Leave the objective and comparisons unchanged. For a pair (a,b)
split assignments according to whether a is on the path reaching b.
On each side, discard path extensions arriving at b with the wrong
answer. Every covering assignment is in one child. This closed a
component with a fractional maximum of 4,901,345.5 at a verified
4,772,982 bytes in five leaves. The first attempt branching only
on immediate predecessor decisions was discontinued on that
component. Check the filtered bound against explicit paths, using
integer arithmetic as before.

Two groups have 4,953,755 and 38,288,941 reachable transitions
even after forgetting old starts. To price them, allow the same
path to be constructed from either end. Begin with a worker entry
and a common terminal after all jobs. Keep two boundaries, the
selected prefix and suffix. Pick one end by a deterministic rule.
For every legal next node at that end take its cost, add rewards
completed with already selected nodes, keep only previously selected
endpoints with possible partners in the remaining interior, and
recurse. A direct edge across the interval can stop. A pair must
be scored once regardless of which endpoint was chosen first.
Changing the end rule can change memory use. It must leave path
values unchanged. Filtered branches can instead use an integer
bonus for a required pair, subtracting it once in the bound.

Predict agreement with direct path enumeration and forward integer
values for unrestricted signed prices on **every** small case. At
least one orientation should remove 90% of transitions in each of
the two largest expansions. A size miss does not permit weaker
certification. No new schedule trace or hardware comparison.
