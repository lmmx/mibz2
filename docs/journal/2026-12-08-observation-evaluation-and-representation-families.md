# Observation, evaluation and the representation families (8 December 2026)

A record of the owner's exchange with two ChatGPT conversations, the standalone Claude chat and
Dot on 8 December. The immediate background is [recovering the broader research direction](2026-12-08-recovering-the-broader-research-direction.md),
[local evaluation without constructing the induced system](2026-12-08-local-evaluation-without-constructing-the-induced-system.md)
and [the fully paid and contention discussion](2026-12-08-fully-paid-first-and-contention-is-general.md).
The initial record was #2847. This revision restores the constructive content of the discussion,
rather than presenting it principally as a series of cautions against distraction.

The owner's clarification matters: this exchange has been useful research, and its value should
be harnessed. A journal can carry a positive mathematical direction without itself creating a
claim, queue or launch instruction. The distinction is between pursuing an interesting consequence
of an encounter and importing an entire external research programme on the strength of an analogy.

## 1. An encounter with another programme of mathematical invention

The immediate trigger was Levent Alpöge's announcement of major number-theoretic results and a
candidate notion of absolute shtukas. The December statement release is not a proof of those
claims. The independent [reconstruction by José Brox](https://github.com/JoseBrox/Absolute-shtukas-reverse-engineering)
explicitly distinguishes its own local constructions from the missing global comparison and trace
theorems. It does not claim to recover Alpöge's unpublished definition.

The owner's interest was not in applying abc or GRH to decompression. It was in the apparently
revelatory role of a definition: finding a mathematical setting in which a collection of
previously difficult results becomes accessible. That is a recognisable instance of the ambition
behind the Grothendieckian synthesis programme. Alpöge described the search for the right
definition, rather than presenting the announced results as unrelated individual proof tasks.
Whether or not the claims are ultimately verified, that research attitude is worth examining.

The first ChatGPT reading suggested paying for the defects of a permutation rather than its size.
This has a genuine local-to-global flavour, but is already native to mibz2. The
[30 November relational permutation atlas](2026-11-30-relational-permutation-atlas/README.md)
proposed inverse propagation of discontinuities, using the
[labelled first-return band theorem](../../frontier/atlas/products/2026-11-30-labelled-return-bands.md):

$$
B\leq\min(|A|,a+d+e).
$$

The theorem bounds the number of bands independently of the longest return, not the work of
acquiring them or spelling their words. The
[first-return induction synthesis](2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md)
already makes that distinction. For LF on a BWT, label discontinuities and translation breaks
together occur at run boundaries. The atlas's reported band counts were 0.83–0.98 of the run count
in the examined configurations. [#2751](https://github.com/lmmx/mibz2/pull/2751) finds length-one
runs on every examined real block, and 71.7% of Wikidata runs are singletons. Paying per run is
therefore not a demonstrated escape from paying per row in singleton-heavy regions. It does not
rule out a different notion of defect, or a construction that exploits structure not visible in
the run partition.

Three chapters of Brox were read directly by ChatGPT:

- [Chapter 1, cyclotomic models and integral descent](https://github.com/JoseBrox/Absolute-shtukas-reverse-engineering/blob/main/manuscript/01-cyclotomic.md):
  the exact overlap and index calculations distinguish the apparent independence of local
  descriptions from the constraints required for a global object.
- [Chapter 23, full mixed cyclotomic jets](https://github.com/JoseBrox/Absolute-shtukas-reverse-engineering/blob/main/manuscript/23-coupled-jet-lattice.md):
  the calculation of the whole admissible variation lattice shows that the mixed coefficients
  remain independently adjustable under the stated conditions. Adding elaborate compatibility
  data has not imposed the hoped-for additional constraint.
- [Chapter 35, Frobenius-twisted finite stages](https://github.com/JoseBrox/Absolute-shtukas-reverse-engineering/blob/main/manuscript/35-twisted-finite-stages.md):
  the twist preserves the finite CRT lattice index. A more sophisticated representation need
  not reduce the underlying information burden.

These are readings of the public reconstruction, not independent proofs of its theorems. No
concrete transfer of arithmetic geometry into inverse BWT was established. The encounter did,
however, sharpen an existing mathematical question in mibz2. That is a positive outcome, not a
reason to dismiss the encounter.

## 2. The algebra of what remains unknown

The most productive contact was Chapter 23. Instead of asking for another construction with
more compatibility conditions, it asks what freedom those conditions actually leave.

This suggests a change in the question we ask about the decoder. We have been trying to discover
how to construct an intermediate representation economically. We can first ask which distinctions
in that representation the consumer needs at all.

Fix an admissible class of underlying regions X, an entry row r (or another explicitly specified
evaluation domain), an observation O available at the chosen decoder boundary, and an evaluation E.
For a local decoding certificate the latter might be the ordered word and exact continuation row,
including the boundary conditions needed to compose it with the rest of decoding.

$$
O:X\longrightarrow A,\qquad E:X\longrightarrow Y.
$$

A factorisation E = e ∘ O exists on the image of O precisely when

$$
O(x)=O(y)\quad\Longrightarrow\quad E(x)=E(y).
$$

This is elementary, but the choice of X, O and E is not. The important distinction is between
reconstructing a mathematical object and recovering its computational consequences.

For each attainable observation a, consider the **evaluation image of the fibre**:

$$
F_E(a)=\{E(x):x\in X,\ O(x)=a\}.
$$

A singleton means that the observation determines this evaluation. A larger image gives an
obstruction to exact evaluation from that observation alone. The interesting object to classify
is this remaining *output-relevant* freedom, not necessarily all freedom of the underlying
structure. A witness identifies a distinction that additional information must resolve; it does
not by itself specify the cheapest observation to resolve it.

This relates directly to the [algebra of forgetting](2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md),
the word-algebra reconstruction and observation laws, and species-calculus's distinction between
construction and evaluation. Their synthesis could produce a theory of sufficient observations
for computational operations, including their composition and the cost of refining them.

There are three separate problems here:

1. **Determination:** is the desired evaluation constant on the observation fibres?
2. **Realisation:** can we compute that evaluation directly, rather than reconstruct a representative
   of each fibre and evaluate it?
3. **Acquisition:** can the required observations be obtained and used cheaply at the decoder
   boundary in question?

The distinction is essential. The complete BWT with its primary index already determines its
decoded text, so unrestricted informational sufficiency is trivial. A useful observation must
have an explicit access model: what summaries or records exist already, what can be read locally,
what needs a gather or pass, and what must be constructed. Neither a factorisation nor a count of
fibres alone establishes a time or memory lower bound.

## 3. From obstruction to constructive mathematics

There are precedents in the project. The standalone Claude chat pointed to the RLE1 boundary-state
pilot (4q+1 states for bytes, 3q+2 for length), its witness separating state from output place, and
the relation to Myhill–Nerode residual equivalence and Choffrut minimisation. These are valuable
tools when the domain is a sequential function and the observations concern its possible futures.
The kernel of a fixed evaluation is its coarsest sufficient quotient; residual equivalence for
transducers additionally concerns continuation behaviour. Neither identifies a cheap evaluator
automatically.

The nearest computational precedent is
[placement against spelling](../../research/synthesis/placement-against-spelling/README.md).
Given the GUID-field membership and phases, stable counting passes can recover the spellings and
boundary rows without gathers. The difficulty is acquiring membership and phase. Its witnesses
show that the chosen local observations fail to distinguish members from non-members or one
phase from another. Propagating membership from anchors costs about as much in gathers as the
corresponding Open visits. The receipt's standing is MARGINAL in its specified model, not a
general lower bound on all producers.

This suggests a concrete mathematical line of inquiry. Is the full membership/phase assignment
actually necessary for the intended evaluation? Can distinct assignments have the same
computational consequence, whether an ordered word and exit, a family of ordered fragments,
or a composable output expression? Can the necessary distinction be derived from the information
already acquired in the Huffman/MTF/RLE2 and Open construction stages?

A useful result could be a constructive factorisation, a composition law for local evaluations,
or an exact classification of an output-relevant ambiguity with a witness and a genuinely
different observation that removes it. Merely adding a richer context, computing all positions
or explicitly constructing the full induced system would not settle the question of economical
realisation. Equally, a negative result in one observation model must not be inflated into an
impossibility theorem about decompression.

This is not a proposal to replace the synthesis programme with a GUID-specific investigation.
It is an example of how the larger programme can generate definite mathematical questions.
A theory of evaluation and forgetting which explains several such phenomena would be a result in
its own right; its computational realisations can be priced separately.

## 4. The representation families: prior art as a foundation for invention

In the exchange Claude initially claimed that the only useful relaxation of exact word and
continuation was a constant word with a translated continuation. ChatGPT returned to
[#2810](https://github.com/lmmx/mibz2/pull/2810). The result is strong but specific:
5,303,788 residual rows form 5,146,020 same-byte stretches, giving at most 1.031 rows per piece
in its affine, single-code model. Open's actual map averages 1.902 against the all-retained-row
bound of 1.910. It does not exclude a different representation.

Claude subsequently related each of the proposed families to a priced algorithm. This is useful
as a prior-attempt map, but the representatives are not definitions of the families.

| Representation | Closest investigated realisation | What remains mathematically open |
|---|---|---|
| Open strip: constant word, translated continuation | The #2810 residual width obstruction | Structure in other coordinates or under other kinds of composition |
| Parametric region: word and continuation from a coordinate | Rank-based LF, r-index and move structures | Direct evaluation of a whole excursion, possibly with varying words and non-translational continuation, without evaluating its constituent LF steps |
| Collective evaluation | Sorting-based list ranking ([#2755](https://github.com/lmmx/mibz2/pull/2755)) | Joint production of ordered words or fragments without assigning a rank to every row |
| Recursive evaluation | Cells/Open, pair doubling ([#2786](https://github.com/lmmx/mibz2/pull/2786)), Wyllie pointer jumping (knuth-fascicles #123) | An algebra of composition whose expressions and evaluation avoid the costs of explicit pointer products |

#2755's 12.19 ns/row sorting floor and 5.03 ns/row chase-4 figure are diagnostic VM timings;
the registered timing verdict was VOID. All fourteen chase samples were faster than all fourteen
sort samples. That is informative prior evidence, not a valid physical stop for collective
evaluation in general.

The decoder already has the labels in L, but L in sorted-row order is not the ordered decoded
text. Obtaining the labels in the required order, or producing their equivalent ordered words,
is the problem. Computing LF successors is one way to do that; it need not be an operation a
future decoder performs explicitly. Likewise, output positions are a possible evaluation target,
not an obligatory intermediate. Open itself emits words and assembles segments without ranking
every original row individually.

The distinction matters for the Grothendieckian ambition. It is one thing to optimise a member of
a known algorithm family; another to discover a mathematical setting in which a previously
unavailable algorithm family becomes possible. The priced representatives tell the latter what
its realised costs must improve upon, not what definitions it is allowed to consider.

## 5. The physical consequence: scalability is a property of representation

A second constructive outcome of the conversation was a new way to interrogate the mathematics
experimentally. Acquisition cost and evaluation cost are not the whole story. How does evaluation
cost change as other instances of the same evaluation execute simultaneously?

The interval-cut consumer is the model example. The
[i9 receipt](../../research/synthesis/interval-cut-consumer-i9/README.md) found a paired saving of
140.91 core-ms across 932 Open-route blocks (151.2 µs/block), with construction supplied on both
sides, but no material wall gain at 10T. The exact residual builder subsequently stopped at
6.51 times its development-host break-even budget (#2664).

In a hypothetical balanced nine-worker regime, if the consumer saving transferred unchanged,
140.91/9 is about 15.66 ms. The additional acquisition cost that preserves a desired saving t
in milliseconds is at most

$$
a\leq151.2-\frac{9000t}{932}\quad\text{µs/block}.
$$

151.2 µs is break-even; about 6.35 µs preserves 15 ms. This corrects the standalone chat's
initial conflation of the two. These are conditional calculations, neither measured wall gains
nor universal research budgets. The consumer saving could grow or shrink at greater concurrency.

The admission-window receipt stayed UNSEPARATED. Its low-concurrency stream and pool comparison
suggests that a serial scanner may be protecting Open from simultaneous working-set interference
by starving the workers. Other representations may experience different interference, depending
on working set and access pattern. The challenge is not merely an evaluator that does less work,
but one whose cost grows less when many instances of it run at once.

**A concrete experimental bridge emerged:** compare the concurrency curves of the original Open
table and the interval-cut residual, with both tables supplied, real scanning and the real
consumer. Vary worker caps, measure actual active decoders, hold waiting output small and
comparable in bytes, and compare at overlapping concurrency levels. Measure per-block or
per-decoded-byte work, dependent-miss indicators where feasible, live storage, DRAM traffic and
wall time. Report trace overhead and keep replay artefacts accounted for. Freeze a decision rule
before the data. A smaller working set or a flatter cost curve would establish a property of the
representation under those conditions, not an adoption result or a paid constructor.

There is an important correction to the initial exchange: [test A, #2839](https://github.com/lmmx/mibz2/pull/2839)
already measures concurrency with byte-limited admission, but its PCa0nL-derived arms supply
construction **and codes and segment order**. It therefore gives a curve for the partially
idealised pool, not the real Open-table traversal. Its design and receipt are useful for the
comparison; they are not one of the two matched real-consumer curves. Both arms of the proposed
follow-up need a common harness, matching real traversal treatment and supplied construction.
The fully paid measurement #2840 is a separate architectural question and supplies the missing
real baseline.

The difference between the curves is worth knowing even if the fully paid pool loses, because
representation-dependent contention is relevant to any architecture that feeds many workers.
The four qualitative outcomes are all informative: the interval-cut advantage can grow, remain
roughly constant, disappear or reverse. This is how experimental computer science can interrogate
a mathematical transformation before there is a successful acquisition algorithm.

## 6. What the exchange teaches about collective research

The progression of the discussion is itself important.

- Dot corrected the core-ms budget (about 605, not the low-contention reference of 564) and the
  shipped baseline (158.8 ms, not the harness's 160.6 ms).
- ChatGPT distinguished the 16 ms partially idealised deficit from the real decoder's roughly
  75 ms deficit, and the break-even acquisition budget from the budget for retaining a gain.
- Claude connected the interval-cut CPU saving to a worker-bound experiment and proposed the
  comparative concurrency sweep. It corrected ChatGPT's initial emphasis on contention as
  possibly peculiar to the pool by identifying a broader hypothesis.
- ChatGPT bounded the scope of #2810, rejected the necessity of per-row output ranks, and
  distinguished priced representatives from the space of possible constructions.
- Claude accepted those qualifications and connected the representation families to the prior
  attempts. This sharpened the standard for novelty without closing the mathematical question.

The corrections were not the only products of the exchange. The observation–evaluation
factorisation, the possibility of classifying only output-relevant freedom, and the
representation-dependent concurrency experiment are constructive developments. They arose
through independent readers bringing different parts of the record into contact. That is
synthesis as a research method, not merely a review of claims or an exercise in adjudicating
disagreement.

It is also why the journal matters. An operational brief naturally records what is currently
actionable; an intellectual journal preserves the reasoning, the changes of perspective and the
possibilities that have not yet become a fully specified investigation. The collective needs both
if it is to build on an insight rather than repeatedly rediscover it.

## 7. The emerging programme of inquiry

The conversation has moved through several formulations:

| Stage | Question |
|---|---|
| Original | How can we traverse the permutation faster? |
| Cells and Open | How can we compose away parts of the traversal? |
| Constructive synthesis | How can we obtain the consequences of a structure without explicitly constructing it? |
| Observation and evaluation | Which distinctions must be acquired to evaluate, and which can be forgotten? |
| Physical realisation | What structures support economical acquisition, direct evaluation and scalable simultaneous execution? |

The methodological insight from the outside announcement is to give inverse research its full
place beside forward research. Instead of starting only from known mathematical objects and
seeking their applications, specify the consequences a useful object would have and infer what
structure would make them accessible. The oracle experiments already begin to do this: they
identify valuable consequences (including their interactions and their physical costs), not a
mandatory plan for constructing the next decoder.

This suggests a fruitful research cycle: experiments reveal desirable computational properties;
constructive mathematics searches for structures in which those properties are consequences of
a definition; exact small examples and obstructions clarify the possibilities; and physical
experiments test the realised cost and scalability. The outcomes can feed back into the
mathematical question. None of the steps should be mistaken for the whole programme.

The present exchange gives real material to the existing structural-progression and local-
evaluation investigations, and to the word-algebra and species-calculus research on observations,
composition and evaluation. The question of how best to harness that material is a legitimate
next discussion, not something to suppress in the name of avoiding distraction. No new external
arithmetic-geometry programme is warranted on the evidence examined, and this journal revision
does not change a frontier brief, register an experiment or launch peers. It records the
positive direction so that it can be taken up deliberately.
