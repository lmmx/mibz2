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
