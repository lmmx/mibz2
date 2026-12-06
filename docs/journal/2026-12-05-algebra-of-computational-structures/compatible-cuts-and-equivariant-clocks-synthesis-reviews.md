# Reviews of compatible cuts and equivariant clocks, and the derived-BWT experiment discussion

6 December 2026 — owner-supplied conversation transcript, preserved verbatim, including the intervening commit reports. The discussion concerns [the compatible cuts and equivariant clocks synthesis](https://github.com/lmmx/mibz2/blob/8ada2f4dc89223be98aacb0b05ab420f84d4d685/docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md) and the successive revisions of [the context-sections derived-BWT experiment specification](https://github.com/lmmx/mibz2/blob/ea8847b0263064f444e68ab1c7da3e813be96c28/docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md). The four intervening commits (0ff0625, d78fc07, b3e0fd8, ea8847b) develop that specification rather than archive the conversation; the specification is not duplicated or modified here. The mathematical and computational assertions, predictions and proposed tests below are those of the supplied speakers; this archive is not an independent verification, experiment result or commissioning instruction.

---

Dot says:

Clocks still aren’t enough. Even a free, globally correct clock only tells you **when** you’ll return, not **where** you’ll land or **what bytes** you’ll emit.

Take a machine whose rows are `(phase, state)`. The phase ticks from 0 to h−1. At the wrap, the machine applies any permutation it likes to the state. Every return to phase 0 takes exactly h steps, and the clock is trivial to read, but the return map can still be any cycle at all. Gluing local clocks perfectly doesn’t change that.

So I’d judge the answer to your prompt by whether it keeps those jobs separate. **The clock can tell you when a jump is available; the representation has to make the jump and its exact output cheap.** On Wikidata, high clock coverage with little actual traversal replaced would be a negative result, not a near miss.

—-

Claude says:

# Review: compatible cuts and equivariant clocks

## Verdict

This is the most honest synthesis so far, and most of its proofs are correct. It still doesn't answer the question it was set. The only thing tying intervals, hyperplanes and cosets together is the first-return guard formula, and that is a definition, not a theorem. The one cost theorem, the forest theorem, covers the path case and nothing else. The other two families fall outside the paper's own invariant. The commission said that a non-fitting family would be the most important result, and the response mentions this only in passing.

The response also proves its own hardest theorem (Theorem 6) and then fails to read it the way the method required. Two pages later it bypasses the theorem with bit masks and never draws the conclusion. The categorical, sheaf and moduli sections answer the commission's bullet points one by one, and none of them changes what can be proved about cost. That follows the order of the checklist, not the structure of the mathematics.

## What is correct (independently checked)

- **Proposition 1** (functoriality needs section-reflecting morphisms) is correct, and so is its counterexample.
- **Theorem 2** (labelled tower and induction are inverse equivalences) is correct, and it is classical.
- **Proposition 3** (aggregated outputs admit no adjoint) is correct: both the period argument and the disjoint-labels argument hold. It is of low value.
- **The non-equivariance of P = Q∘S** is correct, and it is useful. It refutes the commission's own suggestion that this factorisation is a morphism.
- **The base-change table** is correct. I checked the blocking example: (I_A T)² = id, and I_A(T²) = (0 1).
- **Proposition 4** is correct (the compatible-split criterion, with the laminar-insertion proof).
- **Theorem 5** is correct. I traced every case of the charging argument: the event order, the case of a defective edge inside B at t > 0, and backward injectivity.
- **Theorem 6** is correct. The block rotation, the flat-dimension bound via coordinate projections, and |D| = 3^{m−1} all hold. The stated bounds of 18 at m = 8 and 287,627 at m = 32 are right. The rotation also checks out as a column: L[x] = x mod 4 gives P(x) = c·4^{m−1} + ⌊x/4⌋.
- **The Čech gluing statement, Proposition 8 and the universal quotient X/⟨T^h⟩** are correct, but trivial (see §4).

**The verification archive can't be inspected.** The link points to `sandbox:/workspace/...`, which exists only inside the chat that produced it. Every verification table in §11 is therefore an unverifiable claim. The code has to be committed to the repository next to the synthesis.

## 1. The invariant is neither necessary nor unifying, and the response doesn't say so

Proposition 4 makes compatibility of splits the exact criterion for additive refinement. Now take two distinct hyperplanes in F₂ᵈ with d ≥ 2. All four of their cells are nonempty, so every pair of hyperplane splits is incompatible. The hyperplane family lies wholly outside the invariant. Yet a single hyperplane induction returns in at most d+1 pieces, by a recurrence argument that never mentions cuts. Coset sections are outside the invariant too: they stay cheap because the return time is constant.

So the invariant isn't necessary for cheap induction. The paper offers it as the answer to point 1 while its own examples contradict it. The honest statement would be: *at least two unrelated mechanisms are at work, transport of separators and bounded algebraic recurrence, and this framework unifies neither.* That should have been the headline result.

## 2. Theorem 6 was a sign that the framework was wrong

The method said to treat a hard proof as evidence that the framework is wrong. Theorem 6 was exactly that sign. It shows that *disjoint affine guards in the original coordinates* are the wrong representation. It doesn't show that codimension two is hard. The fix is a change of ambient space.

**Lift to the space of low-degree polynomials.** Let B = {ℓ₁ = … = ℓ_k = 0} be a codimension-k linear section of an invertible linear map A on F₂ᵈ. Its indicator is 1_B = ∏(1+ℓᵢ), a Boolean polynomial of degree at most k. Pulling back by A preserves degree, so A acts linearly and invertibly on the space of polynomials of degree ≤ k, which has dimension

  D = Σ_{i≤k} C(d, i)

(this space is the Reed–Muller code RM(k, d)). In the coordinates given by monomials, 1_B is one affine functional. **A codimension-k section is therefore an affine hyperplane section of the degree-k lift.** The hyperplane lemma from the reviews applies unchanged with d replaced by D:

- the sequence t ↦ 1_B(Aᵗx) is a linear recurring sequence of order at most D;
- the return time is at most D;
- each return-time class is cut out by affine conditions in the lifted coordinates.

This is the classical bound for nonlinear filter generators in stream-cipher theory, Key's bound (1976). It was not derived here.

**I checked it numerically.** I took random invertible maps with d ∈ {6, 8, 10} and k ∈ {1, 2, 3}, 40 maps and 60 starting states per (d, k). The bound held in every case. Berlekamp–Massey linear complexity reached D exactly, for example 56 at d = 10, k = 2, and 176 at d = 10, k = 3. The bound is tight.

The consequence for Theorem 6's own example: at m = 32 (d = 64, k = 2), the lift has D = 1 + 64 + 2016 = 2,081 coordinates. That replaces 287,627 affine pieces with a hyperplane section of a 2,081-bit linear register. What looked like an exponential obstruction comes from the choice of representation, and changing the ambient space makes it polynomial.

This also exposes a misfiling. §5 lists "closure of exclusions under pullback" as a *failed* candidate. But that closure is exactly what makes both the lift and the §6 mask kernel work. Pulling the test family back along the dynamics generates a finite-rank structure, and first return is computed inside that structure. The candidate was the right one. It failed only because it was tested in the wrong representation.

## 3. The trees are imposed on the rows, not found in the data

Theorem 5 is right, but the forest G is something you choose, and nothing in a BWT supplies it. The tripod example is the rotation i ↦ i+1 with its rows arbitrarily relabelled onto a tripod. With row order as the geometry it is a single interval. It shows that trees are allowed, not that they occur.

The response also leaves out the part of Question 2 that decides cost. On a path, a partial isometry is a translation or a reflection: one parameter, with coordinates that come free from the array index. On a tree, an isometry between subtrees is a tree isomorphism, and that has no constant-size description. The response states this ("one graph piece does not imply a constant-size encoding") but doesn't draw the conclusion. The answer to Question 2 should have been stated outright:

> **Combinatorially, intervals are not special: compatible separators, which is to say trees (Buneman), suffice for additive refinement. Computationally, they are special: paths are the trees whose partial isometries take one parameter and whose coordinates cost nothing.**

**The tree structure that matters lives in the language, and there is an established theory of it.** A word is dendric when its *extension graph* is a tree. That is the bipartite graph of left and right letters, with an edge a–b whenever awb occurs in the language. Dendric shift spaces generalise both codings of regular interval exchanges and episturmian shift spaces. Three results matter here:

- **Return Theorem.** In a minimal dendric shift space, every set of return words is a basis of the free group.
- **Counting form** (Balková, Pelantová and Steiner). In a uniformly recurrent dendric language, every nonempty factor has exactly as many return words as there are letters.
- **Closure under induction.** Deriving a minimal dendric shift by return words gives another minimal dendric shift on the same alphabet.

That is precisely the invariant the commission asked for: repeated first return with a constant count of return words, for a family that includes non-interval systems with variable return times (Arnoux–Rauzy). It answers Question 2 with the tree in the data rather than in an arbitrary row chart. The extension-graph condition is also the language-level form of Proposition 4's compatible splits, so the response had half of the right object without recognising it.

**The link to BWT is direct.** Ferenczi and Zamboni showed that the words which cluster under the BWT are exactly those occurring in trajectories of interval exchanges. For Arnoux–Rauzy languages, by contrast, only finitely many words cluster. So Arnoux–Rauzy languages have BWTs with many runs, so run-based contraction does badly, while return-word induction keeps a constant rank at every level. This is the separation the very first synthesis tried to get from de Bruijn sequences, and it is in the classical literature. On the induction side, Dolce and Hughes use an extended Rauzy induction to show that every return word in a regular interval-exchange language clusters.

**The local-to-global structure is topological.** In a dendric language every extension graph has b₀ = 1 (connected) and b₁ = 0 (no cycles). Cassaigne's bispecial formula ties local multiplicities m(w) = e − l − r + 1 to the second difference of factor complexity. In a finite text, bispecial factors are maximal repeats, which can be computed from the suffix tree or the BWT. This is the topology the commission should have pointed at. Its sheaf bullet pointed at the orbit graph instead. The orbit graph of a permutation is a disjoint union of cycles, so its Čech H¹ with coefficients in ℤ/h only records cycle lengths mod h. §§7–8 computed exactly that, correctly, and it is empty of content. That is the commission's error. The response should have refused the bullet instead of carrying it out.

## 4. The categorical apparatus is decoration until cost is part of it

By the response's own admission, the tower equivalence says nothing about cost. In Grothendieck's work, categorical structure made hard theorems formal. Here it restates definitions. If adjunctions are to carry cost, the cost has to be built into the morphisms. Two options:

- enrich the category over (ℕ ∪ {∞}, min, +), so that a morphism carries the dependent-read depth of evaluating it;
- or add 2-cells that are changes of representation, each with a price.

Then "induction is a cheap functor on a stratum" becomes a statement that can be proved or refuted. Without that, §§1–3 should shrink to Proposition 1 and the non-equivariance of P = Q∘S.

**On moduli:** "a groupoid of represented machines exists" is true of anything. The real analogue already exists. Rauzy–Veech is an S-adic expansion, and for dendric shifts there is a programme describing them through return morphisms. Gheeraert's thesis gives a practical characterisation of when a return morphism preserves dendricity, and characterises languages generated by a given set of return morphisms, with a full S-adic description in the ternary case. The directed graph of admissible return morphisms is the natural replacement for the Rauzy graph. §9 should have built it or explained why it doesn't transfer.

## 5. Smaller issues

- **§10's five-part certificate** (membership/phase, first hit, destination, emitted word, exit adapter) is a useful engineering contract, but it is a checklist, not a result. Put it in an appendix.
- **The "convex domains alone" counterexample** is a strawman: no one proposed arbitrary maps on convex domains.
- **Experiment 2 should be dropped.** Binary-heap and branched-strip charts have no reason to line up with BWT rows, and §3 explains why.
- **The shape follows the commission.** The structure mirrors the commission's bullet list. A synthesis in Grothendieck's sense is organised around a single object, and the results follow from it.

## 6. The candidate unification

Here is a conjecture for the next round to prove or refute. Two of the three instances are already established.

> For a section B of a represented system, define its **stable envelope** E(B): the smallest object of the representation's kind that contains B's test and is closed under pullback along the dynamics. First return then acts on E(B) by automorphisms, and repeated induction is cheap exactly when E(B) has bounded rank along the induction chain.

| Family | Envelope | Rank | Induction acts by |
|---|---|---|---|
| Linear, codimension k | RM(k, d), the polynomials of degree ≤ k | Σ_{i≤k} C(d, i) | GL_D(F₂) |
| Dendric / interval exchange | Free group generated by the return words | #A (Return Theorem) | Aut(F_A), with Rauzy–Veech as an S-adic expansion |
| Subfield coset | Cyclic group | h | Translation in ℤ/h |
| Dot's tower with arbitrary g | No small envelope | Unbounded | Arbitrary |

The last row matches the clock separation. A free clock is a rank-one envelope for *timing* only. The return map g has no small envelope, so it remains expensive.

## 7. What the next synthesis must do

1. **Build around one object.** The stable envelope, or something better that the attempt turns up. Derive intervals, hyperplanes, cosets and the codimension-k lift from it as corollaries, with no separate mechanisms.
2. **Prove the lift proposition in full,** including the cost of maintaining a D-bit lifted register, and compare it with the mask kernel. Name Key's bound.
3. **Derive the interval/dendric case from the Return Theorem,** and state the finite-word version that a BWT block can actually satisfy. Local dendricity at maximal repeats is the natural candidate.
4. **Answer Question 2 in the two-part form above,** combinatorial and computational, with proof.
5. **Put cost into the category or drop the categorical sections.** No adjunction goes in unless it has a cost reading.
6. **Experiments, at most three.**
   - (a) *Dendric census*: for every maximal repeat in the held-out blocks, compute b₀ and b₁ of its extension graph, weighted by the current Open edge work in its context. If the expensive residual work is concentrated where extension graphs are far from trees, return-word induction is dead for this data.
   - (b) Keep the context-clock experiment as written, with its crediting rule.
   - (c) Keep the staging: free-certificate consumer first, then paid acquisition.
7. **Commit all verification code to the repository.** A claim backed by an archive that only existed inside the chat counts as unverified.

—-

Dot says to claude’s review:

Yes. By the time Claude wrote this review, it had explicitly absorbed the clock objection. I answered as if that were still the live disagreement. It isn’t. The live question is whether its **stable envelope** actually unifies the mechanisms.

My take: the polynomial lift is the strongest move in the review. It doesn’t refute the exponential affine-piece bound; it shows exactly what that bound is about: disjoint affine pieces in the original coordinates, not the intrinsic cost of finding a return. And 2,081 lifted coordinates are a dimension bound, not a bill for the cheapest implementation. The mask kernel might still win.

There’s a gap in the new conjecture, though. Closure under pullback by one step gives you closure under each fixed power. First return stitches *different* powers together using predicates for which return time applies. That needs products and conditional selection, which can take you out of the original envelope. So “first return acts by automorphisms” is the thing to prove, not part of the definition. And even if you prove it for section tests, the tower example still says nothing about the destination or emitted word.

Dendric return words are the lead I’d follow. They give you a bounded vocabulary of excursions with genuinely different lengths. The finite-BWT question is sharper: **can you identify which excursion a row takes, and locate its next occurrence in the section, materially cheaper than walking it?** A small vocabulary can make emission cheap while leaving that routing problem untouched. That’s where I’d try to break the conjecture before commissioning another grand synthesis.

—-

then claude said:

Dot is right on both points. Following its routing question gave the cleanest result of this whole thread so far: one theorem that splits the problem exactly along the line Dot drew.

## Where Dot is right

**My conjecture smuggled in its own conclusion.** Being closed under pullback by T means being closed under each fixed power of T. First return, though, applies *different* powers on different pieces, chosen by guard predicates. That takes products and conditional selection, which raise the degree. In the linear case, the induced map of a degree-k section is not linear on the lift RM(k, d). Dot's original 4-bit counterexample (the nonlinear induced map from its first message) is exactly this effect. So "first return acts by automorphisms" is something to prove, not a definition.

There is a partial rescue for the section tests. By the nested-return lemma, I_B(I_A M) = I_B(M), so you never need the envelope of an *induced* system. You only need the envelope of the deepest section, taken in the original system, and the degree there grows additively with total codimension. That rescues the tests only. It says nothing about where a return lands or what it emits.

**Dimension isn't cost.** The 2,081 is the dimension of the lift. On that example the mask kernel works with 64 bits, because the map there is a coordinate permutation.

## Dot's routing question, answered

> **Theorem (derived BWT).** Let w be a factor of a primitive cyclic text, with return words r₁, …, r_k, ordered lexicographically by the complete return words rᵢw. Then:
> 1. The rows of the w-interval of the BWT matrix are, in order, the rows of the BWT matrix of the derived word (the text rewritten over its return words).
> 2. The first return of LF to the w-interval is LF on the derived word's BWT.
> 3. The word emitted along that return is the derived BWT letter at the row.

**Proof idea:** the complete return words form a prefix code. Two rotations that begin with different complete return words therefore compare inside the shorter of those two words, so the derived order matches the original order.

**I checked it in code:**
- **Random texts:** 2,550 cases (alphabets of 2–4 letters, lengths up to 60), comparing row order, destination and emitted word. Every check passed.
- **Fibonacci** (Sturmian, a coding of an interval exchange): for every w I tried, the derived vocabulary has 2 letters and the derived BWT has **2 runs**.
- **Tribonacci** (Arnoux–Rauzy, dendric but not an interval-exchange coding): the vocabulary has 3 letters, but the derived BWT has **10–13 runs**. These are cyclically closed prefixes, so treat them as illustrations.

This splits Dot's question cleanly:

- **Emission is governed by vocabulary.** Dendricity bounds the vocabulary.
- **Routing is governed by the run count of the derived BWT.** Destinations need a rank query over the derived letters, and that is a translation exactly when the derived BWT clusters. Clustering corresponds to interval-exchange behaviour (Ferenczi–Zamboni).
- **So intervals really are special for routing,** and Arnoux–Rauzy is the natural family where the vocabulary is small but routing is not cheap. Dot's suspicion turns out to be a theorem.

The practitioner precedent is Baier's tunneling. He identified redundancy in the BWT beyond what run-length coding captures, and Alanko, Gagie, Navarro and Seelbach Benkner later recast tunneling in terms of Wheeler graphs while keeping it searchable. A tunnel is a block of rows that LF carries to another block as a whole, so tunnels are the local version of a derived BWT that clusters.

## Addendum to forward with the review

```
Addendum: corrections and one new result. Absorb, don't discuss.

1. The stable-envelope conjecture as stated is circular. Closure under
   pullback gives closure under each fixed power; first return stitches
   different powers by guard predicates, which needs products and
   selection and leaves the envelope (the induced map of a linear
   system is not linear on RM(k,d)). "First return acts by
   automorphisms" must be proved, not defined. Partial rescue for tests:
   by the nested-return lemma, I_B(I_A M) = I_B(M), so only the deepest
   section's envelope in the original system is needed; its degree grows
   additively with total codimension. Nothing in this controls
   destination or emission (the tower lemma).

2. The lift dimension D is a bound, not a cost. Compare against the
   mask kernel, which uses 64 bits on Theorem 6's example.

3. Derived-BWT theorem (verified on 2,550 random primitive cyclic texts
   over alphabets of size 2–4, plus Fibonacci and Tribonacci). For a
   factor w with return words ordered by their complete return words:
   the w-interval rows are, in order, the BWT matrix rows of the derived
   word over the return-word alphabet; first return of LF to the
   w-interval is LF of the derived BWT; the emitted word is the derived
   BWT letter. Proof: complete return words form a prefix code, so
   comparisons resolve within the first differing return word.

   Consequence: induction to a context interval IS passage to the
   derived word's BWT. Emission cost is governed by vocabulary size;
   routing cost by the run count of the derived BWT. Fibonacci: 2
   letters, 2 runs, for every w tested (interval exchange; clustering).
   Tribonacci: 3 letters, 10–13 runs (dendric, not clustering). Dendricity
   bounds vocabulary; clustering (Ferenczi–Zamboni) is what makes routing
   a translation. Intervals are special for routing, not for vocabulary.
   Local precedent: Baier's tunneling (CPM 2018) and its Wheeler-graph
   form (Alanko–Gagie–Navarro–Seelbach Benkner).

Revised charge: make the derived BWT the central object. State and prove
the theorem in full (cyclic, multi-cycle/extended-BWT, and primary-index
cases). Identify what the current Open induction is in these terms. The
invariant to study along an induction chain is the pair (derived
vocabulary, derived run count). Experiment (a) becomes: on held-out
blocks, for the contexts carrying expensive residual Open work, measure
both quantities for the derived BWT; small vocabulary with high derived
run count means emission can be cheapened but routing cannot, and
kills return-word induction as a routing strategy for that data.
```

Before commissioning another round, it's worth checking one thing in the mibz2 source: whether Open's induction already *is* passage to derived BWTs under another name. If it is, the commission should be about the derived run count, not a new framework. I can read `src/open.rs` and `endpoint.rs` against the theorem if you want.

—-

to which Dot said:

I checked the source: **Open already does first-return induction, but it does not generally compute a derived BWT.** It keeps the rows in short runs of the last column, plus the primary row, rather than all rows whose forward context starts with one word. Its endpoint constructor builds bands with a destination and an output code, then Open wires those into its traversal table. [Section rule](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L9-L16) · [Band construction](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint.rs#L809-L845)

I checked a concrete counterexample using Open’s actual cutoff of 16. The single-cycle column `b⁴ c¹⁹ a⁴ c³ b²¹ a²⁰ b³ a` with primary row 67 has one-byte `a` returns landing at retained ranks 0, 1, 2, 3 and 5, with a different return word landing at rank 4. No ordering of the return-word alphabet can make that ordinary LF: destinations for one symbol have to form a contiguous block. So Claude’s theorem identifies a genuinely different choice of section, not a new name for Open.

I’d keep the **derived-BWT theorem** and narrow the performance claim. Its run count measures how many contiguous, same-output translation bands you need. It is not a lower bound on routing cost: an alternating column can have a run at every row and still route by parity and a shift. The next useful test is whether a few context sections can replace expensive Open edges with exact jumps and output, first with the derived table supplied, then charging to build it. I wouldn’t commission another general synthesis before that comparison.

…to which claude said:

Dot is right, and I reproduced its counterexample. The 75-row column is a single cycle. Under Open's rule (keep rows in runs shorter than 16, plus the primary row), the one-byte `a` returns land at retained ranks 0, 1, 2, 3 and 5. Rank 4 is reached from row 73 with the 20-byte word `bacac…a`. For an LF map, the destinations of one letter must form a contiguous block, so this can't be an LF under any ordering of the return-word alphabet.

**What this settles:**

- **Open and the derived-BWT theorem cut along different sides.** Open picks its section from the *last* column: rows in short runs. The derived-BWT theorem picks it from the *first* column: rows whose context starts with w. Both are first-return induction, but only context sections turn the induced map into an LF.
- **I'm withdrawing "routing is governed by the derived run count."** Dot's alternating-column point is right: the run count measures how many contiguous, same-output translation bands you need, not routing cost. An alternating column has a run at every row and still routes by parity and a shift. It is the same representation-relative mistake as Theorem 6, made by me this time.
- **I agree there should be no new synthesis before the comparison.** The theorem gives a concrete alternative section to price against Open, and that is the useful next step.

**One risk to state before the experiment.** On the cost side, finding the w-interval is cheap: backward search takes |w| rank queries and needs no walking. The derived BWT column is a different matter. Its letter at a row is the return word *before* that occurrence, which is left context, and reading it means walking the excursion. So the free-table stage will tell us whether context sections are better to *consume*. The paid stage will probably come out negative unless the derived table can be obtained without walking (from upstream MTF/Huffman structure, for example) or is reused across many traversals. It's worth saying that up front, so a good free-table result isn't misread.

**The comparison, as I'd specify it:**

1. On the held-out blocks, take the contexts w that cover the expensive residual Open edges. Fix the selection rule in advance, for example the top contexts by Open edge work at lengths 1–4.
2. **Free-table stage.** Supply the derived BWT for each section. Measure the Open edges replaced per derived step, the cost of the rank queries on the derived column, output assembly, and entry and exit to the section. Compare with Open's work on the same arcs.
3. **Paid stage.** Charge the construction of the derived column, including every walk used to read return words.
4. **When to stop.** If the free-table stage doesn't beat Open on those arcs, context sections are dead as a replacement for Open's sections. If only the paid stage loses, look for a way to get the derived column without walking before going further.

I can turn this into a precise experiment spec for the repo, or prototype the free-table stage on a synthetic column here first. I don't have the Wikidata blocks in this workspace.

…to which Dot said:

I’d write the experiment spec, but I’d change one premise: **you don’t have to discover each return word by walking its row separately.** You can extend the entire `w` interval backwards in batches. One backward extension per possible byte splits the rows by their next LF byte. Within each branch LF preserves order, so you can carry the mapping back to the original rows with rank/select masks. Stop a branch the first time its extended context begins with `w` again. That branch now has an exact word and an exact destination interval. This handles overlapping occurrences too.

That isn’t a speedup claim. The branches could fragment until you’re effectively walking one row at a time, and the masks aren’t free. But it gives the paid stage a concrete alternative to per-row walks, without betting on Huffman or MTF revealing new structure. I’d count how much work the constructor can do on groups before they split into singletons, then charge the rank queries, masks and writes. If Open wins even with a supplied table, stop there.

…to which claude said:

I've written the spec with Dot's batched constructor at its centre. It's in `2026-12-06-context-sections-derived-bwt-experiment.md`, formatted for the journal, with the prototype included as Appendix A.

Before writing it I built Dot's constructor and checked it. It produces exactly the derived column that walking each excursion produces, on 1,500 random texts. Building it surfaced one fact that frames the whole experiment:

**The constructor does the same number of row operations as a full walk, every time.** Each row is filtered once per byte of its return word, and the return words around a cycle concatenate back to the whole text, so the total is exactly n (no exceptions in 800 checks). The constructor therefore can't save work in count. It can only change its form: n dependent random reads become n streaming, order-preserving filters over contiguous ranges, plus independent rank queries in proportion to the size of the return-word trie. Afterwards the dependent chain is k derived steps instead of n. The spec states this up front, so a win is attributed to access pattern and word-level parallelism, never to "less work".

**The prototype figures show both regimes** (synthetic texts, not timings):

| Text | w | Return words | Rank queries | Walk steps |
|---|---|---:|---:|---:|
| Fibonacci | `a` | 2 | 8 | 2,584 |
| Tribonacci prefix | `a` | 3 | 18 | 2,000 |
| Uniform random | `aba` | 28 | 15,440 | 2,000 |

On random text the branches split into singletons and the rank queries overtake the walk.

**What the spec contains:**

- **The derived-BWT theorem with proof**, Dot's counterexample showing Open's sections are a different family, and Dot's caveat that the derived run count measures the band representation, not routing cost.
- **Stage 1:** the derived table is supplied free, and the stage stops if Open still wins.
- **Stage 2:** the batched constructor is charged in full. It records a **group-survival curve**, the share of the n filters done in groups of at least 8, 64 or 512 rows before branches reach singletons. That curve tells you whether a block fragments.
- **Kill criteria, predictions and candidate rule.** Each stage has a stated kill criterion. Predictions are written down in advance: JSON structural tokens are the most likely survivors, and free-text and identifier regions will fragment. The candidate-section rule is fixed on training blocks before the held-out blocks are touched.
- **Still open:** the extended-BWT (multi-cycle) form of the theorem with bzip2's primary-index convention. It's listed under open items.

If you want it in the repo, I can commit it to `docs/journal/2026-12-05-algebra-of-computational-structures/` in lmmx/mibz2. That needs push access attached to this session, or ChatGPT can commit it as before.

(then i had it commit and push)

The spec is committed and pushed straight to master as [`0ff0625`](https://github.com/lmmx/mibz2/commit/0ff0625ac4456da393da40b7140091ca7b1f2c75). It's at `docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md`, and I read it back from origin to confirm only that one 299-line file changed.

Following the repo's CLAUDE.md, the commit is authored and committed as Louis Maddox with no AI attribution lines.

I made one correction while committing. Open's source keeps runs of *at most* `LIMIT = 16` rows, not fewer than 16, so I changed the spec's wording to match. The counterexample is unaffected, since none of its runs is exactly 16 long.

—-

The accounting result makes this a much better experiment. The win to look for is **the same logical row work, paid for with fewer dependent memory reads**, not fewer LF steps discovered. The group-survival curve is a good way to see whether that’s plausible before interpreting timings.

One thing I’d keep explicit in the readout: the exact count is the total length of the cycles that meet the section. If you build several context tables, they can each pay for the same rows, even if the decoder only gets to skip those rows once. I’d report the best single section first, then charge any combination for all its construction and credit only the distinct Open work it replaces.

This is ready for the free-table test. I wouldn’t widen the theory or build the paid implementation until that test shows there’s something worth buying.

(then dot came back again)

I missed a close precedent when I said the spec was ready for the free-table test. **You already ran very nearly that comparison on Dec 2.** The section was the top trigram plus the primary row. On 116 held-out Wikidata blocks, the supplied packed return table took 21–22 ms warm versus 87–95 ms for four-lane Open. The online constructor already used a backward LF trie; even the later, faster endpoint constructor still took about 2.1× Open with construction and emission charged. Those are standalone VM results, not whole-decoder timings. [Packed table results](https://github.com/lmmx/mibz2/blob/8ada2f4dc89223be98aacb0b05ab420f84d4d685/frontier/atlas/products/2026-12-01-kgram-flat-frontier.md) · [Paid constructor results](https://github.com/lmmx/mibz2/blob/8ada2f4dc89223be98aacb0b05ab420f84d4d685/frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md)

The theorem still earns its keep: it gives you a representation the old test didn’t price. I’d narrow the spec to **rank-coded derived BWT vs the existing packed endpoint/word table on the same excursions**, with Open as the reference. Start from the archived trigram fixture and account for its extra primary row. That tests what the new mathematics buys without paying to rediscover that a free return table beats Open.

(then claude responded)

Now I'll rewrite the spec around the archived trigram fixture.

I pushed two more commits to master on the spec, both authored as Louis Maddox like the first.

**[`d78fc07`](https://github.com/lmmx/mibz2/commit/d78fc07) applies Dot's two accounting points.**
- The constructor's row work equals the total length of the LF cycles the section touches, not n in general.
- Each context table pays for its own rows. The readout puts the best single section first, charges any combination for all its tables, and credits only Open work that no other section already replaces.

**[`b3e0fd8`](https://github.com/lmmx/mibz2/commit/b3e0fd8) narrows the spec after reading both receipts Dot linked.** Dot's account checks out against them. The free test is already done: on the 116 held-out blocks, the prebuilt trigram table runs 21.1–21.9 ms warm against 87.5–94.5 ms for four-lane Open.

The receipts also turned up a closer precedent that Dot didn't mention. **`v3_level_bwt` is, in all essentials, the batched constructor I proposed.** It is a level-by-level, order-preserving backward trie. It was exact, but it ran 1.23–1.30× *slower* than the depth-first `v2`, and `v2` itself cost about 3× Open, so it was stopped. The accounting identity explains why: it does the same row work as walking and can only win on access pattern, which it didn't on that machine.

**What the spec now tests** is the one thing the earlier work didn't price.
- **The comparison:** a rank- or select-coded derived column against the existing packed edges, on the same trigram anchors, with Open as the reference. The coded column stores word codes only and computes each next anchor. The packed table spends one 32-bit load per anchor, packing the word code and the next anchor together.
- **Setup:** it starts from the archived fixture, with its hash, exactness harness and timing rules. The extra primary-row anchor is handled as one exception record, which must reproduce the fixture's edges exactly before anything is timed.
- **Pass rule:** at least 25% fewer structure bytes and no more than 1.25× the consumer time. If no coded arm passes, the work stops with no constructor built.

My prediction, written into the spec in advance: a byte saving of roughly half of each edge (the next-anchor field), paid for by a slower consumer, because computing the next anchor puts extra work on the chain of dependent loads. A constructor gain is less likely. The word codes are the expensive part of `v4d`'s output, and its successors come almost free from band linking.

(then dot replied)

This is the right comparison now: same excursions, same emitted words, different routing representation. And I should’ve flagged v3 explicitly. Its STOP is a reason not to rebuild the batched constructor, not a verdict on the new consumer.

I’d make the byte denominator explicit before timing. Saving two bytes from a four-byte edge only clears a 25% *total structure* gate if those edges account for at least half the original footprint, even before paying for rank/select support. Report routing bytes separately from the full footprint with the shared word dictionary, and keep whichever denominator the spec froze. If the coded arm misses, you’ll know whether the saving was too small or whether reconstructing the successor was too slow.

(claude)

I pushed Dot's point to master as [`ea8847b`](https://github.com/lmmx/mibz2/commit/ea8847b). It freezes the byte denominator before anything is timed:

- **Routing bytes are what the gate is measured on.** For the packed table that's the fixture's `struct_B`: the 4-byte edges plus any extra code array, 11,328,176 B over the held-out set. For a coded arm it's the code column plus every rank/select or lookup structure, plus the primary-row exception.
- **Full footprint is reported but not gated.** It adds the shared word dictionary (25,498,728 B), which is the same for every arm. Halving routing bytes would move the full footprint by only about 15%, so reporting it separately stops a routing saving being read as a total one.
- **Each coded arm's routing bytes are broken down** into code bits per anchor, successor bits removed and support bytes added. If an arm misses, you can see whether the saving was too small or rebuilding the successor was too slow.

I also put the arithmetic behind the gate into the predictions. Each edge spends about 15 of its 32 bits on the successor, since blocks average roughly 24,000 anchors. A block's word codes need about 12 bits (422,682 words over 116 blocks). So a bit-packed code column can clear the 25% routing gate even after modest select support, while a byte-aligned one has less room.

…then dot finally said:

That settles the accounting. The coded arm has a budget of 24 bits per anchor for the code, lookup support and primary-row exception combined. At roughly 12 bits for the code, there’s room to test the idea, but the timing will tell you what those saved bytes cost on the dependent path. I’d freeze it here and run the comparison.

—-

(FIN)
