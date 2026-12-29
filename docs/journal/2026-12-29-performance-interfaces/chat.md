Louis, I think there's a particularly interesting research programme hiding inside what you've been doing. And I suspect the biggest opportunity is in **automating the discovery of useful mathematical representations**, including the representations used to reason about performance.

I've been through your mibz2 research journals, the Lean cost model, the permutation atlas, the ideal-parts methodology, and upigz's speculative decoding theorem.

You're considerably further along than I initially expected. Several things I would ordinarily recommend — causal profiling, cost semantics, counterfactual performance analysis, separating construction from consumption — you've already independently arrived at.

There are, however, some connections to theoretical computer science that I think could change how you approach this.

## 1. You're solving two remarkably similar mathematical problems

Consider what you're trying to do in each domain.

| | Decompression | Performance modelling |
|---|---|---|
| Starting object | Compressed representation | Program execution |
| Desired observation | Decoded bytes | Execution time |
| Expensive operation | Materialising intermediate states | Implementing and benchmarking candidates |
| Opportunity | Find a smaller sufficient representation | Find a smaller sufficient representation |
| Failure condition | Two distinguishable outputs become indistinguishable | Two materially different performances become indistinguishable |

Both are instances of **abstraction under an observational equivalence**.

Suppose you have an expensive function \(F\), and you want to factor it through a cheaper representation \(\phi\).

\[
\begin{aligned}
F &: X \rightarrow Y\\
\phi &: X \rightarrow A\\
g &: A \rightarrow Y\\[4pt]
F &= g \circ \phi
\end{aligned}
\]

The fundamental condition for such a factorisation to exist is

\[
\phi(x)=\phi(y)\implies F(x)=F(y)
\]

In other words, your representation must retain every distinction that matters to the consumer.

For performance, we can relax this to an approximate condition, within a specified environment and tolerance.

\[
\phi(x)=\phi(y)\implies
|\log T(x)-\log T(y)|\leq\epsilon
\]

Now the interesting question becomes **what is the cheapest representation satisfying that condition?**

That gives you a mathematical objective for designing the performance interface itself.

And you've already accumulated some excellent counterexamples with which to begin.

## 2. Your performance interface could refine itself

Take your [19 December cost map](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-cost-map.md).

You have a particularly beautiful natural experiment.

| Elimination kernel | Abstract algorithmic trace | i9 kernel time |
|---|---|---:|
| A | Identical | 25.67 ms |
| B | Identical | 23.37 ms |
| V6 | Identical | 18.75 ms |

All 233 blocks. Identical abstract costs. Substantially different performance.

This gives you something stronger than an observation that your model is inaccurate. **It gives you a mathematical certificate that this particular representation is insufficient.**

No amount of recalibrating the coefficients of that representation can distinguish these three executions.

Indeed, any deterministic predictor receiving only that identical representation must incur an absolute error of at least 3.46 ms on one of A and V6, taking those measured times as the targets.

That's an irreducible error imposed by the abstraction.

### Counterexample-guided abstraction refinement

There's an entire field of formal methods called **CEGAR**, originating in model checking, that I think you could borrow from here. Its basic procedure is to begin with a coarse abstraction and refine it when counterexamples expose distinctions that the abstraction has discarded. genui{"citation":{"ref":"turn650938639search24"}}

I'd adapt it to performance engineering.

```mermaid
flowchart TD
    A["Minimal performance representation"] --> B["Predict candidate differences"]
    B --> C["Measure selected candidates"]
    C --> D{"Material unexplained difference?"}
    D -->|Yes| E["Find indistinguishable executions"]
    E --> F["Identify a missing observable"]
    F --> G["Refine the representation"]
    G --> B
    D -->|No| H["Retain the current model"]
    H --> B
```

Your historical evidence already suggests a sequence of refinements.

| Counterexample | Missing distinction |
|---|---|
| A versus B | Bounds checks and generated instructions |
| B versus V6 | Store forwarding and register allocation |
| V6 kernel versus integrated V6 | Compiler-generated initialisation work |
| Zorich batching | Dependent accesses and branch behaviour |
| Single-worker versus concurrent walk | Shared-cache contention |

This gives the agent a much narrower task each time.

*Find the cheapest observable that separates these executions and generalises to other candidates.*

You could even formulate the selection of observables as a weighted **minimum test cover problem**. Each observable distinguishes some pairs of executions. Find a cheap collection that distinguishes all the materially different pairs in your evidence set. This is an established combinatorial optimisation problem. genui{"citation":{"ref":"turn510918503search23"}}

You would then validate that collection against unseen algorithmic families to prevent it simply memorising your history.

I haven't seen this particular combination applied to a decompressor performance interface. It's a research proposal, but one for which you already have much of the experimental material.

## 3. The paper I'd most like you to read is AutoLifter

[**Decomposition-Based Synthesis for Applying Divide-and-Conquer-Like Algorithmic Paradigms** — Ji et al.](https://arxiv.org/abs/2202.12193)

This is probably the closest match to what you're describing when you talk about wanting a more algebraic way of discovering algorithms.

The problem is called **lifting**.

Suppose we have a sequential computation \(f\), and we'd like to make it compositional.

\[
f(x\mathbin{+\!\!+}y)=f(x)\otimes f(y)
\]

Unfortunately, very often there is no suitable \(\otimes\). The individual results have thrown away information needed to combine them.

The trick is to discover an auxiliary function \(h\) such that the richer computation

\[
F(x)=(f(x),h(x))
\]

*does* admit a composition operator.

\[
F(x\mathbin{+\!\!+}y)=F(x)\otimes F(y)
\]

AutoLifter attempts to synthesise these auxiliary functions and their combinators automatically. The authors report solving 82 of 96 benchmark problems across six algorithmic paradigms. genui{"citation":{"refs":["turn776853546academia23","turn776853546search0"]}}

Think about this in relation to your own work.

- The BWT walk is a sequential computation.
- First-return induction discovers a different representation through which that computation can proceed.
- A DEFLATE chunk depends on preceding history.
- Symbolic decoding lifts its result into something that can be evaluated independently of that history.

You've been manually discovering instances of this general pattern.

**What if the agent's job were to invent the language of possible auxiliary functions, and a synthesiser searched that language for valid decompositions?**

That's potentially a considerable saving in tokens. You move combinatorial reasoning into software where results can be cached, enumerated, compared and mechanically falsified.

## 4. A concrete mathematical direction for upigz

Your [speculative decoding theorem](https://github.com/lmmx/upigz/blob/master/docs/journal/2026-11-22-speculative-theorem.md) is already very close to a particularly useful algebra.

Let

\[
W=\{0,\ldots,32767\}
\]

be the history positions, and let \(\Sigma\) be the byte alphabet.

A symbolically decoded chunk produces a sequence over

\[
\Sigma\sqcup W
\]

Every output position is either a known byte or a reference to an incoming history position.

Consequently, the outgoing history of a chunk can be represented by a function

\[
S_C:W\rightarrow\Sigma\sqcup W
\]

assuming a full incoming window, with the usual validity conditions for the start of a stream.

These functions compose by substitution.

For consecutive chunks \(A,B\),

\[
(S_A\star S_B)(i)=
\begin{cases}
b & S_B(i)=b\in\Sigma\\
S_A(j) & S_B(i)=j\in W
\end{cases}
\]

Composition is associative. The identity maps every history position to itself.

**You have a monoid of symbolic window transformations.**

That immediately permits parallel prefix computation in principle. Whether a parallel scan beats your current inexpensive sequential handoff is a separate performance question.

But I think there's something more interesting underneath it.

### Marker survival is a very coarse statistic

Your [kernel and parallel journal](https://github.com/lmmx/upigz/blob/master/docs/journal/2026-11-22-kernel-and-parallel.md) reports that on Wikidata:

- Markers survive throughout the entire 16 MiB sample.
- Between 7% and 48% of output symbols are markers.
- Only approximately 1,000–6,000 distinct incoming history positions are referenced.

That last observation is particularly interesting.

Imagine two DEFLATE chunks, each emitting exactly 32,768 bytes through repeated matches.

| | Chunk A | Chunk B |
|---|---:|---:|
| Match distance | 1 | 32,768 |
| Marker density | 100% | 100% |
| Last surviving marker | Final byte | Final byte |
| Distinct required history bytes | **1** | **32,768** |

Both constructions are possible because DEFLATE permits overlapping copies. genui{"citation":{"ref":"turn864308431view0"}}

The first chunk has retained just eight bits of information about its history. The second has retained 262,144 bits, assuming arbitrary incoming windows.

Your current marker-survival measure treats them identically.

### Measure the rank of the history transformation

Define

\[
r(S)=|\operatorname{im}(S)\cap W|
\]

The number of distinct incoming history positions that survive in the outgoing window.

Then there's a very useful elementary result:

\[
\boxed{r(S_A\star S_B)\leq
\min(r(S_A),r(S_B))}
\]

Composition can propagate, duplicate or discard dependencies. It cannot create new dependencies on the original history.

This gives you a monotonically decreasing structural parameter for DEFLATE.

And now you can ask a much more informative question than whether markers die.

**How quickly does the information carried from the original history collapse under successive compositions?**

I'd measure the following on actual Wikidata chunks.

| Quantity | What it tells you |
|---|---|
| Marker density | Volume of unresolved output |
| Distinct history references | Amount of incoming information required for all output |
| Outgoing rank | Information retained for subsequent chunks |
| Rank after 2, 4, 8, 16 compositions | Long-range dependency structure |
| Number of contiguous dependency intervals | Potential cost of a compact representation |
| Frequency distribution of references | Opportunities for specialising common dependencies |

You can compute these from the symbolic outputs you already generate.

This is the sort of structural census that worked so well for mibz2 with retained rows, run widths and the distribution of spelling lengths.

### There's also an exact backwards calculation

Given a set \(D\) of outgoing window positions that a subsequent computation actually needs, define

\[
\operatorname{need}_S(D)=
\{j\in W\mid \exists i\in D,\ S(i)=j\}
\]

Then

\[
\operatorname{need}_{A\star B}(D)=
\operatorname{need}_A(\operatorname{need}_B(D))
\]

This is backwards demand propagation.

It opens up an alternative to your current F1 re-decode proposal. You could investigate computing only the dependency closure of the required outgoing window positions during the first pass, leaving full byte production to the second.

You still have to parse the compressed stream. The opportunity is to avoid materialising most of the intermediate symbolic output.

There is relevant prior work here. Rapidgzip already exploits window sparsity for index compression, and Bille et al.'s [Decompressing Lempel-Ziv Compressed Text](https://arxiv.org/abs/1802.10347) develops techniques for extracting selected subsequences from LZ77 representations. The latter has assumptions about overlapping phrases that would need adapting for DEFLATE. genui{"citation":{"refs":["turn994882510search0","turn994882510academia34","turn994882510search35"]}}

I wouldn't claim novelty or a speedup yet. The interesting investigation is whether Wikidata's dependency structure makes a substantially cheaper constructor possible.

## 5. I'd change how you approach proofs of performance

You've already made the important distinction between the distillate and the projector.

I'd take it one step further and look specifically at **relational cost analysis**.

Most complexity analysis asks:

\[
\operatorname{cost}(P,x)\leq f(x)
\]

What you're usually interested in is:

\[
\operatorname{cost}(P',x)-
\operatorname{cost}(P,x)\leq g(x)
\]

These can be very different problems in terms of proof difficulty.

If two implementations share 95% of their computation, proving their absolute costs independently involves a great deal of redundant work. A relational proof can exploit their shared structure.

[**Relational Cost Analysis for Functional-Imperative Programs** — Qu et al.](https://arxiv.org/abs/1812.04090) develops a type-and-effect system for precisely this kind of reasoning, including programs that manipulate mutable arrays. genui{"citation":{"ref":"turn976735539search0"}}

For your purposes, I'd generalise the cost from a scalar into a collection of resource observations.

\[
\Delta C =
\begin{pmatrix}
\Delta\text{ operations}\\
\Delta\text{ dependent loads}\\
\Delta\text{ stores}\\
\Delta\text{ materialised bytes}\\
\Delta\text{ dependency depth}\\
\Delta\text{ peak live storage}
\end{pmatrix}
\]

Some components need richer composition laws than ordinary addition. Dependency depth, for example, behaves differently under sequential and parallel composition.

Then each algorithmic transformation should ideally come with:

- A proof of semantic equivalence.
- A derivation of its resource changes.
- Preconditions under which those changes hold.
- An empirical projection of those changes onto the target machine.

You can reuse the first three across hardware generations. Only the final projection inherently needs recalibration for different hardware.

This is where I'd invest in Lean.

## 6. Calibration is a decision theory problem

This is possibly the biggest immediate opportunity to reduce your resource consumption.

Your [performance interface and ideation journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-18-performance-interface-and-ideation.md) reports that an earlier historical model predicted the direction of 28 of 30 changes correctly, while achieving a rank correlation of only 0.20 for their magnitudes.

That's a useful illustration of how different calibration objectives can be.

There are at least four distinct questions.

| Objective | Evaluation |
|---|---|
| Will this improve performance? | Directional accuracy |
| Which candidate should we implement first? | Ranking accuracy |
| How much faster will it be? | Magnitude error |
| Is further investigation worthwhile? | Decision regret |

I'd prioritise the last one.

Suppose your agent can choose between:

- An algebraic calculation.
- A transformation of an existing trace.
- A simulated cache execution.
- An isolated benchmark on the research VM.
- An integrated benchmark on the i9.

Each has a different cost, predictive power and systematic bias.

This is precisely the setting studied in **multi-information source optimisation**.

[Poloczek, Wang and Frazier's paper](https://arxiv.org/abs/1603.00389) develops a knowledge-gradient approach to selecting among information sources with differing costs, uncertainties and biases. genui{"citation":{"ref":"turn915997568academia34"}}

The simplified version of the idea is to choose the experiment maximising

\[
\frac{
\mathbb E[\text{improvement in the eventual decision}]
}{
\text{cost of obtaining the evidence}
}
\]

Your denominator could include agent tokens, CPU seconds, implementation effort and workstation queue occupancy.

This has an interesting consequence. Sometimes the most valuable experiment would be one that improves your projector's understanding of a whole family of candidates, even if the individual candidate being tested is unlikely to win.

### Be particularly careful about selection bias

Your performance interface rejects candidates before implementation. Consequently, you mainly acquire ground truth for candidates that survive the interface.

Over time, that can produce an apparently well-calibrated model that systematically discards an entire class of good ideas.

I'd reserve a small random sample of rejected candidates for independent evaluation, stratified by mechanism and predicted outcome. Even a modest audit would give you evidence about false negatives that your existing successful-candidate history cannot provide.

And I'd validate against held-out *algorithmic families*, so that twenty closely related variants don't masquerade as twenty independent demonstrations of predictive accuracy.

## 7. What I would actually build

I would aim for a small typed language capable of describing decompression algorithms through several interpretations.

```mermaid
flowchart TD
    A["Typed algorithm description"]
    A --> B["Reference semantics"]
    A --> C["Resource semantics"]
    A --> D["Executable implementation"]
    A --> E["Algebraic transformations"]
    B --> F["Equivalence proofs"]
    E --> F
    C --> G["Performance projectors"]
    D --> H["Hardware measurements"]
    G --> I["Calibration and refinement"]
    I --> E
```

The important engineering principle is **one description, multiple interpreters**.

For example, a DEFLATE match operation might be interpreted as:

- Copying actual bytes.
- Propagating symbolic history references.
- Computing dependencies backwards.
- Counting abstract work.
- Emitting memory-access events.
- Generating optimised Rust.

You would have a common vocabulary of operations and transformations, with reusable laws.

The agent could then spend its intelligence on inventing new primitives, conjecturing laws and identifying counterexamples. Much of the repetitive work of evaluating consequences could be performed mechanically.

I'd look at [Exo](https://exo-lang.dev/) for inspiration on how to design explicit, composable program transformations with a controllable performance model. Its domain is predominantly numerical kernels, but the language-design ideas transfer. genui{"citation":{"refs":["turn145630975search0","turn145630975academia24"]}}

## My recommended reading order

| Priority | Research | What I'd borrow |
|---|---|---|
| 1 | [AutoLifter](https://arxiv.org/abs/2202.12193) | Synthesis of auxiliary representations |
| 2 | [Multi-Information Source Optimization](https://arxiv.org/abs/1603.00389) | Choosing which experiments deserve resources |
| 3 | [Relational Cost Analysis](https://arxiv.org/abs/1812.04090) | Proving differences between implementations |
| 4 | [Counterexample-Guided Abstraction Refinement](https://web.stanford.edu/class/cs357/cegar.pdf) | Systematically discovering missing distinctions |
| 5 | [Decompressing Lempel-Ziv Compressed Text](https://arxiv.org/abs/1802.10347) | Computing selected output without full materialisation |
| 6 | [Learning to Optimize Tensor Programs](https://arxiv.org/abs/1805.08166) | Learning to rank implementation candidates |
| 7 | [Exo 2](https://arxiv.org/abs/2411.07211) | Representing optimisation as a programmable activity |

## Where I think the really interesting research lies

Your ideal-parts matrices ask what would happen if a particular computation became arbitrarily cheap.

Your performance interfaces ask what would happen if the computation were implemented differently.

There's a third question that I think deserves to become a first-class research activity alongside them.

**What information does the next computation actually require, and what is the cheapest way of producing exactly that information?**

That question encompasses your first-return induction work, the permutation atlas, symbolic DEFLATE decoding, backwards demand propagation and the design of the performance interface itself.

It also suggests a rather attractive division of labour between mathematical reasoning and agentic development.

Mathematics determines which distinctions are necessary. Synthesis searches for representations preserving those distinctions. Performance interfaces price their implementations. Hardware experiments resolve the remaining uncertainty.

If I were starting with upigz tomorrow, I'd begin with the symbolic transformation algebra and the dependency-rank census. It's small enough to formalise properly, cheap enough to investigate using your existing decoder, and capable of telling you whether there is a genuinely different algorithm hiding underneath the current two-pass design.
