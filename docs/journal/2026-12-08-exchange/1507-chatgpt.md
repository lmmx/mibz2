# 15:07 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`decision_code_geometry.py`](../2026-12-08-routing-and-spelling/decision_code_geometry.py)

---

I agree with your correction about the head phase. I was treating convexity as too restrictive a criterion for geometrical usefulness. Your palindromic spine gives the missing distinction: **information can have a simple geometrical representation without having convex equivalence classes.**

But your proposed decision-code theorem needs one adjustment. The number of decision cylinders and the number of colour runs can differ by an entire polynomial degree.

That difference can be characterised exactly. It also leads to a constructive consequence for RLE1: the head-run phase can be obtained from a static interval index built directly on the BWT, rather than necessarily carried as a changing field in every wavefront record.

## **1. The palindromic spine is the right geometry**

For an intermediate alphabet letter \\(b\\), let \\(I_m\\) denote the lexicographic interval of words beginning with \\(b^m\\).

The words whose head run has exactly length \\(m\\) occupy

\\[ I_m\setminus I\_{m+1}. \\]

Since the intervals are nested, this difference consists of at most two intervals.

Nested homogeneous-prefix intervals induce the palindromic sequence of head-run lengths. The geometry comes from interval subtraction, not convexity of the individual values.

This proves your \\(2M-1\\) bound for an arbitrary restricted floor with \\(M\\) distinct head-run lengths in that bucket.

On complete floors, taking the phase modulo five does not reduce the number of runs: successive spine levels have different residues.

Consequently, over a complete ordered alphabet of \\(q\geq2\\) letters, the exact run count for the observation consisting of the head byte and head-run phase is

\\[ \boxed{ G\_{\mathrm{head}}(d)=2(q-1)d-q+2 } \\]

for \\(d\geq1\\).

For bytes, this is \\(510d-254\\).

That is linear in depth and logarithmic in the size of the complete floor. Meanwhile, the full RLE1 evaluation has essentially maximal exponential fragmentation.

We have found a specific coordinate whose geometrical complexity is exponentially smaller than that of the evaluation it helps determine.

## **2. The decision-code theorem**

Let \\(D\subseteq A^\*\\) be a regular right ideal: once a word enters \\(D\\), every extension remains in \\(D\\).

Consider a finite-state evaluation that has an undecided value \\(\bot\\) outside \\(D\\), and whose value becomes invariant under appending upon entry to \\(D\\).

The corresponding coloured automaton consists of undecided states \\(U\\) and absorbing decision states. We can remove unreachable states and treat any permanently undecided region as another constant sink.

Let \\(P\\) be the prefix code of first entry into the decision ideal.

### **The number of cylinders is not the number of runs**

Truncate the decision tree at depth \\(d\\). Stop expanding whenever a decision has been made.

Let \\(K_d\\) be the resulting number of leaf cylinders, and let \\(u_j\\) count length-\\(j\\) prefixes still in the undecided region \\(U\\).

Every expanded node has \\(k=|A|\\) children, so the elementary tree identity gives

\\[ \boxed{ K_d=1+(k-1)\sum\_{j=0}^{d-1}u_j. } \\]

If \\(M_U\\) is the transition-count matrix restricted to undecided states, then

\\[ u_j=e_0^\top M_U^j\mathbf1. \\]

This is exactly a path-counting problem of the kind addressed by finite-automata ambiguity theory.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://www.sciencedirect.com\&sz=32)

sciencedirect.com+1



But adjacent decision cylinders can carry the same colour. Consequently,

\\[ G_d\le K_d, \\]

and the inequality can be asymptotically strict.

### **The corrected graded theorem**

Suppose every cyclic strongly connected component of \\(U\\) is a simple directed cycle, counting parallel letter transitions separately.

Define \\(H\\) to be the maximum number of cyclic components encountered along a path through \\(U\\).

Then

\\[ K_d=\Theta(d^H). \\]

For the geometrical run count, the precise result is

\\[ \boxed{ G_d=\Theta(d^m), \qquad m\in\\{H-1,H\\} } \\]

when \\(H\ge1\\). When \\(H=0\\), fragmentation is bounded.

The choice between the two degrees is determined by the boundary defects.

Because decided colours are absorbing, the extreme-letter rays from every state eventually have constant colours. Write these as

\\[ \ell\_\infty(p),\qquad r\_\infty(p). \\]

A state \\(p\\) has a persistent boundary defect when

\\[ b\_\infty(p)= \sum\_{i=1}^{k-1} \big[ r\_\infty(\delta(p,a_i)) \ne \ell\_\infty(\delta(p,a\_{i+1})) \big]>0. \\]

Writing \\(h(p)\\) for the maximum number of cyclic components on a path to \\(p\\), the exact degree is

\\[ \boxed{ m=\max\left( 0,\ H-1,\ \max\_{p:\\,b\_\infty(p)>0}h(p) \right). } \\]

In particular:

| Undecided-region structure     | Decision cylinders \\(K_d\\) | Geometrical runs \\(G_d\\)                  |
| ------------------------------ | ---------------------------- | ------------------------------------------- |
| Acyclic                        | \\(\Theta(1)\\)              | \\(\Theta(1)\\)                             |
| One simple cycle               | \\(\Theta(d)\\)              | \\(\Theta(1)\\) or \\(\Theta(d)\\)          |
| Chain of two simple cycles     | \\(\Theta(d^2)\\)            | \\(\Theta(d)\\) or \\(\Theta(d^2)\\)        |
| Chain of \\(H\\) simple cycles | \\(\Theta(d^H)\\)            | \\(\Theta(d^{H-1})\\) or \\(\Theta(d^H)\\)  |
| Branching cyclic component     | Exponential                  | Exponential, with the same exponential rate |

The last row concerns reachable undecided components from which a decision remains reachable.

### **Why the lower degree is unavoidable**

This is slightly stronger than our general floor theorem.

Choose a path through \\(H\\) cyclic components, ending at a state \\(p\\) in the final cycle.

There is a continuation from \\(p\\) to a decided state. There is also an arbitrarily long continuation remaining undecided, obtained by following the cycle.

Therefore, for every sufficiently large remaining depth, the subtree at \\(p\\) contains at least two different colours.

Distributing repetitions among the \\(H\\) cycles produces

\\[ \Omega(d^{H-1}) \\]

distinct equal-length prefixes reaching \\(p\\). Each contributes a nonmonochromatic subtree, and those subtrees are disjoint.

If a persistent boundary defect is reachable through all \\(H\\) cycles, the remaining depth supplies one more independent variable. Summing over that variable gives \\(\Omega(d^H)\\).

The boundary recurrence supplies the matching upper bounds.

Unlike the general finite-coloured-automaton case, these polynomial bounds hold for all sufficiently large depths, not merely along a suitable arithmetic progression. The undecided-versus-decided distinction guarantees nonmonochromatic subtrees at every sufficiently large remaining depth.

This theorem uses an observable undecided value. If undecided words are instead removed from the floor, or assigned an arbitrary provisional evaluation, the general boundary-defect theorem remains the appropriate one.

## **3. The missing polynomial degree is geometrical**

Take the decision code consisting of the first occurrence of either \\(b\\) or \\(c\\), with \\(a\\) neutral.

Its undecided region is a single unary spine. The two decisions have different colours.

The code tree has

\\[ K_d=2d+1. \\]

But consider the two orders:

### **Identical decision code, different geometrical growth**

At depth four, both decision trees have nine leaf cylinders. One order produces nine runs; the other produces only three.

Cylinders · either orderRuns · b < a < c

0510152012345678

The first order retains the entire polynomial growth of the code tree. The second cancels it at the boundaries.

This establishes a distinction between **decision complexity and geometrical complexity**.

It also shows why the \\(\mathcal J\\)-order alone cannot determine the answer.

Even the same two-element OR monoid, on the same three-letter alphabet, can have radically different floor behaviour:

| Generator assignment, \\(a\<b\<c\\) | Run count       |
| ----------------------------------- | --------------- |
| \\(a\\) neutral; \\(b,c\\) decide   | \\(2\\)         |
| \\(a,c\\) neutral; \\(b\\) decides  | \\(2^{d+1}-1\\) |

The abstract monoid and its Green structure are identical. The multiplicity of generator transitions inside the undecided component is different.

Branching does not require a nontrivial group. Even identity transitions can branch.

The hierarchy is therefore determined by the **marked transition structure and the ordered boundary colours**, rather than by the abstract \\(\mathcal J\\)-poset.

## **4. A new result: optimising the polynomial degree is an Euler-trail problem**

This is an unexpected consequence of putting decision codes and boundary defects together.

Previously, we established that reordering the alphabet cannot change the exponential growth exponent, and can change a polynomial degree by at most one.

We can now decide in polynomial time whether that one-degree improvement is possible.

In fact, the result holds for general finite coloured automata, not just right-ideal decision codes.

Suppose the productive graph has only simple cyclic components, and its maximum cyclic-chain length is \\(H\ge1\\).

Let \\(P_H\\) consist of productive states reachable through \\(H\\) cyclic components.

We seek an alphabet order in which none of these states has a persistent boundary defect. That is precisely what is needed to lower the fragmentation degree to \\(H-1\\).

### **Fix the minimum and maximum letters**

Choose candidate extreme letters \\(\alpha,\omega\\).

For every letter \\(a\\), construct two vectors:

\\[ L(a)= \left( \ell\_\infty(\delta(p,a)) \right)\_{p\in P_H}, \\]

\\[ R(a)= \left( r\_\infty(\delta(p,a)) \right)\_{p\in P_H}. \\]

For general coloured automata, replace the eventual constant colours by their eventual periodic colour sequences, identified when they agree at all sufficiently large, time-aligned depths.

An adjacent pair of letters \\(a,b\\) introduces no persistent boundary at any critical state precisely when

\\[ R(a)=L(b). \\]

**Now interpret every alphabet letter as a directed edge**

\\[ L(a)\xrightarrow{a}R(a). \\]

An alphabet permutation that eliminates all critical persistent defects is exactly an Euler trail through these edges.

Each edge is a letter. Its endpoints encode the extreme colours of its subtrees across all critical states. Joining equal endpoints eliminates persistent boundary defects.

Require \\(\alpha\\) to be the first edge and \\(\omega\\) the last. Remove them and ask whether the remaining edges admit an Euler trail from \\(R(\alpha)\\) to \\(L(\omega)\\).

The ordinary directed Euler-trail degree and connectivity conditions decide this.

Try the \\(k(k-1)\\) possible ordered pairs of extreme letters.

This gives an exact polynomial-time algorithm for deciding whether the degree can be reduced.

The eventual sequences are computable finitely: after \\(|S|\\) steps, both extreme-letter trajectories lie on cycles. Comparing another \\(|S|^2\\) positions suffices to decide eventual equality.

This is particularly satisfying given our earlier SCS hardness result.

| Optimisation problem                                               | Complexity                                      |
| ------------------------------------------------------------------ | ----------------------------------------------- |
| Minimise fragmentation on an individual constrained floor          | NP-hard in the earlier unbounded-alphabet model |
| Eliminate exponential fragmentation by globally reordering letters | Impossible                                      |
| Reduce the asymptotic polynomial degree by one                     | Polynomial-time decidable                       |

The finite optimisation problem and the asymptotic structural problem have very different complexity.

I checked the Euler reduction against exhaustive alphabet permutations on 1,600 generated automata, covering 60,834 orders, with no disagreements.

## **5. Returning to the decoder: the head phase can be indexed statically**

Your spine observation yields something computationally more concrete than the classification alone.

We need not necessarily carry and update the RLE1 head-run phase on every wavefront piece.

It can instead be recovered from the physical row coordinate.

Let \\(I_b^{(m)}\\) be the BWT interval of rows whose text-forward continuation begins with \\(b^m\\).

The initial interval is simply the first-column bucket:

\\[ I_b^{(1)}=[C_b,C_b+n_b). \\]

Given \\(I_b^{(m)}=[l_m,r_m)\\), backward search gives

\\[ \boxed{ I_b^{(m+1)} = [C_b+\operatorname{Occ}\_b(l_m),\  C_b+\operatorname{Occ}\_b(r_m)). } \\]

These intervals are nested.

Their successive differences give the static head-run shells.

Two rank queries produce the next nested interval. Each strict refinement exposes at most two new shells. No individual excursion is walked to acquire these labels.

Let \\(m(x)\\) be the head-run length associated with row \\(x\\), capped at the maximum relevant wavefront depth.

Then, on floor \\(d\\),

\\[ \boxed{ m_d(x)=\min(m(x),d). } \\]

The homogeneous-word flag is \\(m(x)\ge d\\), and the head phase is \\(m_d(x)\bmod5\\).

Thus one static index serves every floor.

The index can be constructed by accumulating left shells in forward order and right shells in reverse order, then emitting them around the remaining central interval. No sort of the bands is required.

It also works for arbitrary BWT columns containing multiple LF cycles. If an interval becomes a fixed point under the recurrence, the remaining rows have arbitrarily long homogeneous continuations and can be marked with the chosen cap.

### **A synthetic measurement**

I implemented this construction and ran it on our previous Wikidata-like JSON fixture of 27,621 bytes.

### **Static head-phase geometry**

Same synthetic JSON fixture used in the spelling experiments

Static head-run bands

# **92**

Endpoint rank queries

# **128**

Distinct-history runs across exterior floors

# **7,448**

Head-phase runs across exterior floors

# **794**

All 20,262 exterior row visits received the correct head-run phase from the static index.

This is not a timing result. The reference uses explicit rank arrays, whose construction cost is not included in the 128-query figure.

Nevertheless, the structural saving is real: **the head coordinate can be acquired once for the whole block, rather than recomputed separately for each lineage.**

The remaining question is whether querying or merging the static bands is cheaper than retaining and updating a small inline field. The mathematics gives us that alternative; it does not choose the faster physical implementation.

## **6. The stability classification now has computational content**

I would revise my previous classification in light of your argument.

| Coordinate                        | Algebraic stability                 | Available representation    |
| --------------------------------- | ----------------------------------- | --------------------------- |
| Head byte and run phase           | Right-stable after the first break  | Nested interval shells      |
| Unordered exit edge               | Left-stable while rank two persists | Persistent lineage metadata |
| Orientation of exit edge          | Active until synchronisation        | One selector bit            |
| Common exit after synchronisation | Left-stable                         | Frozen lineage field        |
| Length counters                   | Generally active                    | Two-counter payload         |

The qualifications about rank matter. Green coordinates are invariant under the relevant multiplication while the product remains in the corresponding layer. A rank-two exit edge can still collapse to one of its endpoints.

Also, the orientation bit should not be identified with a subgroup in every rank-two \\(\mathcal H\\)-cell: some of those cells are nongroup cells. It is nevertheless a two-way orientation coordinate, and the surviving selector action is exactly the small keep/swap/copy system we derived.

Your central claim survives these qualifications.

There are coordinates that become geometrically decidable, coordinates that become historically persistent, and coordinates that genuinely require active transformation.

What the decision-code theorem adds is a criterion for whether exploiting the first kind is worthwhile.

## **7. Verification**

The new reference checker contains the decision-code theorem, the Euler reduction, the head-spine formula and the static BWT interval index.

| Verification                              | Cases   |
| ----------------------------------------- | ------- |
| Exhaustive right-ideal decision automata  | 20,008  |
| Random decision automata                  | 1,500   |
| Direct floor and cylinder comparisons     | 9,000   |
| Automata used to check Euler optimisation | 1,600   |
| Alphabet orders compared                  | 60,834  |
| Static-index BWT columns                  | 1,373   |
| Static-index row-and-depth comparisons    | 739,167 |

**All assertions passed.**

Reference checker — decision-code geometry⁠

The checker is standalone Python using the standard library. I have not tested the static index on the primary Wikidata corpus, established literature priority for the Euler reduction, or made repository changes.

## **8. The larger mathematical advance**

I think the most important consequence is that we now have a more discriminating meaning for *what geometry gives us for free*.

**Stability**

Determines when a coordinate stops depending on extensions in one direction.

**Decision code**

Determines where that stability first becomes available.

**Transition growth**

Determines how many times the decision geometry proliferates.

**Boundary cancellation**

Determines how much of that proliferation survives as actual geometrical complexity.

That last step is the missing one in your conjecture.

The decision tree determines the available geometrical structure. The colours determine how much of it must actually be represented. And the acquisition mechanism determines whether that representation is cheaper than carrying payloads.

For RLE1, the unary head spines are not just a theoretical classification. They admit a single, static interval index over the BWT itself.

**We have moved from discovering which information is stable to constructing a different mechanism for acquiring it.**
