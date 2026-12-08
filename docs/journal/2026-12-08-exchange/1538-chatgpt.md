# 15:38 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`positional_action_duality.py`](../2026-12-08-routing-and-spelling/positional_action_duality.py)

---

**There is an exact row–column duality for the algebraic action. But it does not extend automatically to the numerical output coordinate.**

The distinction turns out to be important. I obtain three separate results:

1. The minimal right-action interface on a regular Green layer is indeed given by projective sandwich rows.
2. For RLE1's rank-two layer, there are exactly \\(4q+1\\) projective row classes, matching the column count from our previous result.
3. The positional cocycle has a different minimal interface, because it observes emitted weights rather than merely group actions.

The third point prevents the entire sampling problem from being a straightforward transpose of the wavefront problem. It also reveals a further invariant that I think belongs in our theory: **the accumulated weight around a cycle of the relative action.**

## **1. The projective-row theorem**

Let a regular Green layer have principal factor

\\[ M^0(G;I,\Lambda;P), \\]

with elements \\((i,g,\lambda)\\).

Normalise each sandwich row by multiplying it on the left by the inverse of its first nonzero entry. Write \\(v\_\lambda\\) for the resulting row.

The relevant equivalence relation is

\\[ \lambda\sim\mu \quad\Longleftrightarrow\quad P\_{\lambda\bullet}=uP\_{\mu\bullet} \\]

for some \\(u\in G\\), including equality of zero patterns.

**Theorem.** In normalised Rees coordinates, these projective row classes form the coarsest interface determining the right multiplication's group multiplier, whether the product leaves the layer, and the next interface state.

This is precisely the dual of the projective-column theorem.

### **Proof**

Inside the layer, write right multiplication by \\(h\\) as

\\[ (i,g,\lambda)h = (i,g\eta_h(\lambda),\beta_h(\lambda)). \\]

Write its corresponding left translation as

\\[ h(i,g,\lambda) = (\alpha_h(i),\gamma_h(i)g,\lambda). \\]

Associativity of the two translations gives

\\[ \eta_h(\lambda)P\_{\beta_h(\lambda),j} = P\_{\lambda,\alpha_h(j)}\gamma_h(j). \\]

Consequently the operation

\\[ (T_hv)\_j=v\_{\alpha_h(j)}\gamma_h(j) \\]

on a normalised row produces

\\[ T_hv\_\lambda = \eta_h(\lambda)v\_{\beta_h(\lambda)}. \\]

Undefined translations and zero sandwich entries are interpreted in the principal factor as departures to zero.

From the resulting row we recover the multiplier by reading its first nonzero entry, and the next interface by normalising again.

For minimality, multiplication by elements of the layer itself probes individual sandwich-row entries. Distinct normalised rows must therefore differ on some action, either in their group multiplier or in whether the layer survives. ∎

**Left multiplication**

Column interface; persistent \\(\mathcal L\\)-coordinate.

**Right multiplication**

Row interface; persistent \\(\mathcal R\\)-coordinate.

As before, this is a theorem about a specified group-payload representation within a regular layer. It does not automatically recover the actual \\(\mathcal L\\)-index or the detailed value after a layer departure.

For a noncommutative group payload, the distinction also determines which relative quotient is invariant:

\\[ \begin{array}{ll} g\mapsto hg:&g_x^{-1}g_y,\\\ g\mapsto gh:&g_yg_x^{-1}. \end{array} \\]

The two orientations really are dual.

## **2. RLE1 has exactly&#x20;**\\(4q+1\\)**&#x20;projective rows as well**

This equality of the row and column counts is not automatic for Rees matrix semigroups. It is a property of RLE1's particular structure.

Recall that the rank-two sandwich matrix has:

- Columns indexed by head tags \\((b,r)\\), with \\(r\in\mathbb Z_5\\).
- Rows indexed by the \\(5q\\) unordered edges of the decoder's phase graph.

For each byte \\(b\\), write its phase cycle as

\\[ I,\ b_1,\ b_2,\ b_3,\ b_4,\ I, \\]

where \\(I\\) denotes idle and \\(b_4\\) is the pending-count state.

Every byte has its own phase cycle, but all cycles share the idle state. Their final edges become indistinguishable to the rank-two right-action interface.

A sandwich entry is nonzero precisely when the corresponding exit edge crosses the exceptional entering-case partition selected by the head.

Let \\(Z\\) denote the common zero-residue column class, and \\(H\_{b,j}\\) the nonzero-residue column classes.

We obtain the following exact support table.

| Exit edge     | Nonzero sandwich-column classes                       |
| ------------- | ----------------------------------------------------- |
| \\(I,b_1\\)   | \\(H\_{b,3},H\_{b,4}\\)                               |
| \\(b_1,b_2\\) | \\(H\_{b,2},H\_{b,3}\\)                               |
| \\(b_2,b_3\\) | \\(H\_{b,1},H\_{b,2}\\)                               |
| \\(b_3,b_4\\) | \\(Z,H\_{b,1}\\), and \\(H\_{c,4}\\) for \\(c\ne b\\) |
| \\(b_4,I\\)   | \\(Z\\) and every \\(H\_{c,4}\\)                      |

The first four edge types distinguish their carrier byte. The fifth does not.

Furthermore, with the indicated orientation, the fifth edge's actual nonzero entries agree across every byte, not merely their supports.

Therefore exactly the \\(q\\) final edges merge, and

\\[ \boxed{ |\Lambda\_{\mathrm{proj}}|=4q+1. } \\]

I checked the full sandwich matrices independently of the preceding column calculation.

| Alphabet size | Projective columns | Projective rows |
| ------------- | ------------------ | --------------- |
| 2             | 9                  | 9               |
| 3             | 13                 | 13              |
| 4             | 17                 | 17              |
| 8             | 33                 | 33              |
| 256           | 1,025              | 1,025           |

This is a pleasing algebraic symmetry.

But the positional problem breaks that symmetry in an instructive way.

## **3. The positional interface is not the projective row interface**

Let \\(s_p\\) be the actual RLE1 state immediately before text position \\(p\\), and \\(Z_p\\) its decoded-output coordinate.

Then

\\[ s\_{p+1}=\delta(s_p,T[p]), \\]

\\[ Z\_{p+1}=Z_p+w(s_p,T[p]). \\]

Strictly speaking, this right action advances along \\(\Psi=LF^{-1}\\), in text-forward order. Along LF we instead use the increment at the preceding position.

The state transformation and the emitted weight are two distinct observations of the same operation.

Projective sandwich rows determine the group action within a regular layer. They need not determine the emitted weight.

### **An RLE1 counterexample inside the minimal ideal**

Take the numeric-byte words

`232222`

and

`232323`.

Both synchronise every entering state. Their state transformations therefore lie in the rank-one minimal ideal.

But their constant exit states are respectively

\\[ (2,4),\qquad(3,1). \\]

Append byte 3 to both.

The first emits three bytes because it is pending a count. The second emits one literal byte.

The projective-row interface of the rank-one rectangular band is trivial, yet these positional increments differ.

So entering the minimal ideal does not remove the need for a positional interface.

### **The correct minimal positional interface**

For output lengths alone, define two decoder states to be equivalent if every future word produces the same total emitted length from either state.

Since every prefix is itself a possible future word, this is equivalent to requiring identical sequences of emitted lengths.

This is the ordinary minimisation of a weighted deterministic transducer.

For RLE1, the answer is exact:

\\[ \boxed{3q+2.} \\]

The equivalence classes are:

- Idle.
- Each individual state \\((b,k)\\), for \\(k=1,2,3\\).
- One common pending-count class containing every \\((b,4)\\).

All pending states emit the numeric value of the next byte and return to idle. Their carrier byte is therefore irrelevant to future **lengths**, although it remains essential for actual output bytes.

The other states are distinguishable by feeding enough repetitions of their carrier byte to reach phase four, followed by a count byte whose value is not one.

### **RLE1 interfaces on the byte alphabet**

Rank-two projective row interface

**1,025**

Composable output-length interface

**770**

Instantaneous output-weight profiles

**2**

The interfaces answer different questions. The instantaneous profiles distinguish pending from nonpending; for an incoming byte of value one, even that distinction is unnecessary.

Again, independent Mealy minimisation reproduced the formula for every tested alphabet through 256 bytes.

This gives us a second instance of the instantaneous/composable distinction, now on the positional side.

## **4. The exact sampling theorem uses boundary unions**

Let \\(p_x=SA[x]\\). At row \\(x\\), define the actual preceding emitted weight

\\[ \omega_x=Z\_{p_x}-Z\_{p_x-1}, \\]

with the primary-index seam treated separately.

For adjacent rows whose LF images remain adjacent,

\\[ \begin{aligned} D(x)&=Z\_{p\_{x+1}}-Z\_{p_x},\\\ D(LF(x))&=D(x)-(\omega\_{x+1}-\omega_x). \end{aligned} \\]

Thus

\\[ \boxed{ D(LF(x))=D(x) \iff \omega_x=\omega\_{x+1}. } \\]

The exact condition is equality of the **observable weight**, not equality of the underlying state, projective row, or even pending flag.

Let \\(B_L\\) be the set of ordinary BWT run boundaries, and \\(B\_\omega\\) the weight-label boundaries, including the seam convention.

The common refinement has exactly

\\[ \widehat r=1+|B_L\cup B\_\omega| \\]

runs.

For a primitive, linearised block, the resulting constant-difference adjacency graph has exactly

\\[ \boxed{ N\_{\mathrm{samples}} = |B_L\cup B\_\omega|. } \\]

Equivalently, if \\(r\_\omega=1+|B\_\omega|\\),

\\[ N\_{\mathrm{samples}} = r+r\_\omega-2-|B_L\cap B\_\omega|. \\]

Sampling depends on the union of geometrical and observable-action boundaries, not the sum of their run counts.

There is an even finer version: replace ordinary BWT runs by maximal intervals on which LF is a translation. LF can sometimes preserve adjacency across a letter-run boundary.

The corresponding boundary union gives the exact chain count in that more permissive model.

These are exact counts for the scheme that assigns one constant relative sample to each connected adjacency chain. They are not information-theoretic lower bounds on every possible index. Different chains might share a value, or a more expressive algebraic representation might recover several differences from one sample.

## **5. Why projective rows cannot bound positional sampling in general**

Here is a small counterexample with an especially transparent algebra.

Take the group \\(C_2\\), acting on a bit \\(s\\). On reading letter \\(a\\),

\\[ s\mapsto1-s, \qquad w(s,a)=1+s. \\]

Let a unique delimiter act as the identity.

Now use the text

\\[ T_m=a^m\\#. \\]

Its BWT has two runs, and its group has just one projective row class.

Nevertheless, emitted weights alternate between one and two throughout the homogeneous BWT run. Constant-difference inheritance consequently requires a number of samples linear in \\(m\\).

### **One projective row does not imply few positional samples**

Raw positional samplesCorrected-coordinate samples

01503004506008158308458512

Verified on the actual BWT adjacency chains. The BWT run count remains two throughout.

But this example contains another mathematical opportunity.

Define a corrected coordinate

\\[ \widetilde Z_p=2Z_p+s_p. \\]

Every \\(a\\)-transition now advances the corrected coordinate by exactly three:

\\[ 2(1+s)+(1-s)-s=3. \\]

The sampling complexity collapses back to one boundary sample.

We can recover the actual output coordinate using

\\[ Z_p=\frac{\widetilde Z_p-s_p}{2}. \\]

The excessive fragmentation was not intrinsic to the computation. It came from the choice of numerical coordinate.

This leads to a general construction that I think is worth pursuing.

## **6. The missing structure: cocycles modulo coboundaries**

Suppose a weighted transducer has state \\(s\\), transition \\(\delta(s,a)\\), and emitted weight \\(w(s,a)\\).

Choose a finite-state potential \\(h(s)\\), and change coordinates to

\\[ \widetilde Z_p=Z_p+h(s_p). \\]

Its increment becomes

\\[ \boxed{ \widetilde w(s,a) = w(s,a)+h(\delta(s,a))-h(s). } \\]

The additional term is a coboundary.

The question of whether positional weights can be made independent of the decoder state is now exactly the feasibility of the equations

\\[ w(s,a)+h(\delta(s,a))-h(s)=c_a \\]

for unknown state potentials \\(h(s)\\) and letter weights \\(c_a\\).

This is a finite linear system. If a rational solution exists for integer original weights, we can scale it to integer coordinates.

So there are actually two ways to simplify the positional geometry:

- Minimise the finite-state action interface.
- Change the numerical coordinate so that fewer distinctions affect its increments.

These operations are independent.

### **The relative version**

For a pair of states \\(s,t\\) receiving a common letter \\(a\\), define the relative increment

\\[ \kappa(s,t,a)=w(t,a)-w(s,a). \\]

The pair automaton advances as

\\[ (s,t)\mapsto(\delta(s,a),\delta(t,a)). \\]

For an adjacency chain, the accumulated relative distance is the sum of these edge weights.

This yields a useful general theorem.

**Bounded-relative-correction theorem.** On a finite pair automaton, the accumulated relative correction is uniformly bounded over all common continuations if and only if every reachable directed cycle has total relative weight zero.

The proof is elementary but powerful:

- A nonzero-weight cycle can be repeated arbitrarily often, producing unbounded correction.
- If every cycle has zero weight, delete repeated-state cycles from any path. The remaining simple path has fewer than \\(|Q|^2\\) edges, and exactly the same accumulated weight.

Thus, writing \\(W=\max|\kappa|\\), the correction in the bounded case satisfies

\\[ |\Delta D|\le (|Q|^2-1)W. \\]

The stronger condition that the correction depend only on the endpoint pair states is the existence of a potential \\(H\\) satisfying

\\[ H(s',t')-H(s,t)=-\kappa(s,t,a). \\]

That is decidable by checking path consistency, equivalently zero signed weight around every closed walk in the underlying undirected transition graph.

We now have three levels of positional structure.

| Relative structure                     | Required correction                          |
| -------------------------------------- | -------------------------------------------- |
| Every edge has zero relative weight    | Constant scalar inheritance                  |
| Every directed cycle has zero weight   | Bounded finite relative payload              |
| Some directed cycle has nonzero weight | Unbounded accumulated correction is possible |

The third case does not preclude an efficient index that evaluates the cycle count algebraically. It does rule out a universal correction based only on a finite endpoint state.

## **7. RLE1 has a genuine nonzero relative cycle**

This is where the mathematics becomes particularly interesting.

Recall the witness from #2774 involving two distinct bytes \\(b,d\\). Consider the pair of entering states

\\[ s=(d,1),\qquad t=I. \\]

Process the common eight-byte word

\\[ v=d^3b^4d. \\]

Both states return exactly to their starting values.

But their emitted lengths differ:

\\[ \begin{aligned} L_s(v)&=7+b,\\\ L_t(v)&=7+d. \end{aligned} \\]

Consequently,

\\[ \boxed{ \kappa(v)=d-b\ne0. } \\]

Identical starting and ending pair states do not imply identical accumulated relative lengths.

No finite-state potential can remove this drift: the potential has the same value before and after the cycle.

I checked the identity for all 65,280 ordered pairs of distinct byte values.

This gives a deeper interpretation of the two-counter lower bound from #2774. The independent counter is not merely a redundancy in the chosen normal form. It can record genuine accumulated weight around recurrent finite-state behaviour.

### **An actual LF adjacency-chain witness**

We can realise this obstruction inside a single genuine BWT adjacency chain.

Take \\(b=2,d=3,e=4,f=5\\), and construct

\\[ T_k=d\\,v^k\\,e\\,b^4d\\,v^k\\,f. \\]

The two occurrences of \\(v^k\\) are entered in states \\((d,1)\\) and idle.

The separators \\(e,f\\) are unique and consecutive in alphabet order. At every matching position within the two repeated segments, the corresponding rotations agree until they encounter these two separators.

No third rotation can lie lexicographically between them: it would have to encounter a letter strictly between the separators, or use the same unique separator at the same position.

Thus the two rows remain adjacent throughout the entire common segment.

At every eighth step the same pair of decoder states recurs, but the relative output distance has increased by one.

### **Unbounded relative drift inside constant BWT geometry**

| Input bytes | BWT runs | Adjacent chain positions | Distances at the same pair state |
| ----------- | -------- | ------------------------ | -------------------------------- |
| 24          | 7        | 9                        | 2                                |
| 72          | 7        | 33                       | 5                                |
| 264         | 7        | 129                      | 17                               |
| 1,032       | 7        | 513                      | 65                               |
| 2,056       | 7        | 1,025                    | 129                              |

Computed directly from the rotations, decoder states and output offsets. The periodic regions and fixed number of seams keep the number of BWT runs bounded independently of k.

This is stronger than our earlier counterfamily.

It shows that even if we supply the exact pair of finite decoder states, we cannot recover the relative output difference by a fixed finite correction.

There is real numerical history remaining.

In geometric language, the relative cocycle has **nonzero holonomy** around its recurrent state cycle.

## **8. The duality survives, but it has three layers**

I would now formulate your proposed transpose as follows.

**Wavefront evaluation**

Left action · prepending

Projective columns select group actions.

Weighted selectors transport relative length vectors.

A copy collapses the relative vector to an invariant diagonal.

**Positional evaluation**

Right action · text-forward

Projective rows select group actions.

A weighted pair automaton transports relative output distances.

Synchronisation stops further relative accumulation.

**Additional numerical structure**

Cycle weights and coboundaries determine whether the accumulated positional correction can be eliminated, bounded, or must be retained.

The algebraic transpose is exact.

The forward and reverse text orders expose corresponding head and tail observations.

But the weighted observation introduces a further structure, which the unweighted sandwich matrix cannot recover.

That additional structure is precisely what distinguishes a constant positional toehold from an accumulated relative cocycle.

## **9. What this suggests computationally**

There are now three plausible positional representations, each with a precise mathematical justification.

| Representation                                       | What it pays for                                                         |
| ---------------------------------------------------- | ------------------------------------------------------------------------ |
| Refined weighted BWT runs                            | Every boundary where actual emitted weights disagree                     |
| Ordinary boundary samples with relative-state repair | Common context until synchronisation                                     |
| Ordinary samples with relative cycle evaluation      | Persistent unsynchronised regions, using their accumulated cycle weights |

The third is the more general construction. It potentially avoids both repeated scalar samples and repeated automaton traversal when the persistent region has exploitable regularity.

For RLE1, the relative state structure is small, and the numerical drift is additive. On homogeneous runs we already have closed-form transitions. The new question is whether the recurrent unsynchronised regions admit similarly cheap descriptions over several consecutive runs.

That is considerably more specific than asking whether output positions can be computed faster.

We now know exactly which obstruction such a construction needs to handle.

## **10. Verification**

I implemented a new standalone checker.

| Verification                                                  | Cases                        |
| ------------------------------------------------------------- | ---------------------------- |
| Nonabelian Rees right-translation checks over \\(S_3\\)       | 38,142                       |
| Random weighted-transducer texts                              | 2,000                        |
| Direct neighbouring-position queries, two sampling partitions | 179,490                      |
| RLE1 nonzero relative cycles                                  | 65,280                       |
| Explicit projective-row and positional-interface minimisation | Alphabets 2, 3, 4, 8 and 256 |
| Genuine LF drift-chain families                               | 8 sizes                      |

All assertions passed.

Reference checker — positional action duality and relative drift⁠

The Rees checker tests inner translations; the external-translation statement follows from the associativity proof. The positional samples are acquired from reference-evaluated texts, so these results establish their representation and recovery properties, not a cheap builder.

No repository changes or physical measurements have been made.

I think the discovery of nonzero relative cycle weights is the most important result here.

We began by examining how finite actions select transformations. We then discovered that the numerical accumulation carried by those actions can have structure that survives even when the finite state returns exactly to its starting point.

That gives us a new mathematical object for the synthesis:

**An ordered interval exchange equipped with a finite transformation cocycle and an additive relative cocycle, considered up to changes of potential.**

The finite transformation algebra tells us which distinctions persist or synchronise. The ordered geometry tells us where actions can be shared. The additive cocycle tells us which numerical dependencies genuinely accumulate.

Together, these are a much more complete description of the computation than the monoid or BWT alone.


---

## Figures

![Sandwich matrix P: a projective column (left multiplication — column interface; persistent L-coordinate) and a projective row (right multiplication — row interface; persistent R-coordinate).](figures/1538-1.jpg)

*Sandwich matrix P: a projective column (left multiplication — column interface; persistent L-coordinate) and a projective row (right multiplication — row interface; persistent R-coordinate).*

![A byte's phase cycle I, b₁, b₂, b₃, b₄ with edges e₀…e₄: every byte has its own phase cycle but all share the idle state; all e₄ edges have the same projective row.](figures/1538-2.jpg)

*A byte's phase cycle I, b₁, b₂, b₃, b₄ with edges e₀…e₄: every byte has its own phase cycle but all share the idle state; all e₄ edges have the same projective row.*

![BWT, weight and joint partitions: sampling depends on the union of geometrical and observable-action boundaries, not the sum of their run counts — every distinct boundary is paid once.](figures/1538-3.jpg)

*BWT, weight and joint partitions: sampling depends on the union of geometrical and observable-action boundaries, not the sum of their run counts — every distinct boundary is paid once.*
