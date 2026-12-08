# Synthesis — compatible cuts and equivariant clocks

6 December 2026 — conversation prompt and response preserved verbatim. The response's original chat-local verification archive link is retained as part of the transcript; it is not a repository-relative link, and the verification archive itself is not included in this commit.

## Owner prompt

Start again from nothing. Read everything in
docs/journal/2026-12-05-algebra-of-computational-structures/ — both
syntheses and every review — and treat it as settled background: cite
results as lemmas by file, never re-derive or re-litigate them, never
mention who said what or what changed. No preamble, no retrospective.

The open problem, stated as sharply as the record allows:

Rauzy–Veech is first-return induction in a representation where order
keeps refinement additive. Two other admissible section families are now
known, and each fails differently. Hyperplane sections of a linear map
return in at most d+1 affine pieces, because "outside the section" is one
affine condition — but at codimension two the exclusion becomes a
disjunction and the pieces proliferate (return-time classes stop being
affine). Subfield-coset sections survive induction, but only because
their return time is constant, so the induced map is a power of the
original and the real content is a cheap equivariant clock
φ: rows → ℤ/h with φ∘LF = φ + 1.

Find the theory that contains all three.

Method. Work by changing the ambient theory, not by attacking the
induction directly: build the setting until the answers become nearly
tautological, and treat a hard proof as evidence that the framework is
still wrong.

- Category first. Define the category whose objects are labelled
  permutations with output and clock (word-output machines), and whose
  morphisms commute with the transition and respect output and clock.
  Determine whether first-return induction is a functor on it, and
  whether it has an adjoint — the Kakutani tower is the classical
  candidate. If induce ⊣ tower holds, state what it says about cost.

- Relative point of view. Study columns over a base, not columns alone:
  a column relative to a reference column (P = Q∘S as a morphism), a
  column over its clock ℤ/h, a machine over a quotient by a block
  system. Ask which properties are stable under base change — change of
  alphabet by a word morphism, change of block length, change of
  coordinates — and make admissibility of sections a property of
  morphisms, not of objects.

- A topology on sections. Treat admissible sections as opens and
  families whose excursions cover the cycle as covers. Partial
  equivariant clocks should form a sheaf, or should fail to in a named
  way. On overlaps, local clocks differ by locally constant shifts:
  identify the resulting Čech 1-cocycle valued in ℤ/h and prove that a
  global clock exists iff its class vanishes. State what a nonzero
  class costs in dependent reads, and whether it can be computed
  without walking.

- Universal objects. Ask whether the best section family or the best
  clock is representable — a universal object through which every
  admissible one factors — and identify it concretely (the suffix array
  mod h is the obvious candidate; prove or refute that it is universal).

- Moduli. Rauzy classes are the components of a moduli space of
  interval exchanges, on which induction acts. Construct the analogous
  space for the new section families, or show precisely why it does not
  exist.

Intervals, hyperplanes and cosets should each appear as a specialisation
of a single statement in this framework. If one of them doesn't fit,
that failure is the most important result — report it as such.

Specifically:

1. Isolate the invariant. Define precisely what property of a section
   family makes repeated first-return induction stay subadditive in piece
   count. Candidates to test, not to assume: closure of the exclusion
   condition under the map; convexity with respect to some order or
   valuation; compatibility with a block system of the cyclic action;
   existence of a partial equivariant clock. Prove the property suffices,
   and show by explicit counterexample that each weaker candidate fails.

2. Decide whether intervals are special. Either exhibit a section family
   that is neither order-convex nor constant-return-time yet keeps
   additive refinement under repeated induction — with proof — or prove
   that within a stated class of representations no such family exists.

3. Make the clock primary. Formalise partial equivariant clocks on a
   column: defined on a region, cheaply evaluable from row data or
   context, failing at exits. Give the gluing law on overlaps and state
   exactly what a cover by such clocks buys in dependent-read depth.
   Prove the equivalence (or its precise failure) between "cheap clock to
   ℤ/h on a region" and "section with constant return time and cheap
   membership test".

4. Check by computation. Every finite claim — piece counts, bounds,
   counterexamples — must come with code that verifies it exhaustively at
   small size and by sampling at larger size, with the numbers reported.
   Where a computation disagrees with a proof, the proof is wrong.

5. Land it on real columns. End with at most three experiments on
   held-out Wikidata blocks that measure the invariant from (1) or clock
   coverage from (3) directly — coverage of current Open edge work, exit
   rate, and the cost of evaluating membership or phase — each stated so
   that a negative result kills a named direction. Credit nothing that a
   short-period repeat or the existing affine-repeat absorption already
   captures.

Classify each result honestly as new mathematics, new transport of
existing mathematics, or new computational invention, and name the
existing theory wherever one applies.

Register: sprezzatura. Set it down as someone who has already seen it.
Definitions, theorems, proofs, counterexamples, numbers. No adjectives
about your own work. If a section contains no result, cut it.

---

## Assistant response

## 1. The category must retain elapsed time

A timed word-output machine is
\[
M=(X,T,u,a),
\]
where \(X\) is finite, \(T\) is a permutation, \(u:X\to\Sigma^*\) gives the output of a transition, and \(a:X\to\mathbb N_{>0}\) gives its duration in original steps.

For a BWT column, take \(T=\operatorname{std}(L)=LF\), \(u(x)=L_x\), and \(a=1\). The standardisation and necklace lemmas in [standardisation-and-first-return-induction-synthesis.md, §1][std] supply this ground floor, including columns with several cycles.

A phase clock of modulus \(h\) is additional data
\[
\phi:X\longrightarrow \mathbb Z/h,
\qquad
\phi(Tx)-\phi(x)=a(x)\pmod h.
\]
The trivial modulus \(h=1\) is always available. A nontrivial phase need not exist.

A strict morphism
\[
f:(X,T,u,a,\phi)\longrightarrow(Y,S,v,b,\psi)
\]
satisfies
\[
fT=Sf,\qquad vf=u,\qquad bf=a,\qquad \psi f=\phi.
\]

The distinction between duration and phase is necessary. After induction, one transition advances the phase by its accumulated duration. Requiring it to advance by one would exclude variable-return induction and even a constant return of length \(h\) to phase zero.

Let \(A\subseteq X\) be a nonempty section. It is **complete** when it meets every cycle. Write
\[
I_A M=(A,R_A,U_A,a_A)
\]
for the first-return machine of the first-return lemma in [standardisation-and-first-return-induction-synthesis.md, §2][std]. Its output is the excursion word; its duration is the sum of original durations. A global phase restricts to \(A\) and satisfies
\[
\phi(R_Ax)-\phi(x)=a_A(x)\pmod h.
\]

### Proposition 1 — Functoriality requires reflection of sections

Give sectioned machines the strict morphisms satisfying
\[
f^{-1}(B)=A.
\]
Then first-return induction is a functor.

**Proof.** For every \(x\in A\) and every \(j\),
\[
T^j x\in A
\iff
S^j f(x)\in B.
\]
The first positive return indices therefore agree. Equivariance gives the same destination after applying \(f\); preservation of individual outputs and durations gives preservation of their excursion products and sums. Restriction respects identities and composition. ∎

Merely requiring \(f(A)\subseteq B\) fails. On the four-cycle \(T=(0\,1\,2\,3)\), the identity sends \(A=\{0,2\}\) into \(B=X\), but the two induced maps send \(0\) to \(2\) and \(1\), respectively.

The inclusion of a section is usually not a strict transition morphism. It is an **orbit embedding with a roof**:
\[
jR_A(x)=T^{r_A(x)}j(x).
\]
Its decoration includes the entire excursion output and elapsed duration. Computational admissibility will be a property of this decorated embedding and its representation.

Completeness is unnecessary for defining returns from \(A\). It becomes necessary when reconstructing the whole machine: induction forgets cycles not meeting \(A\).

## 2. The tower equivalence, and its boundary

Restrict first to complete sectioned machines with one output letter and one unit of time per transition. Their induced machines have nonempty output words \(w\) and roofs
\[
r(x)=|w(x)|.
\]

For such a machine \(N=(A,R,w,r,\phi)\), define its labelled Kakutani tower by
\[
\operatorname{Tow}(N)
=
\{(x,j):x\in A,\ 0\le j<r(x)\}.
\]
The transition increments \(j\), sending the top floor to \((Rx,0)\). Floor \((x,j)\) emits \(w(x)[j]\), has duration one, and has phase \(\phi(x)+j\). The distinguished section is \(A\times\{0\}\). This is the finite labelled form of the classical tower construction. ([jstage.jst.go.jp](https://www.jstage.jst.go.jp/article/pjab1912/19/10/19_10_635/_article/-char/en?utm_source=chatgpt.com), [web.williams.edu](https://web.williams.edu/Mathematics/csilva/NonsingularET_Apr.pdf?utm_source=chatgpt.com#page=9))

### Theorem 2 — Atomic induction and the labelled tower are inverse equivalences

With section-reflecting morphisms,
\[
I\dashv\operatorname{Tow}
\qquad\text{and}\qquad
\operatorname{Tow}\dashv I.
\]

**Proof.** Induction on the tower’s base recovers \(N\).

Conversely, every state of a machine with complete section \(A\) has a unique expression
\[
T^j x,\qquad x\in A,\quad 0\le j<r_A(x):
\]
choose its most recent section visit. Thus
\[
\theta:\operatorname{Tow}(I_A M)\longrightarrow M,
\qquad
\theta(x,j)=T^j x
\]
is a bijection preserving transition, letter, duration, phase and section. For a section-reflecting morphism \(f\),
\[
f(T^j x)=S^j f(x),
\]
so these isomorphisms are natural. The functors are inverse equivalences and hence adjoint in both directions. ∎

This theorem gives no bound on evaluating \(\theta\) or \(\theta^{-1}\). Evaluating \(T^j x\) may require \(j\) dependent successor reads. Finding the previous section visit may require another traversal. The equivalence reconstructs states; it does not supply inexpensive row coordinates. This is the distinction between a structural decomposition and a locator in [species-structural-algebra.md, §§7 and 10][structural].

### Proposition 3 — Aggregate word-output induction has neither adjoint in general

Allow each original unit-time edge to emit an arbitrary word. Retain only the concatenated return word and the number of original edges. Already with trivial phase, induction between these categories of nonempty finite machines has neither a left nor a right adjoint.

**No right adjoint.** Let \(N\) have one state, output `ab`, and duration \(2\). For every \(q\ge2\), make a \(2q\)-cycle whose even states form the section. Label one two-edge block by
\[
(\texttt{ab},\varepsilon)
\]
and every other block by
\[
(\texttt a,\texttt b).
\]
Every induced edge has output `ab` and duration \(2\), so the induced machine maps to \(N\).

The original sequence of edge-output labels has least period \(2q\), since the label `ab` occurs once. A strict map from this cycle to a finite machine must therefore land on a cycle of length \(2q\). A right adjoint evaluated at \(N\) would need such cycles for arbitrarily large \(q\), which is impossible.

**No left adjoint.** The two sectioned two-cycles labelled \((\texttt a,\texttt b)\) and \((\texttt{ab},\varepsilon)\) both induce to \(N\). A left adjoint would have to map its value at \(N\) strictly to both. Their sets of edge-output labels are disjoint, so no nonempty source can do so. ∎

Retaining the ordered list of constituent edge words and durations restores a tower equivalence. The path-provenance lemma in [algebra-of-forgetting.md][forgetting] identifies the information that aggregation loses.

Thus the tower adjunction is exact on the appropriate category. Its cost content is equally exact: **none of the coordinate conversions is made inexpensive by adjunction alone**.

## 3. Relative machines and guarded local maps

A machine over a base \((Y,S)\) consists of an equivariant map
\[
q:(X,T)\longrightarrow(Y,S),
\]
with output and duration retained upstairs. Morphisms preserve these decorations and commute with \(q\).

This accommodates a clock base, a quotient by a block system, and a reference coordinate system. It does not identify these with every factorisation of permutations.

### A reference factorisation is a different kind of morphism

The block-factorisation lemma gives
\[
P=Q\circ S.
\]
This is a commutative square in the arrow category of sets, with source map \(S\) and target map \(\mathrm{id}\). It is generally not an equivariant morphism of dynamical systems.

Indeed, if this particular \(S\) also intertwined \(P\) and \(Q\), then
\[
SP=QS=P.
\]
Since \(P\) is surjective, \(S=\mathrm{id}\), hence \(P=Q\).

The relative factorisation remains useful. Its iteration must retain the correction at each composition; it cannot be treated as a dynamical quotient.

### Base change has precise limits

If \(C\subseteq Y\) and \(A=q^{-1}(C)\), Proposition 1 gives
\[
qR_A=R_Cq
\]
with equal return indices. Pulling a machine back along another equivariant map \(Y'\to Y\) therefore commutes with induction on pulled-back sections.

The relevant distinctions are:

| Change | What survives |
|---|---|
| Output word morphism \(\mu:\Sigma^*\to\Gamma^*\) | Induction commutes with \(\mu\), keeping original elapsed time. This is the monoid-interpretation lemma of [species-structural-algebra.md, §11][structural]. |
| Coordinate bijection | Transition, section, output and clock transport by conjugation. Costs survive only when the coordinate conversions are inexpensive. |
| Equivariant quotient or fibre product | Induction commutes for inverse-image sections. Output need not descend to the base. |
| Changing the tiling used in \(P=QS\) | The underlying permutation remains the same; the reference and correction change. |
| Replacing \(T\) by \(T^b\) | This is a time change. It can skip intermediate section visits, so it does not generally commute with first return. |
| Applying a word morphism to the column and then standardising again | This is not output relabelling of a fixed machine. Stable ranks depend on alphabet order and multiplicity. |

For the blocking distinction, take \(T=(0\,1\,2)\) and \(A=\{0,1\}\). Then
\[
(I_A T)^2=\mathrm{id},
\qquad
I_A(T^2)=(0\,1).
\]
For the alphabet distinction, reversing the alphabet sends the column `ab`, whose standard permutation is the identity, to `ba`, whose standard permutation is the transposition.

### The common return operation

Underlying local state maps are partial bijections. Restriction and composition place them in the classical theory of inverse semigroups and pseudogroups. Outputs and positive durations decorate their positive paths by a monoid-valued interpretation; they are not inverted when a state map is inverted. ([macs.hw.ac.uk](https://www.macs.hw.ac.uk/~markl/PRIMER2016.pdf?utm_source=chatgpt.com))

The first-return state-elimination lemma gives the guard for return at time \(t\):
\[
D_t
=
B\cap T^{-t}B
\cap
\bigcap_{1\le j<t}T^{-j}(X\setminus B).
\]
On this guard, the arrow is \(T^t\), decorated with its excursion word and duration. This is the guarded form of the Kleene elimination lemma in [standardisation-and-first-return-induction-synthesis.md, §2][std].

All three section families are specialisations of this statement:

| Presentation | How the guards are represented | Source of the bound |
|---|---|---|
| Interval exchanges | Cuts in an ordered domain | Each transported boundary creates at most one new cut |
| Linear map, hyperplane section | Affine equations for each possible first return | The hyperplane lemma gives at most \(d+1\) possible return times |
| Subfield-coset section | One nonempty return-time guard | The field lemma gives a constant return time; transition and output remain linear sequential programs |

The hyperplane and field entries invoke the lemmas in [first-return-induction-synthesis-reviews.md][reviews] and [standardisation-and-first-return-induction-synthesis.md, §5][std]. They need no new derivation.

The common operation exists. A common additive cost theorem for all three presentations does not follow from it.

## 4. The invariant: compatible cuts with nonbranching transport

A split of \(X\) is a bipartition \(A\mid A^c\). Two splits are **compatible** when at least one of
\[
A\cap B,\quad A\cap B^c,\quad A^c\cap B,\quad A^c\cap B^c
\]
is empty.

This is the compatible-split structure underlying Buneman’s tree representation. ([math.canterbury.ac.nz](https://www.math.canterbury.ac.nz/~m.steel/Non_UC/files/research/retractions.pdf?utm_source=chatgpt.com#page=8))

### Proposition 4 — Exact criterion for additive binary refinement

For a family \(\mathcal S\) of splits, the following are equivalent:

1. Every subfamily \(\mathcal F\subseteq\mathcal S\) has at most \(|\mathcal F|+1\) nonempty refinement cells.
2. The splits in \(\mathcal S\) are pairwise compatible.

**Proof.** Two incompatible splits give four nonempty cells, exceeding \(2+1\).

Conversely, fix \(p\in X\) and orient each split by its side not containing \(p\). Compatibility makes these sides laminar: any two are disjoint or one contains the other. Insert them with supersets before subsets. Each newly inserted side lies in a single existing cell and splits at most that cell. Starting with one cell, \(r\) splits create at most \(r+1\) cells. ∎

This classifies binary-cut representations required to control every common refinement. It does not classify arbitrary programs.

Compatibility controls arrangements. A dynamical representation also needs **nonbranching pullback**: transporting a separator must not create many unrelated separators. A finite forest provides a concrete model in which both requirements can be proved together.

### A defect count on an adjacency graph

Let \(G=(X,E)\) be a finite simple graph. For \(M=(T,u,a)\), define
\[
D_G(M)=
\left\{
\{x,y\}\in E:
u(x)\ne u(y)
\ \text{or}\ 
a(x)\ne a(y)
\ \text{or}\ 
\{Tx,Ty\}\notin E
\right\}.
\]
Write \(d_G(M)=|D_G(M)|\).

On the remaining edges,
\[
\{x,y\}\longmapsto\{Tx,Ty\}
\]
is a partial injection on adjacency witnesses.

If \(G\) is a forest with \(c_G\) components, deleting its defective edges gives
\[
K_G(M)=c_G+d_G(M)
\]
connected pieces. Each has constant output and duration, and \(T\) carries it isometrically onto its image. An extra edge between image vertices would create a cycle in the forest.

For \(B\subseteq X\), let
\[
\partial_G B
=
\{\{x,y\}\in E:\text{exactly one of }x,y\text{ lies in }B\},
\]
and let \(c_B\) count the components of \(G[B]\).

### Theorem 5 — Additive composition and repeated induction on forests

For timed word-output permutations on \(G\),
\[
d_G(NM)\le d_G(M)+d_G(N),
\]
and
\[
\boxed{
d_{G[B]}(I_BM)
\le d_G(M)+|\partial_G B|.
}
\]

Consequently, for a forest,
\[
\boxed{
K_G(NM)
\le K_G(M)+K_G(N)-c_G,
}
\]
and
\[
\boxed{
K_{G[B]}(I_BM)
\le
\min\{|B|,\ c_B+d_G(M)+|\partial_G B|\}.
}
\]

For nested sections, the final bound can be taken directly against the original machine:
\[
\boxed{
d_{G[B]}(I_B(I_AM))
\le d_G(M)+|\partial_G B|,
\qquad B\subseteq A.
}
\]

**Proof.** An edge good for \(M\) remains good for \(NM\) whenever its image is good for \(N\). Equal words concatenate equally; equal durations add equally; adjacency is preserved. Hence
\[
D_G(NM)
\subseteq
D_G(M)\cup T_\#^{-1}D_G(N),
\]
where the pullback is restricted to good edges of \(M\). Injectivity of \(T_\#\) proves the composition bound.

For induction, start with an edge of \(G[B]\) that is defective for the return machine. Follow its endpoints simultaneously. Until an obstruction occurs, they remain adjacent and emit equal words and durations. Stop at the first of:

- a defective source edge;
- an image edge crossing \(\partial_G B\);
- an image edge whose endpoints both lie in \(B\).

The third event would give equal return indices, equal excursion outputs and durations, and adjacent destinations. It would make the starting edge good. Therefore every defective return edge encounters one of the first two events.

Charge it to that first defect or boundary edge, retaining the event type. The permutation acts bijectively on unordered pairs. From a charged pair, trace backwards to the most recent pair with both endpoints in \(B\). This recovers the unique starting edge: an earlier simultaneous return would have stopped the forward process. The charge is injective, proving the return bound.

Deleting \(q\) edges from a forest creates exactly \(q\) additional components, giving the piece bounds. The final assertion follows by applying the nested-return lemma from [standardisation-and-first-return-induction-synthesis.md, §2][std]. ∎

This supplies an induction step: cut off selected subtrees, retain the required section, induce, and use the induced forest as the next coordinate geometry. Removing one pendant subtree costs one section-boundary edge. Repeated stages add boundary charges; they do not multiply piece counts.

On a path, the theorem specialises to the interval bounds already established in [standardisation-and-first-return-induction-synthesis.md, §3][std]. Rauzy–Veech retains its own terminal-section selector and renormalisation.

The forest setting belongs to the existing theory of systems of partial isometries. Rips induction and splitting induction already extend interval methods in that setting. The finite labelled edge-count theorem here transports the journal’s boundary argument; it is not an assertion that this finite constructor is the Rips machine. ([ems.press](https://ems.press/content/serial-article-files/29679?utm_source=chatgpt.com), [ems.press](https://ems.press/content/serial-article-files/29742?utm_source=chatgpt.com))

Admissibility now belongs to a **section inclusion with a certificate**: a boundary budget, a transported local-map representation, and evaluable coordinate and output rules. A small formula for \(B\) alone is insufficient. Nor does one graph piece imply a constant-size encoding of an arbitrary subtree isometry.

## 5. Intervals are not the only variable-return geometry

Consider a star with centre \(o\) and three leaves \(p,q,r\). Its connected sections include
\[
\{o,p\},\qquad \{o,q\},\qquad \{o,r\}.
\]
No common linear ordering makes all three intervals: \(o\) would need three neighbours in a linear order.

Thus connected-subtree sections form a family that is not simultaneously order-convex, while Theorem 5 gives additive composition and repeated induction.

An actual BWT example makes the varying returns explicit. Take a tripod with three arms of length \(n\), number its vertices consecutively along the arms after the centre, and use
\[
L=1^{3n}0.
\]
The standardisation lemma identifies its LF map as
\[
T(i)=i+1\bmod(3n+1).
\]
It is one cycle, hence an ordinary primitive cyclic-BWT instance by the necklace lemma.

Retain the centre and arm prefixes of lengths
\[
2\le m_0,m_1,m_2<n.
\]
There are five defective input edges: the last internal edge of each arm and two edges incident to the centre. The section has three boundary edges.

Inside each retained arm, returns have length one except at its tip. The tip return has length
\[
n-m_j+1.
\]
The induced machine again has five defective edges and six pieces. Inducing to shorter prefixes retains the same description.

For
\[
n=1000,\qquad (m_0,m_1,m_2)=(200,400,700),
\]
the verified result is:

| Quantity | Value |
|---|---:|
| Original rows | 3,001 |
| Retained rows | 1,301 |
| Input defects | 5 |
| Section-boundary edges | 3 |
| Return defects | 5 |
| Return pieces | 6 |
| Return times | \(1,301,601,801\) |

The compactness comes from adjacency transport on a branched geometry. Its exceptional outputs are powers of \(1\), with a final literal \(0\) on the last arm. It therefore earns no additional decoder credit beyond the repeat mechanisms in [2026-12-02-affine-repeat-absorption.md][repeat].

### Why the weaker candidates fail

**Convex domains alone.** On \(\{0,\ldots,2m-1\}\), allow the one-piece bijection
\[
f(2j)=j,\qquad f(2j+1)=m+j.
\]
Follow it by the identity emitting \(0\) on the first half and \(1\) on the second. The inputs have one and two convex pieces; the composite output alternates and needs \(2m\) constant-word intervals. The missing property is controlled transport of cuts.

**A block system and a readable clock.** The arbitrary-return clock lemma in [first-return-induction-synthesis-reviews.md][reviews] permits an arbitrary return permutation beneath a free phase coordinate. Consequently neither condition controls return-map complexity.

Output complexity separates independently. On
\[
X=\mathbb Z/2\times[m]^2,
\qquad
T(j,r,c)=(j+1,r,c),
\]
emit \(R_r\) at phase zero and \(C_c\) at phase one. There is a presentation with \(2m\) constant-word pieces. Returning to phase zero emits the \(m^2\) distinct words \(R_rC_c\). A parameter-dependent emitter represents them economically; constant-word pieces do not.

**Closure of exclusions under pullback.** The next example has an exclusion family literally permuted by the map, yet its affine return partition grows exponentially.

**Convexity in some valuation.** The same example’s section is a ball for the prefix ultrametric on its block coordinates. The map does not preserve that geometry. Convexity without compatibility between the geometry and the local maps supplies no additive theorem.

## 6. Codimension two gives an exponential affine obstruction

An affine return branch will mean an affine domain carrying an affine endpoint map, a constant integer roof, and a fixed-length affine output map.

### Theorem 6 — Two hyperplane restrictions can require exponentially many affine branches

For every \(m\ge2\), there is one invertible linear map on \(2m\) bits and a codimension-two section whose return requires at least
\[
\boxed{\left\lceil(3/2)^{m-1}\right\rceil}
\]
affine branches.

**Proof.** Write
\[
V=(\mathbb F_2^2)^m,
\qquad
A(v_0,\ldots,v_{m-1})=(v_1,\ldots,v_{m-1},v_0),
\]
and let
\[
B=\{v_0=0\}.
\]

The return time is \(m\) exactly on
\[
D=\{0\}\times(\mathbb F_2^2\setminus\{0\})^{m-1}.
\]
Each step tests the next block; if every other block is nonzero, the original zero block is the next zero encountered.

Let \(F\subseteq D\) be an affine flat. Its projection onto each noninitial two-bit coordinate is an affine flat avoiding zero, hence has dimension at most one. The direction space of \(F\) injects into the direct sum of these projected direction spaces. Therefore
\[
\dim F\le m-1,
\qquad |F|\le2^{m-1}.
\]
But \(|D|=3^{m-1}\). Every constant-roof branch meeting \(D\) with roof \(m\) lies wholly in \(D\), so at least the displayed number of branches is necessary.

Partition each nonzero two-bit coordinate into an affine line and its remaining point. Cartesian products give an upper bound of \(2^{m-1}\) branches. ∎

This is a lower bound on the **minimal affine partition**, not merely on one itinerary algorithm. Since \(B\) is the intersection of two hyperplanes, the nested-return lemma makes it a two-stage induction obstruction.

The tests \(v_j=0\), and their exclusions \(v_j\ne0\), are permuted by pullback under \(A\). Their closure does not control the cost of expressing their conjunctions as disjoint affine domains.

The smallest displayed witness has basis-image columns
\[
(4,8,1,2),
\]
section \(\{0,4,8,12\}\), and return-time-two class
\[
\{4,8,12\}.
\]
Its affine hull has four elements.

This is also an actual standard-column construction:
\[
L[x]=x\bmod4,\qquad 0\le x<4^m.
\]
The stable-rank lemma identifies LF with the two-bit block rotation. These are extended-BWT columns, generally with several different necklaces.

The representation qualification matters. The guard for \(D\) itself has an \(O(m)\)-size Boolean expression. The theorem is not a circuit lower bound. Affine statements include zero; puncturing zero must be recorded explicitly. The exponential obstruction persists for \(m\ge3\) even if a branch may be an affine flat with the global zero deleted.

### An executable normal form avoids the affine partition

Keep the ambient block rotation in the representation. For
\[
B_S=\{v:v_j=0\text{ for every }j\in S\},
\]
form the zero mask
\[
z_j=[v_j=0].
\]
Then
\[
M_S=\bigwedge_{j\in S}\operatorname{rotr}_m(z,j)
\]
has bit \(t\) set exactly when \(A^t v\in B_S\).

For \(v\in B_S\), bit zero is set. The first set bit in positions \(1,\ldots,m-1\) gives the return time; if there is none, the return time is \(m\). Rotate the packed state by that many blocks and emit the corresponding packed prefix.

The formula is binary morphological erosion on the cyclic group:
\[
Z\ominus S=\{t:t+S\subseteq Z\}.
\]
Its implementation is bit-parallel pattern matching with unspecified positions. ([ir.cwi.nl](https://ir.cwi.nl/pub/5977/5977D.pdf?utm_source=chatgpt.com), [cin.ufpe.br](https://www.cin.ufpe.br/~paguso/courses/if767/bib/Baeza_1992.pdf?utm_source=chatgpt.com))

Nested restrictions combine tests by union. Their descriptor has at most \(|S|+|S'|\) tests, without affine disjointisation. When the state fits a machine word, evaluation uses mask extraction, rotations, Boolean operations, a trailing-zero count and output stores. It performs no successor-table reads.

The power comes from a coordinate-permutation action and bit-parallel testing. It does not follow from linearity alone. Its output periods divide \(m\), so this example also receives no novel Wikidata credit where repeat absorption applies.

The three original families therefore fit one guarded-return operation, but **arbitrary hyperplane flags do not fit its uniformly additive affine presentation**. Changing the guard representation can repair that failure; a clock alone cannot.

## 7. Partial clocks form a torsor sheaf

Use the geometric orbit graph \(\Gamma_T\), with an oriented edge \(x\to Tx\) carrying duration \(a(x)\). Keep distinct directed edges in a two-cycle and retain loops. This graph records the dynamics. It is different from the adjacency forest used to compress coordinates.

Construct an \(h\)-sheeted covering whose lifted edges are
\[
(x,r)\longrightarrow(Tx,r+a(x)),
\qquad r\in\mathbb Z/h.
\]
A partial clock on an open region is a section of this covering. On vertices and included edges, it satisfies the phase equation; exits impose no condition beyond the region.

These sections form a sheaf \(\mathcal C_h\), a torsor under the sheaf of locally constant \(\mathbb Z/h\)-valued functions. This is ordinary torsor descent. ([stacks.math.columbia.edu](https://stacks.math.columbia.edu/tag/03AG?utm_source=chatgpt.com))

Admissible sections themselves are not automatically the opens of a topology: their unions need not remain in the chosen representation class. Their excursions supply paths. A covering used for clock gluing must cover transition constraints as well as vertices.

For example, on a two-cycle with \(h=2\), assigning phase zero to each singleton vertex gives compatible data on the empty overlap, but violates the edge equation. A vertex cover that omits the edges is insufficient.

### Theorem 7 — The clock obstruction is a Čech class

Choose local clocks \(\phi_i\) on an open cover \(U_i\). On overlaps put
\[
c_{ij}=\phi_j-\phi_i.
\]
Then \(c_{ij}\) is locally constant and
\[
c_{ij}+c_{jk}=c_{ik}.
\]
A global clock exists exactly when the class \([c]\) vanishes.

**Proof.** Along any shared edge, both clocks increase by the same duration, so their difference is unchanged. Addition gives the triple-overlap identity.

If \(c_{ij}=b_i-b_j\) for locally constant \(b_i\), then \(\phi_i+b_i\) agree and glue. Conversely, a global clock \(\phi\) gives \(b_i=\phi-\phi_i\), exhibiting the cocycle as a coboundary. ∎

This is the concrete torsor–Čech correspondence for the orbit graph. Shifts may differ between connected components of an overlap. ([stacks.math.columbia.edu](https://stacks.math.columbia.edu/tag/03AV?utm_source=chatgpt.com))

Its holonomy around a cycle \(C\) is
\[
\sum_{x\in C}a(x)\pmod h.
\]
A global phase exists precisely when all these sums vanish: necessity follows by summing the phase equation; sufficiency follows by propagating a chosen phase around each cycle. In unit time, the condition is that \(h\) divide every cycle length.

A nonzero class imposes **no positive lower bound on dependent reads**. The arithmetic rotation
\[
T(x)=x+1\bmod N
\]
needs no successor-table reads even when \(h\nmid N\); a local phase can reset at its known wrap.

For a certified single cycle, the holonomy is already \(N\bmod h\), computable from its size without walking. A zero class can still leave the phase at an arbitrary row expensive to obtain. For unknown multiple cycles, acquiring the required cycle totals is an additional constructor problem.

The sheaf of mathematical clocks glues. A fixed-budget class of clock programs need not: explicit two-entry tables on individual edges can glue to a table requiring an entry for every vertex. The named failure is closure under sheaf gluing in the bounded representation class. Chart selection, overlap shifts and exits remain computational operations.

## 8. What a clock determines, and what it does not

On an invariant unit-time region, a clock
\[
\phi(Tx)=\phi(x)+1
\]
gives a section \(A=\phi^{-1}(0)\) with constant first return \(h\).

Conversely, a complete section with constant first-return time \(h\) gives disjoint tower floors
\[
A,TA,\ldots,T^{h-1}A
\]
covering the region. Assigning phase \(j\) to \(T^jA\) gives the unique clock whose zero fibre is \(A\).

For a partial region, the conclusion is conditional: a proposed \(h\)-step excursion must remain inside the region. A readable field offset does not certify that condition.

The equivalence is about existence. Membership follows from phase by an equality test. Recovering phase from membership asks which tower floor contains the row.

### Proposition 8 — Cheap membership need not give cheap phase

In the successor-walk oracle model, suppose the rows \(0,\ldots,h-1\) and the fact that \(T\) is a single \(h\)-cycle are known. Let \(A=\{0\}\), and start at row \(1\). Membership costs one equality test. Determining phase requires exactly \(h-2\) dependent successor queries in the worst case.

**Proof.** For \(h\ge3\), after \(h-3\) queries returning nonzero rows, two completions remain that put zero at either of the next two positions. They give different phases. After \(h-2\) queries, either zero has appeared or every nonzero row has appeared and zero is forced next. For \(h=2\), the successor is already determined. ∎

This bound concerns consecutive successor queries. It is not a lower bound against arbitrary parallel array reads or preprocessing.

The field-coset example exposes another distinction between interfaces. Put
\[
m=2^e-1,\qquad h=\frac{2^d-1}{m}.
\]
Its cheap group-valued clock is
\[
q(x)=(x/z)^m,
\qquad
q(\alpha x)=\zeta q(x),
\qquad
\zeta=\alpha^m.
\]
The identity fibre is the subfield coset. A numeric phase is
\[
\phi(x)=\log_\zeta q(x).
\]
This identifies an additional operation required by the numeric encoding; it makes no general hardness claim about its parameters. The field return and emitter remain those of the field lemma in [standardisation-and-first-return-induction-synthesis.md, §5][std].

### The universal clock quotient

In finite \(\mathbb Z\)-sets, the functor
\[
X\longmapsto\operatorname{Hom}_{\mathbb Z}(X,\mathbb Z/h)
\]
is represented by the \(h\)-cycle.

More concretely,
\[
\boxed{q_h:X\longrightarrow X/\langle T^h\rangle}
\]
is universal among equivariant maps to systems \(S\) satisfying \(S^h=\mathrm{id}\).

**Proof.** Every such map \(f\) satisfies
\[
f(T^h x)=S^h f(x)=f(x).
\]
It therefore factors uniquely through the \(T^h\)-orbits. The factor is equivariant, and the quotient action has \(h\)-th power equal to the identity. ∎

On an \(N\)-cycle the quotient has \(\gcd(N,h)\) states. When \(h\mid N\), it is the \(h\)-phase quotient, unique after fixing a mark. On a primitive BWT cycle, with the usual suffix-position convention,
\[
\phi(x)=SA(\text{mark})-SA(x)\pmod h.
\]
The sign follows the LF direction.

This proves the relevant universality of suffix-array phase. It does not give an algorithm for acquiring it. Output descends only if it is constant on quotient fibres; the primitive-future lemma in [word-algebra-reconstruction-laws-synthesis.md, §II][laws] excludes a nontrivial exact-output quotient of a primitive labelled cycle.

## 9. Moduli exist; a bounded renormalisation space requires more data

Fix a representation language \(\mathcal R\). Form the groupoid \(\mathcal M_{\mathcal R}\) of represented machines and coordinate isomorphisms transporting their transitions, outputs, clocks, guards and local programs. Taking the union over finite state and program sizes gives a moduli groupoid.

Let \(\mathcal S_{\mathcal R}\) additionally carry a section, its coordinates and an admissibility certificate. Induction is the correspondence
\[
\mathcal M_{\mathcal R}
\ \xleftarrow{\;\text{forget section}\;}
\mathcal S_{\mathcal R}
\ \xrightarrow{\;\text{first return}\;}
\mathcal M_{\mathcal R},
\]
where the right arrow is restricted to certificates whose result belongs to \(\mathcal R\).

An isomorphism-equivariant section selector turns this correspondence into a dynamical map. Such a selector is extra structure.

There is no natural proper nonempty section selector on all unmarked machines. On a homogeneous cycle, every power of \(T\) is an automorphism. A natural selected section must be invariant under this transitive action, hence is either empty or the whole cycle. A mark permits the singleton section, but does not make its return word or coordinates inexpensive.

The representation strata behave differently:

- Interval parameters carry the Rauzy selector and the established return theorem. Their geometric relation to strata of differentials includes marking data; extended Rauzy classes correspond to the unmarked connected components. ([arxiv.org](https://arxiv.org/pdf/0904.3826?utm_source=chatgpt.com))
- The globally linear stratum is not closed under hyperplane induction, by the hyperplane counterexample lemma in [first-return-induction-synthesis-reviews.md][reviews].
- Enlarging it to affine branches restores semantic closure, but Theorem 6 prevents a uniformly additive branch budget.
- Subfield-coset presentations remain closed along divisor chains by the field lemma.
- Forest presentations remain controlled by Theorem 5.
- The mask presentation remains closed under nested coordinate tests because it retains its ambient rotation and guard program.

There is therefore no obstruction to constructing a moduli groupoid. The obstruction is to obtaining a specified invariant family with controlled representation and acquisition costs.

The universal clock quotient also supplies no universal *best* section. The whole state set makes induction trivial while retaining every edge. A singleton minimises retained states while potentially maximising acquisition and spelling work. “Best” requires a cost order on presentations and constructors.

The categorical, forest, affine-obstruction and clock results here are offered as **new transports of existing mathematics**. The mask kernel is an executable transport of existing cyclic bitset operations. Their statements and proofs do not depend on a claim of literature priority.

## 10. The computational contract

A useful local certificate must provide
\[
(\text{membership/phase},\ \text{first hit},\ \text{destination},\ \text{emitted word},\ \text{exit adapter}).
\]
A clock supplies part of this tuple. A separator theorem bounds part of its representation. Neither supplies the whole tuple.

Suppose one decoding lane is partitioned into residual baseline edges and certified macro-excursions. If residual edges require \(r\) dependent reads and macro-excursion \(i\), including its dispatch and adapters, requires depth \(d_i\), then
\[
D_{\mathrm{use}}\le r+\sum_i d_i.
\]
Independent lanes combine by the maximum of their lane depths, with shared dispatch and assembly dependencies charged separately.

Current Open already stores explicit retained edges and fixed-word dictionary codes, uses materialised spellings, contracts same-partner spirals, and overlaps independent emission lanes. Those are the baseline operations described in [src/open.rs][open], [src/open/endpoint.rs][endpoint] and [src/open/lanes.rs][lanes].

Consequently:

- A new forest certificate must pay for constructing its geometry, local maps and return words.
- A context clock must pay for obtaining its context, recognising exits and converting coordinates.
- A generated excursion must replace baseline Open edge work, rather than merely represent many raw LF steps already absorbed into one Open edge.
- A constructor that learns its endpoints or phases by walking must charge that walk.
- A phase cover does not by itself supply independent starting rows or output positions.

The entropy lemma in [standardisation-and-first-return-induction-synthesis.md, §6][std] remains the applicable information bound. It does not turn description entropy into a lower bound on dependent-read depth.

The new executable operation is a guarded return evaluated from an accessible register coordinate, with its output generated directly. The finite examples establish that operation. They do not establish additional profitable coverage on Wikidata after existing repeat handling.

## 11. Executed finite checks

The complete code, fixed seeds, matrix parameters and JSON receipts are in [](sandbox:/workspace/scratch/0c294a59a4d0/first-return-verification.zip). It uses the Python standard library; `python run_checks.py` reproduces the suites.

All assertions passed.

| Claim | Exhaustive checks | Larger checks |
|---|---:|---:|
| Graph return bound and injective charging | 371,378 cases through four states | 6,000 |
| Forest nested induction | 954,946 cases through four states | 2,000 |
| Composition bound | 18,564 cases through three states | 2,000 |
| Compatible-split criterion | All 32,907 split families through five points | 1,000 |
| Atomic labelled tower equivalence | 64,722 cases through five states | 2,000 tower/clock cases |
| Section-reflecting labelled morphisms | 2,666 cases | Included in larger construction checks |
| Membership–phase separation | All 5,913 cycles for \(2\le h\le8\) | 400 indistinguishable-completion pairs |
| Four-bit hyperplane lemma | 302,400 matrix/section pairs | Linear samples at 8, 12 and 16 bits |
| Four-bit codimension-two sections | 705,600 matrix/section pairs | 48 linear cases across codimensions 1–4 |
| Affine projection bound | All 11, 307 and 26,387 affine flats in dimensions 2, 4 and 6 | 2,000 affine-flat tests and 1,000 return states |
| Mask return kernel | 2,541 direct and 5,425 nested returns | 1,000 |
| Tripod sections, both labellings | 450 cases | 200 |

The relative suite additionally checks 8,811 quotient-section cases, 2,788 fibre-product cases and 8,905 coordinate-conjugacy cases, with larger seeded samples. Unit and weighted clock existence were checked against 555,971 and 140,996 phase assignments respectively.

For the stable-column block rotation, all **21,844 rows** of the columns with \(m=1,\ldots,7\) were checked using independent cumulative counts and occurrence ranks. Another 1,000 larger symbolic-rank instances were checked without materialising those columns.

The four-bit hyperplane checks found maximum return time **5**, but maximum number of nonempty return-time classes **4**. These are different measured quantities. Among the codimension-two cases, **80,640** had a nonaffine return-time class.

One seeded sixteen-bit matrix gave:

| Codimension | Section size, including zero | Return-time classes | Affine itinerary classes |
|---:|---:|---:|---:|
| 1 | 32,768 | 16 | 16 |
| 2 | 16,384 | 29 | 2,875 |
| 3 | 8,192 | 35 | 5,202 |
| 4 | 4,096 | 35 | 3,511 |

These itinerary counts describe that presentation, not minimal affine partitions. Theorem 6 supplies a separate minimal-piece lower bound. Its formula gives lower bounds **18** at \(m=8\) and **287,627** at \(m=32\).

## 12. Three held-out experiments

These are specified experiments; the reported computations above are finite verification, not Wikidata measurements. Use the frozen held-out split recorded in [open-selective-contraction/RESULTS.md][heldout]. Freeze candidate grammars, charts and budgets before examining the held-out results.

In every experiment, remove credit for short-period repeats and regions already captured by affine-repeat absorption. Measure coverage in **current Open edge work**, together with exit frequency and the cost of membership or phase evaluation.

### 1. Context clocks with exact transport and emission

Test a fixed catalogue of field formats: timestamp layouts and interior numeric contexts, including contexts preceded by a digit. Do not assume equal multiplicities or that a field offset determines a row destination.

For each candidate, record separately:

- rows whose phase is determined by the permitted context;
- excursions for which an exact first hit, endpoint and complete output are generated;
- exits per accepted excursion;
- dependent reads and arithmetic needed to obtain context, evaluate phase and adapt coordinates.

The decoder may establish truth as an oracle. The candidate receives no construction credit for phases, endpoints or words copied from that oracle.

Credit an arc only for baseline Open edges it actually replaces. Splitting an existing Open word requires a paid locator and splice.

**Rejection rule:** if exact jump-and-emitter coverage cannot repay even oracle-priced entry, exit and phase costs, reject the **fixed-format context-clock kernel**. High phase coverage with little executable coverage is a negative result for that kernel.

### 2. A fixed forest-separator census

On retained Open coordinates, compare the path geometry with a frozen catalogue of arithmetically specified forests: bounded branched-strip charts and binary-heap charts. Their edges must be specified without learning an orbit ordering from a walk.

For each candidate and two or more nested section cuts, measure
\[
d_G(M),\qquad |\partial_G B|,\qquad c_B,\qquad K_G(I_BM),
\]
alongside actual constructor events, map-description size, membership cost and covered Open work.

A small piece count receives no credit if the local subtree maps require a row-sized lookup table. Require an evaluable local rule and charge its coordinate conversions.

**Rejection rule:** if every predeclared chart has too many defects, too much boundary, or too little non-repeat edge coverage to support a profitable consumer even with free certificates, reject the **specified forest-chart representation family**. This directly tests the invariant of Theorem 5.

### 3. Free-certificate consumption, then paid acquisition

Take a survivor from the first two experiments.

First supply its certificates for free and measure its consumer against the matched current Open implementation. Include membership, phase, generated output, coordinate adaptation, exits and fallback. Record dependent-read depth on the actual lane dependency graph.

If that consumer loses, reject the kernel.

For a surviving consumer, acquire its certificate from the actual column-producing path. Charge failed recognitions, verification, compilation, temporary structures, exceptions and every dependent walk used to discover coordinates.

The acceptance condition is
\[
C_{\mathrm{recognise}}
+C_{\mathrm{verify}}
+C_{\mathrm{compile}}
+C_{\mathrm{adapt}}
+E_{\mathrm{new}}
<
C_{\mathrm{Open}}+E_{\mathrm{Open}},
\]
with exact output and a measured reduction in the dependent-read work being replaced.

**Rejection rule:** if acquisition consumes the consumer saving, reject that constructor. If paying for phase, coordinates or exits removes the saving, reject that application of the representation.

[std]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md
[reviews]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/docs/journal/2026-12-05-algebra-of-computational-structures/first-return-induction-synthesis-reviews.md
[laws]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/docs/journal/2026-12-05-algebra-of-computational-structures/word-algebra-reconstruction-laws-synthesis.md
[structural]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/docs/journal/2026-12-05-algebra-of-computational-structures/species-structural-algebra.md
[forgetting]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/docs/journal/2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md
[repeat]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/frontier/atlas/products/2026-12-02-affine-repeat-absorption.md
[open]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/src/open.rs
[endpoint]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/src/open/endpoint.rs
[lanes]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/src/open/lanes.rs
[heldout]: https://github.com/lmmx/mibz2/blob/1730ef6ee0d5b75b974a95894002ea82f07962d9/research/composition-probes/open-selective-contraction/RESULTS.md
