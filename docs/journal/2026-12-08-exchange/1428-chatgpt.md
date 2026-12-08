# 14:28 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`rle1_floor_convexity.py`](../2026-12-08-routing-and-spelling/rle1_floor_convexity.py)

---

The proposed split does not recover the whole RLE1 evaluation. There is a stronger obstruction than the Z family, and it leads to a surprisingly exact classification of the floor-convex quotient.

For the actual RLE1 state-and-length evaluation, rather than its redundant stored normal form, I obtain the following result:
On the complete byte alphabet, at every depth \(d\geq8\), the finest convex coarsening of the state-and-length evaluation has exactly 513 classes. The first 256 words are singleton classes, the last 256 words are singleton classes, and every other word belongs to one enormous interval class.

This is the finest quotient when the floor depth is available. Requiring a single quotient of the evaluation monoid without access to depth can only make it coarser.

In particular, the largest available floor-convex quotient does not preserve even the first byte on the interior of a sufficiently deep floor.

This is quite different from what we expected. It is also mathematically useful: it tells us that the head information we want to exploit geometrically is not necessarily a quotient of the semantic evaluation at all. It may have to be retained as an independent observation.
1. The direction of convexification matters
We now have two different canonical constructions.
Construction	Operation on the evaluation fibres	Objective
Convex refinement \(\chi\)	Split nonconvex fibres	Preserve the evaluation
Convex quotient \(\varphi_{\mathrm{conv}}\)	Merge interleaving fibres	Preserve interval geometry

They go in opposite directions.

The first pays for geometry by retaining more distinctions. The second obtains geometry by forgetting distinctions.

For the second, there is a simple universal construction. On a finite ordered family, let
\[
I_v=[\min\varphi^{-1}(v),\max\varphi^{-1}(v)]
\]

be the interval hull of each evaluation fibre.

The connected components of the overlapping interval hulls give the finest convex coarsening.
Convexity forces every word inside a fibre's hull into the same quotient class. Overlapping hulls propagate these identifications.
The proof is immediate from convexity: any convex quotient retaining equality of the original evaluations must identify everything inside each hull, and therefore everything inside each connected union of hulls. Conversely, those unions themselves form a convex partition.

There is also an algebraic consequence.

If we take this construction separately on every length, the resulting length-preserving equivalence is a two-sided congruence.

Indeed, concatenating a fixed prefix or suffix preserves lexicographic order between equal-length words. It preserves equality of their original monoid evaluations as well. Every forced interval identification therefore remains valid after either extension.

So the length-graded convex quotient is not merely a geometrical partition. It is a canonical composable evaluation.
2. First solve the literal finite RLE1 tag
Let the alphabet have \(q\geq2\) letters, with minimum \(a\) and maximum \(z\).

Consider the stored finite tag
\[
T(w)=(b,m\bmod5,A,B),
\]

including the homogeneous-word distinction, but excluding the two length counters.

Theorem. For every complete floor of depth \(d\geq7\), the finest convex quotient of \(T\) has exactly \(q+2\) classes:
- The singleton homogeneous word \(a^d\).
- All remaining words beginning with \(a\).
- One class for each intermediate first letter.
- All remaining words beginning with \(z\).
- The singleton homogeneous word \(z^d\).
Finite-tag convex quotient

Proof
For an intermediate first letter \(b\), the words
\[
ba^{d-1},\qquad bz^5a^{d-6}
\]

have identical finite tags.

The inserted five-letter internal run acts as the identity on the selectors, and the trailing-run lengths differ by five.

Similarly,
\[
bz^{d-1},\qquad ba^5z^{d-6}
\]

have identical tags.

The two interval hulls overlap and together span the entire first-letter bucket of \(b\).

At the minimum and maximum letters, use the identities between the tags of
\[
b^m c^{d-m}
\quad\text{and}\quad
b^{m-5}c^{d-m+5},
\qquad 6\leq m\leq d-1.
\]

These overlapping intervals connect the broken words in each extreme bucket. Varying \(c\) connects the extremes of that bucket.

The two homogeneous endpoints cannot be absorbed: their tags are distinguished from every broken word, and they lie at the extreme ends of the floor.

Finally, different first-letter buckets cannot be forced together, because the stored tag explicitly retains the first letter. ∎

For the byte alphabet, this gives 258 classes.

Claude's expectation that the first byte survives is therefore exactly correct for the literal finite tag. But no nontrivial head-run residue survives inside the ordinary buckets.
3. The stronger theorem for the actual state-and-length function
Now remove the redundant metadata and consider only what RLE1 does:
\[
E_w(s)=\bigl(\delta_w(s),L_w(s)\bigr).
\]

Two words are equivalent when they produce the same exit state and emitted length for every possible entering state.

The critical observation is that the literal stored tag is not always recoverable from \(E_w\). In particular, the first byte can become observationally invisible.

This causes the different first-letter buckets to collapse together.
A certificate requiring just six words
Write
\[
a=0,\qquad b=1,\qquad c=254,\qquad z=255.
\]

The following three pairs of eight-byte words have identical state-and-length functions within each pair:
Left endpoint	Right endpoint
aaaaaaba	abzzzzaa
abaaaazc	zzzzzazc
zcaaaazz	zzzzzzcz

I checked each equality against all 1,025 entering states of the full byte-alphabet RLE1 automaton.

The three interval hulls overlap.
Depth-eight convex-collapse certificate
Schematic, not to scale. Three exact semantic equalities suffice to identify almost the entire depth-eight floor under convex coarsening.
The first left endpoint is
\[
0^6\,1\,0,
\]

which is precisely the 257th word of the complete byte floor.

The final right endpoint is
\[
255^6\,254\,255,
\]

which is precisely the word immediately preceding the final 256 words.

Thus three equalities force the entire central interval to collapse.
Lifting the result to every greater depth
Let
\[
C_d=
[\,0^{d-2}1\,0,\;
255^{d-2}254\,255\,].
\]

Suppose \(C_d\) has already collapsed into one class.

By compatibility with extension, each of the following families must also have one quotient value on the next floor:
\[
0C_d,\qquad C_d0,\qquad 255C_d.
\]

Their convex hulls overlap. The first begins at the required left endpoint of \(C_{d+1}\), and the last finishes at its required right endpoint.

Consequently, \(C_{d+1}\) must collapse.

Induction from our eight-byte certificate proves the result at every depth \(d\geq8\).
4. Why the 512 exceptional words survive
It remains to prove that the central interval cannot swallow the extremal words.

This uses a particularly useful invariant of the RLE1 counting automaton.

Let \(p(s)\in\{0,1,2,3,4\}\) be the phase of state \(s\), with idle having phase zero. During the evaluation of a word of length \(d\), let \(C\) count bytes consumed as repetition counts.

Then
\[
d+p(s_{\mathrm{in}})-p(s_{\mathrm{out}})
=5C+R,
\]

where \(R\geq0\) is the sum of the phase losses caused by changing literal bytes before reaching the pending-count state.

This follows directly from the transition rules:
- An ordinary same-byte literal advances the phase by one.
- A count advances the phase by one modulo five.
- A changed literal can lose accumulated phase.
The emitted length is
\[
L=d+\sum_{\text{count bytes }x}(x-1).
\]

These two identities allow us to recognise the extremal words from their semantic evaluations alone.

Consider
\[
w=b^{d-1}c,\qquad b\in\{0,255\},\quad c\ne b.
\]

Choose two entering phases so that one track reads the final \(c\) as a literal and the other reads it as a count. Both tracks lose no phase before that final byte.

Because \(b\) is an extremal numerical byte, the two tracks attain their respective minimum or maximum possible emitted lengths, subject to their entering and exiting phases and the final byte.

Any equal-length word with the same evaluation must attain those same extrema.

That forces:
1. The maximum possible number of count operations on both tracks.
2. Zero phase loss.
3. Every count byte before the final position to equal \(b\).
The two tracks' count positions are offset by one modulo five. Each four-literal segment on one track therefore contains a count position from the other track. Since zero phase loss requires those literals to agree, all the preceding literals must also equal \(b\).

The only possible word is \(b^{d-1}c\) itself.

The two homogeneous endpoint words are also uniquely determined: their exit transformations have rank five, whereas every word containing a break has rank at most two.

Hence all 512 exceptional words are singleton semantic fibres. Since they occur at the two ends of the floor, none can be forced into another class by convexification.

This completes the theorem.
Exact state-and-length convex quotient, \(d\geq8\)
Left singletons256

Interior classes1

Right singletons256



Words belonging to the single central class\(256^d-512\)

There is an additional ungraded consequence. The eight-byte word 00122210 and the nine-byte word 000000010 have identical full semantic evaluations. Both lie in their respective central classes.

Appending an arbitrary common suffix preserves that equality and keeps both words central.

Thus any single quotient of the evaluation monoid that does not have access to depth must identify the central classes across all depths \(d\geq8\).

I have not completely classified the remaining cross-depth identifications of exceptional values. The exact 513-class theorem is the length-aware classification; the ungraded quotient can only identify still more values.
5. The decisive answer: what is neither convex nor frozen?
This is where I think the most important discovery lies.

I have found five eight-byte words for which all the following quantities agree:
- First byte \(b=1\).
- Trailing run \(1^1\).
- Both exit tracks \(A=B=(1,1)\).
- Both length counters \(N=8,\ D=-1\).
- The finest floor-convex quotient.
Nevertheless, their evaluations are all distinct.
The five-way residual obstruction
Word	Head residue	Five entering-case lengths
11111001	0	8 8 8 8 7
10222121	1	8 8 8 7 8
11022201	2	8 8 7 8 8
11102221	3	8 7 8 8 8
11110221	4	7 8 8 8 8

All five words are already synchronised. Only the head-run residue distinguishes which entering case emits one fewer byte.
Notice that these witnesses do not exploit the surviving rank-two selector group. The two tracks have merged completely.

Moreover, the words cannot be separated even if we convexify the full stored normal form, retaining the first byte and both counters as part of the original observation.

All five lie strictly between

10111122

and

12222202.

Those two endpoints have identical full stored normal forms:
\[
(1,1,(2,1),(2,1);9,-1).
\]

So convexity forces all five witnesses into the same class under that stronger observation too.

This establishes the following lower bound.
Even after supplying the first byte, both genuine length counters, the trailing run, the frozen exit and the entire convex quotient, an exact RLE1 evaluator still needs a five-way distinction.

That is \(\log_2 5\) bits of distinguishable information, or three bits in a fixed-width binary representation.

And we know precisely what this residue is:
\[
\boxed{m\bmod5.}
\]

It is neither frozen nor recoverable from the convex quotient.
6. The representation actually has three components
Claude suggested a two-sided decomposition:
- Geometry for newer information.
- Frozen lineage information for older information.
The mathematics has produced a third component.
Geometrical coordinates

Distinctions available from the ordered floor, such as the current letter bucket.
Shared across intervals.
Active algebraic coordinates

The head-run phase \(m\bmod5\), together with the state needed for exact counter updates.
Changes under acquisition. Cannot be eliminated by convexification or synchronisation.
Persistent lineage coordinates

The tail information, including the common exit after the two tracks merge.
Can become invariant under every later prepend.

The head phase is especially interesting because it is cheap to update despite its poor geometry.

Under a same-byte prepend, it advances modulo five. When the head byte changes, it resets to one.

This is a tiny active automaton. It need not be geometrically convex to be computationally inexpensive.

We have therefore located three genuinely different kinds of information:
Information	Can it be shared geometrically?	Can it freeze?
Current letter bucket	Yes	Generally no
Head-run phase	Not generally	No
Synchronised tail exit	Not generally	Yes

The middle row is precisely the missing part of the proposed decomposition.
A distinction that changes the computational question
The current letter is already available through LF's routing structure. Yet the actual RLE1 semantic quotient can forget that letter entirely.

This shows why restricting ourselves to quotients of the target evaluation is insufficient as a theory of economical evaluation.

An auxiliary observation can retain information that the final evaluation does not determine, but which nevertheless makes computing that evaluation cheaper.

In mathematical terms, we should permit a jointly informative representation
\[
w\longmapsto (O(w),P(w)),
\]

where \(O\) is an already-paid geometrical observation and \(P\) is additional algebraic payload.

The requirement is that \(E\) factor through the pair. Neither coordinate individually needs to be a quotient of \(E\).

This is a stronger formulation of our original observation–evaluation problem.
7. Verification and a note on ambiguity
I implemented a standalone checker covering the equality certificates, the extremal-floor classification on smaller alphabets, the literal finite-tag classification and the five-way residual witness.
Finite-tag word checks

521,528

Semantic floor word checks

486,445

Full-domain sparse-summary checks

300


All checks passed.


Reference checker — RLE1 floor-convexity⁠

The full byte-alphabet theorem uses the finite certificates and the proofs above; I did not enumerate the \(256^8\) words.

On the Weber–Seidl observation, I agree with the connection to automata ambiguity. One qualification is that exponential path counts can carry polynomial prefactors and periodic dependence on depth. Thus \(\rho\) describes the exponential growth rate, but a more precise asymptotic can require additional invariants. Your proposed \(\alpha\) is a meaningful exponent without necessarily exhausting the growth classification.
8. What I would put at the centre of the synthesis
I would not now characterise the builder as a canonical decomposition into convex head and frozen tail.

The more interesting result is that such a decomposition is insufficient, and we can prove precisely why.

The ordered geometry exposes certain observations. The minimal ideal freezes certain algebraic coordinates. Between them remains an active transformation system, whose information can be essential even after both those constructions have done everything they can.

For RLE1, we have located an explicit five-element residual distinction, realised by the head-run phase.

This connects our three research directions quite directly:
- Word algebra: the ordered geometry and its canonical convex quotients.
- Automata theory: active and persistent transformation coordinates, and their minimal residual information.
- Computational synthesis: exploiting observations already supplied by acquisition, rather than insisting on recovering every useful coordinate from the target evaluation.
I think the important conceptual leap is that we have moved beyond asking which information can be forgotten.

We can now ask which information must remain active, which can become persistent, and which need never be acquired explicitly because the geometry already supplies it.

The mathematics is proved and checked within the stated models. No performance claims, corpus measurements or repository changes have been made in this turn.


---

## Figures

![Fibre interval hulls: convexity forces every word inside a fibre's hull into one quotient class; overlapping hulls propagate.](figures/1428-1.jpg)

*Fibre interval hulls: convexity forces every word inside a fibre's hull into one quotient class; overlapping hulls propagate.*

![Finite-tag convex quotient: a^d, first-letter buckets a…, b…, c…, z…, z^d. First-letter buckets survive; head phases do not.](figures/1428-2.jpg)

*Finite-tag convex quotient: a^d, first-letter buckets a…, b…, c…, z…, z^d. First-letter buckets survive; head phases do not.*

![Depth-eight convex-collapse certificate: three exact semantic equalities force the entire interior into one class.](figures/1428-3.jpg)

*Depth-eight convex-collapse certificate: three exact semantic equalities force the entire interior into one class.*

![The five-way residual obstruction: words 11111001, 10222121, 11022201, 11102221, 11110221 with head residues 0–4; the short entering case moves with the residue.](figures/1428-4.jpg)

*The five-way residual obstruction: words 11111001, 10222121, 11022201, 11102221, 11110221 with head residues 0–4; the short entering case moves with the residue.*
