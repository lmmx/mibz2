# 14:43 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`floor_fragmentation_structure.py`](../2026-12-08-routing-and-spelling/floor_fragmentation_structure.py)

---

The floor version admits a structural theorem too, but its recurrent object is different from the monochrome cycle in your mixed-length theorem.

**It is not the recurrence of colours that matters on a floor. It is the recurrence of boundaries between adjacent subtrees.**

I've derived an exact criterion that works directly on the original coloured automaton, without constructing its convex refinement or introducing an unbounded depth coordinate. It also gives a formula for the polynomial degree of fragmentation, connecting your structural theorem to the Weber–Seidl hierarchy.

The key is to distinguish two kinds of boundary:

- A boundary that produces different colours at some remaining depth.
- A boundary that produces different colours at infinitely many remaining depths.

The second kind has a substantially greater capacity to generate fragmentation.

## **1. The boundary-defect recurrence**

Let the ordered alphabet be \\(a_1<\cdots\<a_k\\), and let the coloured automaton have state set \\(S\\), transition function \\(\delta\\), and observation \\(c:S\to C\\).

For a state \\(p\\), let \\(W_p(d)\\) be the sequence of colours obtained by evaluating all length-\\(d\\) words in lexicographic order, starting at \\(p\\).

Write

\\[ g_p(d)=G(W_p(d))-1. \\]

Thus \\(g\\) counts colour changes rather than runs.

The first and last colours in a depth-\\(d\\) subtree are

\\[ \ell_p(d)=c(\delta(p,a_1^d)), \qquad r_p(d)=c(\delta(p,a_k^d)). \\]

Define the boundary defect at \\(p\\) by

\\[ b_p(d)= \sum\_{i=1}^{k-1} \big[ r\_{\delta(p,a_i)}(d-1) \ne \ell\_{\delta(p,a\_{i+1})}(d-1) \big]. \\]

Only the extreme colours of adjacent child subtrees determine whether their join creates another run.

The exact recurrence is

\\[ \boxed{ g_p(d)= \sum\_{a\in A}g\_{\delta(p,a)}(d-1) +b_p(d). } \\]

If \\(M\\) is the transition-count matrix, whose entries count letters taking one state to another, then

\\[ g(d)=Mg(d-1)+b(d). \\]

Since \\(g(0)=0\\), unrolling gives

\\[ \boxed{ g(d)=\sum\_{j=0}^{d-1}M^j b(d-j). } \\]

This identity is the foundation of the floor theorem.

It separates **the propagation of distinctions through the automaton** from **their actual appearance as geometrical boundaries**.

## **2. The floor structural theorem**

Call a state a **defect source** if \\(b_p(d)>0\\) for at least one depth \\(d\\).

Call it a **persistent defect source** if this happens at infinitely many depths.

Both properties are decidable. To determine them, follow the pairs of extreme-letter trajectories

\\[ (x,y)\longmapsto \bigl(\delta(x,a_k),\delta(y,a_1)\bigr). \\]

There are at most \\(|S|^2\\) such pairs. Each trajectory therefore consists of a finite transient part followed by a periodic part.

A colour mismatch anywhere makes the original boundary a defect. A mismatch on the periodic part makes it persistent.

Now retain only the states that are reachable from the initial state and from which some defect source is reachable. Call this the *productive subgraph*.

### **Theorem — bounded floor fragmentation**

The fragmentation \\(G(A^d)\\) is uniformly bounded over all depths \\(d\\) if and only if the productive subgraph satisfies three conditions:

1. Every cyclic strongly connected component is a simple directed cycle, counting parallel letter transitions separately.
2. No directed path passes through two distinct cyclic strongly connected components.
3. No persistent defect source is reachable from a cyclic component.

### **Three obstructions to bounded floor fragmentation**

### **Proof of necessity**

**Branching recurrence.** If a productive strongly connected component is not a simple cycle, it contains a state with two distinct closed walks. By repeating them appropriately, obtain two closed walks of equal length.

Concatenating either walk at each repetition generates exponentially many distinct equal-length paths to the same state. Extend those paths to a defect source and choose a remaining depth at which its defect occurs.

The boundary-defect recurrence counts every such path. Fragmentation is therefore unbounded, indeed exponential along a suitable progression of depths.

**Successive recurrence.** Suppose a path to a defect source visits two cyclic components. Choose a common multiple of their cycle lengths.

We can distribute \\(m\\) repetitions of that common length between the two components in \\(m+1\\) ways while preserving total depth. Each distribution contributes a separate occurrence of the eventual defect.

This gives at least linear growth along an arithmetic progression.

**Persistent defect after recurrence.** Suppose a reachable cycle leads to a persistent defect source. Align the cycle length with a period of the defect.

The repetitions can now be distributed between time spent traversing the cycle and the remaining depth at which the defect is observed.

Again there are arbitrarily many contributions at a single total depth.

### **Proof of sufficiency**

When the first two conditions hold, every path to a defect source has a finite acyclic skeleton, with repetitions of at most one simple cycle.

For a prescribed path length, that skeleton determines the number of repetitions. Therefore the number of paths of any given length to any defect source is uniformly bounded.

A nonpersistent defect occurs at only finitely many remaining depths, so its total contribution is bounded.

By the third condition, paths to persistent defects are acyclic. They consequently have bounded lengths, so these defects also make a bounded total contribution.

Summing over the finitely many defect sources proves the theorem. ∎

## **3. This explains exactly why parity escapes the mixed-length theorem**

The distinction is particularly clear in three examples.

**Length parity**

Every child subtree has the same colour at the same remaining depth. There are no defects whatsoever. The entire graph is unproductive.

\\(G_d=1\\).

**Saturated counting: min(2, number of ones)**

Two successive productive cycles, and a persistent boundary at the initial state.

\\(G_d=2d-1\\), for \\(d\geq2\\).

**Last-letter evaluation**

A branching productive strongly connected component. Every adjacent pair of binary words differs in its final letter.

\\(G_d=2^d\\).

The important point is that the floor theorem permits arbitrary recurrence in the underlying evaluation, provided that recurrence does not propagate geometrically visible boundaries.

That is precisely what the mixed-length theorem could not express.

## **4. The exact degree of polynomial fragmentation**

Your connection to Weber–Seidl is even more fruitful than the boundedness criterion suggests.

Their theory concerns the growth of accepting-path multiplicities in finite automata. The adjacent-pair construction gives us such an automaton, while the recurrence above allows us to express its growth directly in terms of the original coloured automaton.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.sciencedirect.com\&sz=32)

sciencedirect.com+1



Suppose every productive cyclic component is a simple cycle.

For a defect source \\(p\\), define \\(h(p)\\) to be the maximum number of cyclic components encountered on a path from the initial state to \\(p\\).

Let \\(D\\) be the set of reachable defect sources and \\(D\_\infty\\) the persistent ones.

Then the exact polynomial degree is

\\[ \boxed{ m=\max\left( 0,\\; \max\_{p\in D}(h(p)-1),\\; \max\_{p\in D\_\infty}h(p) \right). } \\]

Here exact degree means that \\(G_d=O(d^m)\\), with a matching lower bound along some arithmetic progression of depths.

The reason is combinatorial. A path through \\(h\\) cyclic components distributes a fixed total length among \\(h\\) independent repetition counts. There are order \\(d^{h-1}\\) possible distributions.

A persistent defect supplies another independent variable: the remaining depth at which the boundary is observed.

That raises the degree by one.

| Structure                                     | Contribution to polynomial degree |
| --------------------------------------------- | --------------------------------- |
| One cycle leading to a transient defect       | 0                                 |
| One cycle leading to a persistent defect      | 1                                 |
| Two cycles leading to a transient defect      | 1                                 |
| Two cycles leading to a persistent defect     | 2                                 |
| \\(h\\) cycles leading to a transient defect  | \\(h-1\\)                         |
| \\(h\\) cycles leading to a persistent defect | \\(h\\)                           |

The boundedness theorem is exactly the degree-zero case of this formula.

Moreover, in the bounded case the run-count sequence is eventually periodic. The entire exact maximum can therefore be computed from the recurrence over a finite initial segment and one eventual period.

The classification requires only a quadratic-size extreme-letter pair graph, followed by strongly connected component and longest-path calculations on the original graph.

Using standard graph algorithms, the structural decision and polynomial-degree computation require

\\[ O(|S|^2+k|S|) \\]

graph operations. No enumeration of complete floors is necessary.

## **5. A stronger obstruction to optimising the alphabet order**

This is the result from this turn that I think has the greatest relevance to our earlier discussion about freedom of acquisition order.

**The productive subgraph is independent of the alphabet order.**

To prove this, consider a state \\(p\\). It can reach a defect source precisely when there exists a depth \\(d\\) at which two length-\\(d\\) continuations from \\(p\\) have different colours.

One direction follows by extending a path to the defect. The other follows because any nonmonochromatic finite sequence has at least one adjacent colour change.

But the existence of two differently coloured equal-length continuations does not depend on how we order the alphabet.

Therefore the productive states, their transition multiplicities and their strongly connected components are invariant under every global alphabet permutation.

### **Corollary A — the exponential growth rate cannot be repaired by reordering**

Let \\(M\_{\mathrm{prod}}\\) be the transition-count matrix of the productive subgraph.

Then

\\[ \limsup\_{d\to\infty}G_d^{1/d} = \max(1,\rho(M\_{\mathrm{prod}})), \\]

taking the productive spectral radius as zero when the graph is empty.

Consequently, in the exponential case,

\\[ \boxed{ \alpha=\log_k\rho(M\_{\mathrm{prod}}) } \\]

is an invariant of the evaluation and its generators, independent of their alphabet order.

Changing the order can alter constants, periodic behaviour and finite-floor fragmentation. **It cannot change the exponential exponent.**

### **Corollary B — the polynomial degree can change by at most one**

Let \\(H\\) be the maximum number of cyclic components on a productive path.

Since the productive graph is invariant, \\(H\\) is invariant.

In the polynomial case, for \\(H\geq1\\), the degree formula gives

\\[ m\in\\{H-1,H\\}. \\]

Only the persistence of boundary defects can change with alphabet order.

Thus the polynomial degree can change by at most one.

This bound is attained.

Consider a state of colour A that loops on \\(a\\), while \\(b\\) leads to an absorbing B and \\(c\\) leads to an absorbing C.

Under \\(a\<b\<c\\), repeated copies of the two exit colours create

\\[ G_d=2d+1. \\]

Under \\(b\<a\<c\\), the recursive part always sits between a B block and a C block. Its endpoints agree with the surrounding blocks, so

\\[ G_d=3 \qquad(d\geq1). \\]

### **The same automaton under two alphabet orders**

a < b < cb < a < c

0510152012345678

Reordering eliminates polynomial growth here, but does not change the underlying productive graph.

This answers a much broader version of P1.

Global alphabet reordering can sometimes remove a polynomial geometrical obstruction. It cannot remove an exponential one.

The result concerns complete floors and global alphabet orders; it does not cover arbitrary per-node trie permutations or particular sparse LF floors.

## **6. RLE1 has essentially maximal floor fragmentation**

We can now derive a much stronger result for RLE1 than our earlier Z-family obstruction.

In fact, we do not need its full Green structure to obtain it.

Let \\(E_w\\) be the exact state-and-length function of a word, and fix any prefix \\(u\\).

For two distinct bytes \\(a\ne b\\),

\\[ \boxed{E\_{ua}\ne E\_{ub}.} \\]

**Proof.** Choose any entering state and evaluate the common prefix \\(u\\).

If the resulting state is pending a repetition count, the two different final bytes emit different lengths.

Otherwise, the final bytes are literals and leave states carrying different byte values.

In either case, the joint observation of emitted length and exit state distinguishes them. ∎

Every complete depth-\\(d\\) floor consists of \\(256^{d-1}\\) consecutive blocks of 256 words sharing their first \\(d-1\\) letters.

Every adjacent pair inside each such block has different evaluations.

Therefore

\\[ \boxed{ G_d\geq255\cdot256^{d-1}+1. } \\]

Guaranteed proportion of distinct-word runs, complete byte floors

# **99.609% or more**

At least 255 out of every 256 word positions contribute to the run count, asymptotically.

This holds under **every alphabet order**, and it does not depend on a finite-state approximation of the unbounded length counters.

Even if we discard the lengths and observe only the exit transformation, the exponential exponent remains maximal.

For distinct bytes \\(a,b\\), both `aba` and `bab` are synchronising words, but they synchronise to different exit states. Appending either suffix after any prefix therefore produces distinct exit transformations.

Every prefix block of width \\(256^3\\) contains such a distinction. Hence even the finite exit-only evaluation satisfies

\\[ G_d\geq256^{d-3}+1. \\]

Its exponential exponent is already \\(\alpha=1\\).

**Synchronisation does not rescue convexity.** In this case it actually produces an exceptionally transparent obstruction: different old suffixes can determine different frozen exit states independently of every possible newer head.

## **7. A corpus-relevant consequence**

Complete floors are a worst-case domain. Our actual LF floors contain only some of those histories.

Nevertheless, the last-letter argument restricts directly to any observed floor.

Let \\(F\\) be its set of distinct equal-length histories, and write \\(P(F)\\) for the number of distinct prefixes obtained by deleting their final letter.

Then

\\[ \boxed{ G_E(F)\geq |F|-P(F)+1. } \\]

Every prefix class containing \\(t\\) distinct histories forces at least \\(t-1\\) internal evaluation changes.

This gives the builder researcher a remarkably simple quantity to count. It requires neither evaluating the RLE1 summaries nor constructing their semantic equivalence classes.

It measures how much fragmentation is already forced by distinctions in the oldest acquired letter.

This lower bound may be weak on some real floors. But its value is that we can establish the unavoidable part of their geometrical complexity directly from their histories.

## **8. How this relates to the largest convex quotient**

The floor structural theorem and the convex quotient theorem from my preceding turn are now two sides of the same picture.

For the full RLE1 state-and-length evaluation on a complete byte floor of depth at least eight:

Convex refinement

# **Nearly 256ᵈ**

Runs needed to retain the original evaluation.

Convex coarsening

# **513**

Classes in the finest length-aware convex quotient.

The latter is the separate interval-hull result established in my previous turn: 256 singleton words at either extreme, and one enormous central component. It does not follow from the fragmentation bound alone.

Together they describe an extreme form of geometrical incompatibility.

Preserving the whole evaluation through convex regions is enormously expensive. Insisting on convexity while forgetting distinctions instead collapses almost all the useful information.

Yet the exact composable RLE1 summary remains tiny: two counters, a small head-state field and a bounded tail-state field.

This is a fairly decisive demonstration that **algebraic compactness and geometrical compactness are genuinely different resources**.

It strengthens the conclusion that a good representation need not be a convex quotient of its target evaluation. It can combine already-available geometrical observations with additional active and persistent algebraic coordinates.

## **9. Verification and mathematical provenance**

I implemented an independent checker for the floor structural criterion. It compares the original-graph theorem against the earlier adjacent-pair path-counting construction.

| Verification                                | Cases   |
| ------------------------------------------- | ------- |
| Exhaustive coloured transition tables       | 183,299 |
| Random automata                             | 2,000   |
| Direct complete-floor comparisons           | 12,000  |
| Alphabet permutation checks                 | 10,414  |
| RLE1 single-state, single-byte distinctions | 262,400 |
| RLE1 synchronising trajectories             | 2,050   |

**Zero disagreements or assertion failures**

Reference checker — floor fragmentation structure⁠

On novelty, your suggestion about regular arrangements is well founded. Bloom and Ésik's *Some Remarks on Regular Words* explicitly relates regular labelled linear orders to lexicographically ordered regular languages and the frontiers of regular trees. Subsequent work on regular trees and words establishes polynomial-time algorithms for several questions about their structure.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://tidsskrift.dk\&sz=32)

tidsskrift.dk+1



I have not established whether our original-graph floor criterion, polynomial-degree formula or alphabet-order invariance results already appear in that literature. I would record them as independently derived theorems, without making a priority claim.

## **10. The larger synthesis**

What I find most satisfying is that we now have three mathematically distinct invariants of an ordered evaluation:

| Invariant                                | What it tells us                                               |
| ---------------------------------------- | -------------------------------------------------------------- |
| Productive strongly connected components | Which distinctions can proliferate geometrically               |
| Boundary-defect persistence              | Whether proliferation acquires an additional polynomial degree |
| Green structure under acquisition        | Which distinctions can become persistent lineage information   |

These structures are related, but none substitutes for the others.

The productive graph tells us something especially important for algorithm invention: which geometrical obstructions cannot be removed simply by reordering the computation.

At that point the right response is not to search harder for a better order. It is to change what is represented in the order and what is carried as payload.

That is exactly what we discovered constructively with the RLE1 selectors, and now we have a general theorem explaining why such a change of representation can be necessary.

No repository changes or physical performance measurements in this turn. The new structural results are proved above and supported by the reference checks; their distribution on real Wikidata floors remains open.

**The next leap is to exploit the distinction between information that proliferates geometrically and information that merely persists algebraically. The latter need not be repeatedly rediscovered.**


---

## Figures

![Boundary defects at state p, remaining depth d: internal changes plus boundary defects between adjacent child subtrees (a₁, a₂, a₃).](figures/1443-1.jpg)

*Boundary defects at state p, remaining depth d: internal changes plus boundary defects between adjacent child subtrees (a₁, a₂, a₃).*

![Three obstructions to bounded floor fragmentation: A branching recurrence; B successive recurrence; C recurrence feeding a persistent defect.](figures/1443-2.jpg)

*Three obstructions to bounded floor fragmentation: A branching recurrence; B successive recurrence; C recurrence feeding a persistent defect.*
