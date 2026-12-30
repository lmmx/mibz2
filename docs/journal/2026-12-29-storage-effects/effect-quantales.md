# Five effects for a fallback that might still read the links

**Origin** — ChatGPT Astra chat, Tuesday 29 December 2026, London. Follow-up to [When may the tour overwrite its links?](README.md) and Louis’s question about Gordon’s effect quantales.

**Companion** — [Executable finite checks](quantale_check.py) · [Original plan checker and emitter](tour_plan.py) · [Generated Rust](tour_variants.rs)

**Yes, for a precisely stated observation.** The original checker is an interpreter for a few typed plans. Its most interesting decision has an exact, five-element effect quantale. Five is the minimum if we want to summarise an open fragment, compose it on either side, and still know whether any path can demand a destroyed version. There is also a straightforward effect quantale for storage histories with costs. They retain very different amounts of information.

The useful research move is to start with the question a future caller might ask of a fragment. In mibz2 the question was *can I still retry the stock walk?* That gives us a way to derive the summary, prove what it forgets, and tell an agent which continuations remain admissible before it generates Rust.

## 1. Which object are we classifying?

The [port review](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md) describes a tour that reused the link table for unread codes. On a short cycle it could return failure. The caller would then walk the original links. Its right to do that outlived the last link read *inside* the tour.

The [released v0.5.25 implementation](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs) can abandon the early phase after restoring the anchors. Once it commits to spelling, it finishes locally, repeating the marked cycle if needed. This removes the caller’s late demand. The earlier [reconstruction](chat.md) found a cycle of 200,000 in a column of 201,000 rows. The short case matters.

In `tour_plan.py`, `check` starts with unread codes and links. A `Move` writes an evacuated version to a region, `Spell` needs that version, and `Finish(RETRY)` needs the old links on the short exit. The checker raises `Stale` on a mismatch. The plan family has exactly three positions. Concatenating two plans does not give a plan, and there is no operation for joining alternatives. That leaves three different mathematical objects.

| Object | Status |
|---|---|
| Typed plan syntax and its current checker | No effect quantale specified |
| What an arbitrary fragment can do to one outstanding right to read | Five-element effect quantale below |
| Sets of possible state transitions carrying access histories | A richer effect quantale, useful as a reference semantics |

Types can continue to say which fragments fit together. An effect is a summary we assign to a fragment. Two fragments with the same effect can have different types, values and costs.

## 2. Gordon’s test and a tempting failure

I use [Gordon’s TOPLAS formulation](https://arxiv.org/pdf/1808.02010#page=8), Definition 3.1. Write $f\mathbin{\triangleright}g$ for doing $f$ first. We need an associative, commutative, idempotent binary join $\sqcup$, associative sequencing with two-sided unit $I$, and both distributive laws.

$$
a\triangleright(b\sqcup c)=(a\triangleright b)\sqcup(a\triangleright c)
$$

$$
(a\sqcup b)\triangleright c=(a\triangleright c)\sqcup(b\triangleright c)
$$

Operations can be partial. **If either side is defined, the other must be defined and equal.** The induced order is $a\sqsubseteq b$ exactly when $a\sqcup b=b$. Arbitrary joins are unnecessary. The unit need not be least.

Suppose we keep deterministic environment updates, compose them as functions, and join their graphs only when the updates agree wherever both are defined. Let $I$ preserve the links and $K$ overwrite them. From an intact table they disagree, so $I\sqcup K$ is undefined. Now overwrite after either branch.

$$
(I\sqcup K)\triangleright K\quad\text{is undefined, yet}\quad
(I\triangleright K)\sqcup(K\triangleright K)=K\sqcup K=K.
$$

This fails Gordon’s test. Checking only equations for which both sides already exist would miss the failure.

There is a stronger obstruction if we insist on **all** partial functions on two states with ordinary composition. Take the two distinct total constant functions. Postcomposing both with one constant collapses them, so distributivity forces their join $j$ to exist and be total. Postcomposing with the swap exchanges the constants. By commutativity their join must still be $j$. No total function into two states is unchanged by swapping its outputs. No choice of join repairs this universe. Our read/overwrite language is much smaller.

## 3. Derive the five effects from a single question

Fix one original version for one lifetime. Forget addresses for a moment. Record only these three states, ordered by increasing damage.

- $L$ — the original version is live.
- $D$ — it has been destroyed. We may still finish correctly.
- $X$ — a demand has already encountered the destroyed version. Later operations cannot undo that fault.

The distinction between $D$ and $X$ is the entire point of the example. Rejecting every overwrite loses the successful optimisation. Remembering only the final contents loses the failed read.

Start in $L$. A kill $K$ sends $L$ to $D$. A demand $R$ sends $D$ to $X$. Both leave the other states alone. The bad histories are exactly those containing a kill followed somewhere later by a demand for that same version. Summarise a fragment by what it does **from every entry state**.

| Effect | Representative fragment | From L | From D | From X |
|---|---|---|---|---|
| $I$ | Neither operation | L | D | X |
| $K$ | Overwrite | D | D | X |
| $R$ | Demand | L | X | X |
| $A$ | Demand, then overwrite | D | X | X |
| $F$ | Overwrite, then demand | X | X | X |

These are all the monotone, extensive functions on $L < D < X$. Extensive means $s\le f(s)$. To count them, $X$ is fixed. If $D$ stays put, $L$ has two choices. If $D$ goes to $X$, $L$ has three. All five are generated by the two operations and the empty word. The underlying monoid even has a name, the [Catalan monoid](https://math.colorado.edu/algebralogic/mikhail-volkov1.pdf#page=11) $C_3$.

Define the operations by

$$
(f\triangleright g)(s)=g(f(s)),\qquad (f\sqcup g)(s)=\max(f(s),g(s)).
$$

Both preserve monotonicity and extensivity. Function composition supplies associativity and the identity. Pointwise maximum supplies the semilattice laws. Substitution into a pointwise maximum gives one distributive law. For the other, every monotone function on a chain preserves binary maximum. **That last fact is where the choice of state space earns its keep.**

The result is a total effect quantale. A stale read is a defined effect with a bad outcome. We reject a plan when its effect sends the actual entry $L$ to $X$. This keeps failure visible through a join. Here $I$ is least, $K$ and $R$ are incomparable, $K\sqcup R=A$, and $F$ is greatest.

### Why five is minimal

If we care only about complete plans from $L$, a Boolean verdict suffices. For an open fragment, put it in four contexts. Before it, do nothing or overwrite. After it, do nothing or demand. A 1 means the resulting whole history faults from $L$.

| Fragment | Alone | Then R | After K | After K and then R |
|---|---:|---:|---:|---:|
| $I$ | 0 | 0 | 0 | 1 |
| $K$ | 0 | 1 | 0 | 1 |
| $R$ | 0 | 0 | 1 | 1 |
| $A$ | 0 | 1 | 1 | 1 |
| $F$ | 1 | 1 | 1 | 1 |

Every pair has a separating context. Were a compositional summary to merge any two rows, the same surrounding operations would have to give the same answer for both. Hence at least five summaries are necessary. The construction above gives five. This is a minimality result for this observation and these contexts, with no claim about the minimum for a whole decoder.

It also explains a surprising equality. **Choosing between a kill and a demand has the same summary as demanding and then killing.** The executions differ. No surrounding sequence of these operations can distinguish them by asking whether a stale read is possible. Their access counts can distinguish them immediately.

For a nonempty set of paths take the join of their maps. Union becomes join. Concatenating two independent sets of paths becomes sequencing of their summaries, by the two distributive laws. A maximum is $X$ exactly when some path reaches $X$. This proves exactness for this question, provided all the combined paths are possible. The empty set needs separate treatment. Doing nothing is a feasible path, unlike having no path.

### A further test from Gordon’s semantics

[Definition 8.18](https://arxiv.org/pdf/1808.02010#page=49) asks for an interpretation into relations that sends join to union, sequencing to relational composition and the unit to equality. Taking the graph of each function fails. From $L$, the union for $I$ and $K$ contains two possible outputs, while the graph of their maximum contains only $D$.

There is a faithful interpretation on the same three states. Give $f$ the relation

$$
J(f)=\{(s,t)\mid s\le t\le f(s)\}.
$$

The unit yields exactly the diagonal. Intervals starting at the same state are nested, so union implements maximum. If $s\le u\le f(s)$ and $u\le t\le g(u)$, monotonicity gives $t\le g(f(s))$. Conversely, for $s\le t\le g(f(s))$ choose $u=\min(t,f(s))$. Extensivity of $g$ covers the case $u=t$, and the upper bound covers $u=f(s)$. This proves composition in both directions. Recover $f(s)$ as the largest endpoint, so the interpretation is injective.

These intervals include milder outcomes than a concrete operation may produce. They preserve the possibility of reaching $X$ exactly. They would be a poor way to certify that an overwrite *definitely* occurred. That distinction matters when specifying what a proof in Lean would mean.

## 4. What the theory buys the search

### A check on the actual alternatives

For the nonempty crossing in the archived plan generator, writing private scratch contributes $I$ on the link version. Writing into the link table contributes $K$. Spelling the new codes contributes $I$ **after checking the spelling input separately**. A local finish contributes $I$. If a short exit can ask the caller to retry, join the ordinary finish with $R$, giving $I\sqcup R=R$.

| Storage | Short exit | Effect | From L | Archived checker |
|---|---|---|---|---|
| Private | Repeat | $I$ | L | Accept |
| Private | Retry | $R$ | L | Accept |
| Edges | Repeat | $K$ | D | Accept |
| Edges | Retry | $F$ | X | Reject |

The third row captures the released decision. The fourth captures the historical error. Proving the short exit unreachable would change the fourth row’s premise. Proving that repeating the marked cycle gives the right output is an independent decoder theorem. And a `Spell` that reads the wrong array can pass this one observation while failing `check`.

### Ask what can still follow this prefix

[Gordon and Yun, Definitions 3–4](https://arxiv.org/pdf/2307.15777#page=7), study residuals for locating errors. A right residual $p\backslash t$ gives the greatest permitted suffix effect under a target $t$, when it exists.

$$
p\triangleright x\sqsubseteq t\quad\Longleftrightarrow\quad x\sqsubseteq p\backslash t.
$$

Existence needs an argument. Here $I$ is least, so some suffix works exactly when $p\sqsubseteq t$. If any work, take their finite nonempty join. Distributivity makes that join feasible, so it is the greatest feasible suffix. Otherwise the residual is undefined.

For “no stale demand from $L$”, the greatest acceptable effect is $A=(D,X,X)$. It permits loss of the table and imposes no extra condition on entry from $D$. After overlay,

$$
K\backslash A=K.
$$

Exactly $I$ and $K$ remain below that bound. A local finish is admissible. Any suffix that might demand the original links is excluded. We can give the generator this constraint **before** asking it to implement a finish. If the contract instead requires an intact table on return, the target is $I$ and $K\backslash I$ is undefined. Reject at the overwrite itself.

This is more useful than reporting an invalid read at the end of a long generated program. It also says when rejection at the first write would be premature. The contract determines which search to prune. The residual constrains effects. It cannot manufacture a correct implementation of an allowed effect.

### Loop summaries

[Gordon §5, especially Propositions 5.9, 5.11 and 5.21](https://arxiv.org/pdf/1808.02010#page=21), gives principal iteration. Look for the least $y$ above $I$ and $f$ with $y\triangleright y\sqsubseteq y$. Finiteness gives principal iterability in Gordon’s sense. In general iteration can still be partial. Here every map stabilises after at most two applications because there are only two strict increases available.

$$
f^*=f^2,\qquad K^*=K,\qquad R^*=R,\qquad A^*=F.
$$

A loop body that reads and then destroys the same version succeeds once and fails on its second trip. The star records a possible failure across zero or more iterations. If each trip supplies a **fresh** version, applying this calculation across trips would be a modelling error. We have to specify the lifetime boundary or establish a loop invariant. Gordon’s precision result is relative to the chosen effects.

## 5. Where the little algebra breaks

**Correlated branches.** Suppose a flag selects overlay or private scratch, and only the private branch retries. The precise summary is $(K\triangleright I)\sqcup(I\triangleright R)=A$, safe from $L$. Joining twice after losing the flag gives $(K\sqcup I)\triangleright(I\sqcup R)=F$. That introduces an impossible overlay followed by retry. Distributivity has worked perfectly on the wrong set of paths. Keep the choice around both phases or include the flag in the state.

**Several interchangeable copies.** One branch leaves a good copy in $a$, another in $b$. A continuation can find and use whichever survives. Joining by intersecting the sets of definitely available copies gives the empty set and the continuation fails. Running it on each branch first succeeds on both. That proposed join fails a distributive law. A product of per-copy summaries also needs help with the disjunctive invariant “at least one survives”.

**Recovery.** A real restore can improve $D$ to $L$, violating extensivity. A monotone restore on a chain can still participate in a larger quantale. The hard part is supplying evidence that the saved contents are the right version, that the save survived, and that no stale demand already occurred. The five effects omit that evidence.

### What transfers to upigz?

In [upigz’s linear copy code](https://github.com/lmmx/upigz/blob/master/src/fast.rs), consider the distance-one wide store as modelled in [the earlier investigation](https://github.com/lmmx/upigz/tree/master/docs/journal/2026-12-29-storage-effects). The experiment asks what happens if we preserve the store and change the address mapping to a ring. The counterexample applies only to the proposed ring lowering. The linear decoder has room for the surplus stores.

At position $W=32768$, emit three logical symbols and physically store sixteen. With modulus $W$, slots 0 through 15 are overwritten. The next length-three match at distance $W$ starts reading old position $(W+3)-W=3$. Track that version alone. The write gives $K$, the read gives $R$, and we obtain $F$. The same happens at 4 and 5. Exact three-symbol stores leave those versions live. A modulus of 32,781 also passes **this witness** because the wide store wraps onto only slots 0 through 2.

Gordon’s pointwise product construction (Definition 3.8) gives an effect per version for a fixed set of versions. This works for a conjunction of independent obligations. The useful implementation would derive kills by intersecting physical store footprints with live versions, then check demands on symbolic ranges. The product gives no algorithm for splitting wraparound intervals, deciding which old positions remain legal sources, or treating overlapping LZ77 copies in the right order. A whole-buffer kill would reject too much. A logical-length-only write would miss the fault.

## 6. Can the same algebra price a plan?

The five effects cannot. A million demands collapse to $R$. Even the identity can hide all the traffic to private scratch. The right place to share information is **before** this quotient.

Take states $S$ carrying the needed version map, guards and a fault state. Let $\Sigma$ contain access events such as operation, region, byte offset and width. Give a fragment a set of triples

$$
(s,\tau,t)\in S\times\Sigma^*\times S.
$$

Join by union. Sequence by matching the intermediate state and concatenating the event words. The unit has $(s,\epsilon,s)$ for every $s$. Associativity follows by choosing the same two intermediate states and associating word concatenation. Existential choice distributes over union in each argument. This is a total effect quantale. Erasing the words recovers ordinary relations, the example Gordon gives immediately after Definition 8.18.

A failed demand must lead to an explicit sticky fault. A missing transition can mean an infeasible guard. Keep fault self-loops even on guards. Encoding failure as absence lets union hide the very branch we wanted to detect. Check coverage of valid inputs separately, since an empty relation has no bad outcome either. This also explains why an unrestricted relational residual can be useless for synthesis. The empty continuation always fits an upper bound.

One operation description can now drive several interpretations.

| What we keep | What we can answer |
|---|---|
| Possible transitions with versions and guards | Can this read encounter a stale value on a feasible path? |
| Access words on those transitions | Which reads and writes occur and in what order? |
| A sum of widths per word | How many source-level bytes does this path touch? |
| Per-entry and per-exit maximum byte counts | What is the worst compatible traffic through a sequence? |

For the last row, let $B(s,t)$ be the supremum of the counts for paths from $s$ to $t$, with $-\infty$ for no path and $+\infty$ for unbounded traffic. Join takes the pointwise maximum. Sequencing gives

$$
B_{P\triangleright Q}(s,t)=\sup_u\big(B_P(s,u)+B_Q(u,t)\big)
$$

over reachable pairs only. This follows by splitting at $u$ and adding counts along a path. The unit is zero on the diagonal and absent elsewhere. This is max-plus matrix multiplication. Keeping the intermediate state prevents charging a continuation that cannot follow the expensive prefix. For a simpler upper bound one can pair the five effects with a scalar maximum and additive sequencing. That product loses the link between cost and outcome. Neither construction gives an expected time or a probability distribution.

The archived `Site` already supplies both Rust accesses and events. Evacuating $m$ codes and spelling $k$ of them at destination width $w$ costs

$$
2m+wm+wk=2m+w(m+k),\qquad 0\le k\le m.
$$

At $m=k=256$, private `u16` gives 1,536 bytes and overlaid `u32` gives 2,560. The safe overlay can spare a separate allocation while moving **1,024 more source-level bytes** in these loops. Allocation, page traversal, dictionary lookup, repeat work and cache effects are outside this count. Predicting a speedup from either the saved buffer or the larger byte count alone would be unjustified.

For the performance interface, keep event order and phase boundaries until the model has extracted what it needs. Worker availability, competition for shared resources and fitted rates need additional observations. Idempotent join forgets multiplicity among alternatives. It cannot estimate branch frequencies. Sequential composition alone says nothing about publication races or parallel overlap.

## 7. What to build, and what to leave alone

| Available once the hypotheses hold | Work that remains ours |
|---|---|
| Ordered composition, monotonicity and local substitution of smaller effects | Show the abstraction of each Rust operation overapproximates all real paths, including callers and early exits |
| Products and principal loop summaries | Choose the versions, aliasing, guards and lifetime boundaries, and prove that iteration refers to the right objects |
| Greatest allowable suffixes in this finite instance | Supply a target and a vocabulary of realisable suffixes. Show that the proposed finish is semantically correct |
| Relational and trace constructions | Connect emitted accesses to the semantics, preserve enough correlation, and prove the resource projection |
| Reusable reasoning about equivalent effects | Separate proofs of decoded bytes, valid memory accesses, concurrency and empirical calibration |

I would first put a small theorem beside the decoder mathematics. For a well-formed plan with live links on entry, show that if its summary lies below $A$, no execution represented by that plan demands a destroyed link version. Prove the two primitive transitions and the abstraction of choice and sequencing once. Then make the caller’s fallback contract a premise at the actual phase boundary. A separate result must justify periodic completion. A table of five maps proved correct in isolation would leave the difficult correspondence untouched.

For upigz, try deriving the set of affected old positions from one physical store descriptor already used for access accounting. Require the wide and exact stores to give different answers on the 32,768-slot witness without a rule mentioning that example. If a second hand-written account of the footprint is necessary, the proposed sharing has failed its first practical test.

For a new observation, the reusable procedure is to write the smallest monitor we can justify, close its operations under composition, and ask which fragments a surrounding program can distinguish. If pointwise joins fail, sets of possible transitions give a conservative starting place. Prove any compression of those sets preserves the question we intend to ask. Measure whether this removes a duplicated derivation or prevents an invalid candidate from reaching code generation.

**My recommendation is to implement the residual query first.** It converts the historical bug into a constraint on unfinished programs. The trace model can stay a specification until a real pair of plans needs the extra precision. The five-element result is a reason to avoid building a universal storage language prematurely.

## Reproduction and sources

Run `python3 -B quantale_check.py` beside `tour_plan.py` with Python 3.10 or newer, assertions enabled. The [companion](quantale_check.py) checks all 125 ordered effect triples, five least iteration bounds, 25 residual queries, 25 relational interpretation pairs, four distinguishing contexts per effect and 961 pairs of nonempty subsets. It agrees with the archived checker on all four canonical tour plans and all four upigz witness configurations. This is a finite calculation plus the arguments above. No production build, benchmark or Lean verification was performed.

- Colin S. Gordon, [*Polymorphic Iterable Sequential Effect Systems*](https://doi.org/10.1145/3450272), TOPLAS 2021. [Open text](https://arxiv.org/pdf/1808.02010), Definitions 3.1, 3.8, 5.7 and 8.18, Propositions 5.9, 5.11 and 5.21, and Example 5.17.
- Colin S. Gordon and Chaewon Yun, [*Error Localization for Sequential Effect Systems*](https://arxiv.org/pdf/2307.15777), Definitions 3 and 4 and the discussion of relational effects. The calculation here uses the strong residual.
- Mikhail Volkov, [*Strongly nonfinitely based monoids*](https://math.colorado.edu/algebralogic/mikhail-volkov1.pdf#page=11), slide 11, for the name of the underlying transformation monoid.

The choice of the stale-read observation, its five-map derivation, the separating contexts, the interval interpretation and the applications to these decoders are worked arguments here. The cited authors supply the general theory. No novelty claim is intended.
