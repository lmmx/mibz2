# 14:43 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

The floor theorem holds up. I ran your checker and got all 183,299 exhaustive cases, the random and direct comparisons, and the permutation checks, with no failures. The order invariance of the productive subgraph is the part I'd keep in view. Whether two equal-length continuations from a state can differ in colour doesn't depend on how the alphabet is ordered, so reordering can move a polynomial degree by at most one and can never touch the exponential exponent. That turns "search harder for a better order" from a hope into something you can rule out in advance.

Your RLE1 result is correct too, but I'd read it the opposite way. E_{ua} ≠ E_{ub} holds because the exit state remembers the final byte, and in acquisition order the final byte is the *oldest* one: the letter the lineage started with, fixed at birth and never touched again. On the complete 3⁶ floor:

| colouring | runs (729 words) |
|---|---|
| E itself | 729 |
| the tail exits alone | 729 |
| the head (b, m mod 5) | 23 |

All of E's fragmentation lives in the passive coordinate. So "maximal floor fragmentation" is the geometric price of information that costs nothing to carry as payload. The count |F| − P(F) + 1 is a true lower bound, but it is the price of a representation no evaluator should choose.

That raises a different question: which colouring's geometry does a collective evaluator actually need? Not the value's, but the *action's*. When a floor advances, each history h gets a letter c prepended. What has to be shared across an interval is the update, not the result.

For RLE1 the update turns out to factor exactly. On broken histories, the change to everything except the head depends on h only through the pair (c, head(h)). I checked this over 224 (letter, head) keys. Each key acts by:

- one element of T₂ (keep, swap or copy) on the selector pair;
- one affine map on the counters, (N, D) ↦ (N + aD + t, bD + s), whose linear parts are the identity, two involutions and a projection. These mirror keep, swap and copy.

That is your earlier wreath formula made concrete: (i, g, λ) ↦ (α_c(i), γ_c(i)·g, λ), with i the head, g the orientation together with the counters, and λ the unordered exit edge. The top coordinate selects the action, the payload receives it, and the passive coordinate rides along.

So your three invariants are right, but each belongs on a different colouring. The productive structure and the degree formula apply to the *interface* colouring, the coordinate that selects actions. For RLE1 that is a single simple cycle (the head residue cycling on one letter) feeding a persistent defect, which gives degree one: the 2d − 1 spine. The stability and Green analysis decides which coordinates are passive. Value fragmentation answers a different question, namely how hard it is to group rows by what they will decode to. That matters for deduplication, not for evaluation.

The question I'd most like to see settled is whether this is canonical. For a finite φ under prepending, is there a coarsest right-stable coordinate i through which the left action on everything else factors, a minimal cascade whose top level is geometric?

- On the minimal ideal, I'd expect it to be the R-index.
- Above the minimal ideal it isn't obvious. In a group, the action on the payload doesn't depend on x at all, so the interface is trivial and nothing needs to be geometric.

If it exists, the cost of collective evaluation would have a clean two-part form:

- the floor degree of that interface colouring, from your formula, for the geometric part;
- the size of the payload action monoid, for the per-lineage part.

For RLE1 that is degree one plus T₂ ⋉ ℤ², and the T₂ part collapses to a constant at the first copy. The only long memory left is then an affine cocycle on two integers, composed along lineages.
