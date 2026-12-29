I think Dot has identified something quite fundamental here. Having read the two Exo papers and gone back through the more recent mibz2 journals, I'd take the idea a little further.

**What I would like to see you externalise is the process of deriving an efficient implementation from a mathematical object.**

That includes considerably more than scheduling. It includes decisions which, at present, are being made through conversations with agents, recorded in journals, rediscovered by other agents, and ultimately embodied in fairly intricate Rust.

The observation about Blood is quite important. I'd keep Rust as the implementation language. You've already invested heavily in understanding its compilation behaviour, its memory model, its performance characteristics and increasingly its relationship with Lean. There would have to be an extraordinary advantage to justify abandoning that investment.

What interests me is the possibility of building a *programmable optimisation practice* around Rust.

And I think there's a rather compelling architecture for this emerging from several different research traditions.

---

# 1. What Exo actually discovered

There are two separate contributions in Exo which are worth distinguishing.

### Exo 1 — Externalising the machine

The original [exocompilation paper, PLDI 2022](https://www.cs.cornell.edu/~yuka/pdf/exo_pldi2022_full.pdf) allows programmers to define properties of a target machine outside the compiler.

These include:

- Specialised memories.
- Hardware instructions.
- Configuration registers and their state.
- The relationship between an instruction and the computation it implements.

You can define an instruction by describing its semantics and subsequently replace a region of a programme with that instruction, subject to the compiler's equivalence checks. genui{"citation":{"ref":"turn455035330view1"}}

This is already appealing for mibz2. Imagine maintaining a library of operations such as:

- An AVX2 implementation of a move-to-front operation.
- A carryless-multiplication implementation of CRC.
- A packed interval manipulation.
- A word-sized overlapping copy.
- A BMI2 implementation of bit extraction.

Each has a mathematical meaning, a particular implementation, a domain of applicability and physical resource requirements.

### Exo 2 — Externalising the optimiser

This is the really exciting part.

[Exo 2: Growing a Scheduling Language](https://arxiv.org/abs/2411.07211) identifies three facilities that make it possible to build new scheduling operations as ordinary library functions.

| Facility | Purpose |
|---|---|
| **Action** | Transform a programme. |
| **Inspection** | Interrogate its current structure and properties. |
| **Reference** | Identify a particular part of the programme, including across transformations. |

They call this AIR.

The reference mechanism is particularly clever. A schedule can retain a cursor pointing at a loop or statement, perform several rewrites, and recover the corresponding location in the transformed programme through cursor forwarding.

The authors demonstrated scheduling libraries across more than 80 high-performance kernels, reporting an order-of-magnitude reduction in scheduling code. genui{"citation":{"refs":["turn455035330view0","turn455035330view2"]}}

What strikes me about this is that **they have made the expertise of a performance engineer an executable and composable artefact**.

That is almost exactly what I think your agentic research programme needs.

You've already externalised a great deal of your accumulated expertise into the frontier, journals, claims, experimental protocols and projectors. Much of it is still expressed as natural language that the next agent has to understand and apply.

Exo suggests that some of that expertise could instead become functions.

# 2. Where Exo itself would struggle with your work

There is a fairly hard mathematical distinction here.

The original Exo language imposes quasi-affine restrictions on integer control expressions. Those restrictions are instrumental in making its programme analyses tractable. genui{"citation":{"ref":"turn862078707view0"}}

Consider the difference between these two computations.

```rust
for i in 0..n {
    output[i] = input[2 * i + 1];
}
```

and

```rust
for i in 0..n {
    p = links[p];
    output[i] = labels[p];
}
```

In the first, the addresses are algebraic functions of the iteration index.

In the second, the address of the next operation is itself the result of the previous operation.

Almost all the really interesting mathematical work in mibz2 concerns getting out of the second situation.

The distinction becomes even greater when you consider first-return induction. You're changing:

- The set on which the computation operates.
- The representation of the permutation.
- The number of operations.
- The meaning of an individual operation.
- The relationship between a traversal and the text it emits.

That's beyond an ordinary loop transformation.

I'd distinguish five levels of optimisation in your work.

| Level | mibz2 example | upigz example |
|---|---|---|
| **Algorithm** | First-return induction | Speculative decoding |
| **Representation** | Word-labelled interval exchanges | Symbolic history |
| **Scheduling** | Interleaved independent walks | Parallel chunk execution |
| **Storage** | Borrowing unwritten output | Circular history buffer |
| **Lowering** | Narrow links and direct stores | Word copies and BMI2 extraction |

Exo has many useful ideas for the lower three levels. Your Lean mathematics is exceptionally well positioned to address the upper two.

The opportunity is to connect them.

# 3. The language I think you actually want

There are several other research projects that contribute different pieces to this picture.

| Research project | Contribution I'd borrow |
|---|---|
| [Exo 2](https://arxiv.org/abs/2411.07211) | Programmable, reusable optimisation operations |
| [Finch](https://arxiv.org/abs/2404.16730) | Representations that determine how iteration proceeds |
| [Strymonas](https://arxiv.org/abs/2412.15768) | Elimination of intermediate streams through construction |
| [Fiat](https://adam.chlipala.net/papers/FiatPOPL15/) | Derivation of implementations through verified representation refinement |
| [Lean-MLIR](https://arxiv.org/abs/2407.03685) | Reusable infrastructure for proving programme rewrites |
| [AutoLifter](https://arxiv.org/abs/2202.12193) | Discovery of auxiliary information needed for composition |
| [Anneal](https://github.com/google/anneal) | Connecting particular Rust implementations with Lean verification |

Of these, I would spend some time with **Finch, Strymonas and Fiat** in particular. I think each addresses something Exo leaves open for you.

## Finch — Representations as computational behaviour

[Finch: Sparse and Structured Tensor Programming with Control Flow](https://arxiv.org/abs/2404.16730) is a 2024 language project that supports sparse structures, run-length encoding, repeated values, blocks and other structured representations.

Its compiler specialises the control flow of a programme according to the structure of the data it operates on. genui{"citation":{"ref":"turn859340111view1"}}

This is particularly relevant to mibz2.

Consider an abstract sequence of bytes.

It might be represented as:

- Individual bytes.
- Runs.
- Intervals carrying byte labels.
- Concatenations of words.
- References into an existing tape.
- An induced permutation whose traversal spells those words.

A conventional interface would make these interchangeable by requiring each to implement something like `Iterator<Item = u8>`.

Unfortunately, that destroys much of the reason for having the richer representation in the first place.

If a run consists of 15,000 copies of a byte, you want the consumer to have the opportunity to operate on that entire run as one object.

Finch offers the more interesting conception that **a representation should expose the structure of its efficient traversal to the compiler**.

That seems exceptionally appropriate to your work.

Imagine the following abstract capabilities.

| Representation | Efficient operations it exposes |
|---|---|
| Dense bytes | Contiguous loads, slicing |
| Run list | Skip, extend, split, count |
| Interval exchange | Translate, restrict, induce |
| Word-labelled exchange | Concatenate, traverse, spell |
| Symbolic history | Substitute, compose, restrict |
| LZ77 token stream | Literal emission, periodic copying |

The agent would be able to ask which transformations are available given the current representation, and which representations make a desired computation cheap.

## Strymonas — Eliminating intermediate representations

I think you'll particularly appreciate [Complete Fusion for Stateful Streams](https://arxiv.org/abs/2412.15768).

Strymonas develops an equational theory for stateful stream computations, using staging and normalisation to turn compositions of stream operations into imperative loops without the intermediate objects and closures associated with the abstractions. Its authors have implemented this for C and OCaml generation. genui{"citation":{"ref":"turn859340111view0"}}

Now consider your [26 December article about reusing information between stages](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-26-using-what-the-last-stage-already-knew.md).

Your old move-to-front stage:

1. Discovered a run.
2. Encoded it as a two-byte record.
3. Stored it.
4. Had Pass 1 read the record.
5. Classified it by length.
6. Distributed it into the appropriate data structure.

You subsequently realised that you could perform the classification and distribution directly during run discovery.

This is precisely the kind of discovery that a sufficiently rich fusion language ought to make routine.

The direct implementation is a specialisation of something conceptually like

\[
\operatorname{classify} \circ \operatorname{recoverRuns}
\]

under the observation that the intermediate list has a single consumer and its elements can be dealt with incrementally.

Now imagine the operations in your research language included:

```rust
let runs = recover_runs(mtf);

let plan = runs
    .classify(short_run_threshold)
    .distribute_by_symbol()
    .collect_into(pass1);
```

And a scheduling operation could ask:

```rust
let fused = fuse_producer_consumer(runs, pass1)?;
```

This is illustrative pseudocode. The interesting part is what `fuse_producer_consumer` would know.

It would have to establish:

- That the consumer can operate incrementally.
- That the intermediate collection has no other observable uses.
- That ordering is preserved where required.
- That failure and fallback behaviour remain valid.
- That storage for the result is available at the appropriate time.

Once you've expressed those conditions, the problem becomes reusable.

There is a larger research opportunity here than eliminating that particular list, which you've already done. You could systematically analyse every boundary between stages in both decompressors.

## Fiat — Verified representation changes

[Fiat: Deductive Synthesis of Abstract Data Types in a Proof Assistant](https://adam.chlipala.net/papers/FiatPOPL15/) is an older piece of work, from 2015, that I suspect is more directly relevant to your Lean aspirations than most contemporary compiler projects.

Fiat starts with a declarative specification of an abstract data type. A succession of refinements introduces implementation decisions, retaining a machine-checkable proof of the derivation. The authors demonstrate considerable automation in deriving implementations from representation decisions. genui{"citation":{"ref":"turn893039612search0"}}

That is remarkably close to what you have already begun constructing for mibz2.

Your mathematical model identifies a permutation and the labels associated with it.

You then have multiple ways of representing those objects, all of which are supposed to preserve the relevant observation.

In Lean terms, the important entity is a representation relation.

\[
R : \text{AbstractState} \rightarrow
\text{ConcreteState} \rightarrow \mathrm{Prop}
\]

A concrete operation \(g\) implements an abstract operation \(f\) if, under appropriate preconditions,

\[
R(a,c)\implies R(f(a),g(c)).
\]

Once you have that, representation changes can become composable proof steps.

And you've already got a striking example in the [Anneal elimination-chain trial](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-anneal-trial.md), particularly the bridge between the concrete arena and `WordIET`.

I think that relationship deserves to become a central organising principle of the optimiser.

---

# 4. A concrete discovery from comparing mibz2 and upigz

While reading your two implementations, I found something which gives a rather good illustration of why this would be useful.

### The same optimisation problem occurs in both decompressors

In mibz2, you [borrow the unwritten portion of the output buffer](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-22-unwritten-output-as-scratch-space.md) as temporary storage.

There is a trap which your journal describes very nicely.

The spelling operation can write a whole machine word, then advance the output position by the actual length of the word being spelled.

Those are different quantities.

The surplus bytes are usually harmless because the next spelling operation overwrites them.

Until, of course, there's something valuable in the surplus space.

Now look at [upigz's `fast.rs`](https://github.com/lmmx/upigz/blob/master/src/fast.rs).

The machine-word match copying kernel performs five word copies unconditionally, followed by further groups of five as required.

The implementation explicitly allows the copy to overshoot the logical match length.

It works under the existing output-margin invariant.

But consider what happens when you implement your proposed ring-buffer pass.

### A legal transformation can invalidate another legal transformation

Suppose you have an exactly 32,768-symbol circular history buffer.

It is full.

You encounter a length-three match at distance one.

The optimised distance-one path writes several whole words of the repeated symbol, advancing the logical cursor by three.

In a linear buffer, the extra writes land in future output space.

In the circular buffer, they can overwrite **previous history which is still live**.

A subsequent distance-32,768 match can read one of those overwritten positions.

For example:

| Operation | Correct behaviour | Naively composed optimisations |
|---|---|---|
| History initially full | Position 3 contains `Y` | Position 3 contains `Y` |
| Copy three `X` symbols | Positions 0–2 become `X` | Surplus writes also change position 3 |
| Next match reads maximum distance | Reads `Y` | Reads `X` |

This is a counterexample to naively composing your existing fast copy with an exact-size ring. It isn't a bug in the current linear implementation.

What's particularly interesting is that it's the same mathematical problem that you've already solved in mibz2.

**The physical write footprint of an operation is larger than its logical effect.**

I'd really like that to be something you prove and express once across the two projects.

## An algebra of storage effects

For an operation, record at least:

\[
E =
\left(
R,\;
W_{\mathrm{logical}},\;
W_{\mathrm{physical}},\;
L,\;
\Delta
\right)
\]

where:

- \(R\) is the region read.
- \(W_{\mathrm{logical}}\) is the region whose contents are intentionally changed.
- \(W_{\mathrm{physical}}\) is everything physically written.
- \(L\) is the storage whose contents remain live.
- \(\Delta\) is the logical cursor advance.

A simple sufficient condition for permitting surplus stores is that their physical footprint misses all additionally protected live storage.

\[
(W_{\mathrm{physical}}\setminus W_{\mathrm{logical}})
\cap L_{\mathrm{protected}}=\varnothing
\]

You'd also need rules for aliasing, overlapping reads, within-operation ordering and fallback paths. The simple condition is a starting point.

Now you have reusable optimisation operations of the following kind.

```rust
allow_overwrite(region, max_surplus)
borrow_dead_storage(source, destination)
fold_storage(buffer, capacity)
relocate_live_region(source, destination)
```

Each has explicit proof obligations.

If you compose `allow_overwrite` with `fold_storage`, the latter must establish that the former's assumptions still hold.

The optimiser might propose extra slack, splitting copies at the wrap boundary, or selecting an exact-copy implementation near the boundary.

This is a much more powerful research asset than separate journal entries explaining how two different decompressors encountered essentially the same problem.

---

# 5. How I would connect this to Lean

The recent [27 December integrated Lean formalisation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-27-lean-bzip2-integrated.md) makes this a particularly good time to consider the architecture.

You have now invested substantial effort into bringing the mathematical objects and decoding stages together.

The journal is very clear about the remaining distance between the functional Lean specification and production Rust. That includes memory layout, SIMD operations, synchronisation and some error behaviour.

I'd use the mathematical development as the semantic foundation for a collection of independently reusable transformations.

A transformation would conceptually contain the following.

```lean
structure Rewrite (A B : Type) where
  apply : A → B
  requires : A → Prop
  correct :
    ∀ a, requires a →
      observeB (apply a) = observeA a
```

This is a simplified sketch, with the observation functions supplied by the surrounding theory. Real transformations would often need relations between states, quantified environments and equivalence of error behaviour.

On top of that, separately:

```lean
structure CostChange where
  operations     : Int
  loads          : Int
  stores         : Int
  allocation     : Int
  dependencySpan : Int
```

I'd expect the actual resource semantics to be parameterised by input and execution context, with laws appropriate to each resource.

The important feature is composability.

```mermaid
flowchart TD
    A["Mathematical specification"] --> B["Representation refinement"]
    B --> C["Algorithmic transformation"]
    C --> D["Schedule"]
    D --> E["Storage layout"]
    E --> F["Rust implementation"]
    B --> G["Lean proof obligations"]
    C --> G
    D --> G
    E --> G
    F --> H["Implementation verification"]
    G --> H
```

If each transformation preserves the relevant observations, the composition theorem becomes routine.

It would be deeply unsatisfactory if every time you decided to use a different representation of a link, an agent had to re-establish the entire relationship between the BWT and the decoder.

You want to discharge only the new obligation introduced by that particular change.

### What about Lean-MLIR?

There is relevant recent work in [Verifying Peephole Rewriting in SSA Compiler IRs](https://arxiv.org/abs/2407.03685), from the Lean-MLIR project.

They have formalised a generic intermediate representation in Lean, with infrastructure for defining and proving local rewrites across different domain-specific languages. Their examples include bitvector operations and structured control flow. genui{"citation":{"ref":"turn859340111view2"}}

I'd investigate that for the relatively low-level operations in your kernels.

For example:

- Rewriting packed fields.
- Combining shifts and masks.
- Simplifying the arithmetic of a bit buffer.
- Proving that a narrower integer operation preserves the required observation.
- Removing a conditional under a proved invariant.

I would keep the higher-level first-return and interval-exchange mathematics in its existing, natural Lean formulation.

Trying to express all of that as an SSA programme would be an enormous undertaking with questionable returns.

## A way to keep the trusted machinery small

The architecture I particularly like is **proof-producing optimisation**.

The optimiser itself can be relatively untrusted.

It can use Python, Rust, an LLM, constraint solvers or heuristics to discover a sequence of transformations.

It produces a derivation which a much smaller checker can validate.

This is an extremely attractive arrangement for agentic development. You can let agents experiment with quite adventurous optimisation strategies without having to trust their implementation of those strategies.

Of course, the remaining connection to emitted Rust still requires attention. A proved transformation of a mathematical model does not automatically establish that the generated source, compiled binary or unsafe operations implement that transformation. Your Anneal work is directly relevant to narrowing that gap.

---

# 6. The missing relationship with your performance interfaces

This is where I think there's a potentially original contribution.

Your existing performance interfaces allow queries such as:

- What happens if this table becomes half the size?
- What happens if I eliminate a stage?
- What happens if I interleave two independent walks?
- What happens if I use a circular buffer?
- What happens if these stores bypass the cache?

I went back through the [projector implementation and documentation](https://github.com/lmmx/mibz2/blob/master/research/projectors/README.md).

You already have a rather intriguing partial implementation of a scheduling language.

The difference is that your transformations currently operate on **evidence of execution**.

Exo-style transformations operate on **programmes that produce executions**.

I'd like to bring those two together.

```mermaid
flowchart TD
    A["Proposed transformation"] --> B["Legality and preconditions"]
    B --> C["Transformed algorithm"]
    C --> D["Rust implementation"]
    C --> E["Predicted resource effects"]
    D --> F["Compiled code and execution"]
    E --> G["Performance projectors"]
    F --> H["Observed resource effects"]
    G --> I["Calibration"]
    I --> J["Future transformation choices"]
```

For a transformation \(\tau\), and a distillate function \(D\), ideally you'd like a corresponding transformation \(\widehat{\tau}\) on the distillate such that

\[
\boxed{
D(\tau(P),x)=
\widehat{\tau}(D(P,x))
}
\]

Where equality is too strong, you might establish equality of particular observations, a bound or an explicitly empirical approximation.

This equation captures a really interesting property.

**When can I predict the performance consequences of a programme transformation without implementing it?**

When the distillate contains enough information to derive the relevant changes.

### Classify transformations by how well they admit this shortcut

| Transformation | What might be determined analytically | What still needs measurement |
|---|---|---|
| Narrow certain 32-bit links to 16 bits | Logical storage reduction | Register pressure, forwarding, code generation |
| Eliminate a single-use run list | Removed logical reads and writes | Fused-loop throughput |
| Fold storage into a ring | Address mapping under a valid schedule | Wrap overhead and cache behaviour |
| Interleave independent walks | Available dependency parallelism | Actual issue rate and spills |
| Replace scalar CRC with a vector kernel | Equivalent polynomial operation | Throughput and contention |
| Change the induction algorithm | Structural work through new semantics | Construction and consumption costs |

This would let the agent know when a cheap projection is legitimate and when it needs a more expensive observation.

## Your V6 experience illustrates why this matters

Your [core projector journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-core-projector.md) records:

- A cold `memmove` path inducing register spills.
- A 16-bit store subsequently read through a 32-bit load.
- State being unnecessarily reloaded.
- Improvements of approximately 28–31% from addressing those issues.

The later cost-map work shows that the integrated V6 change introduced around 1.8 million `memset` calls during construction, consuming most of the kernel improvement.

A performance-aware representation transformation ought to know that it changes the layout and initialisation of an arena.

It could therefore automatically request the following analyses.

```text
Inspect load/store width consistency.
Inspect compiled initialisation.
Inspect new external calls.
Inspect register spills.
Reprice construction and elimination together.
```

You would encode this expertise once in the transformation library.

The next agent would inherit it whenever it used the transformation.

And importantly, these inspections would actually run. They wouldn't occupy several paragraphs of instructions that an agent needs to keep in its working context.

---

# 7. Where the token savings really come from

I think the economics of this are slightly different from ordinary compiler engineering.

A traditional compiler writer is largely concerned with the execution cost of the generated programme and the compilation cost.

You have a third cost that is becoming very significant.

\[
\begin{aligned}
C_{\mathrm{research}}={}&
C_{\mathrm{reasoning}}\\
&+C_{\mathrm{implementation}}\\
&+C_{\mathrm{verification}}\\
&+C_{\mathrm{compilation}}\\
&+C_{\mathrm{measurement}}
\end{aligned}
\]

Your objective is to reduce the amount of research expenditure required to obtain a useful improvement.

The natural language agent is currently doing a great deal of work that could ultimately be ordinary computation.

For instance:

| Current agent activity | Potential replacement |
|---|---|
| Reading journals to discover previously failed variants | Querying structured transformation outcomes |
| Reconstructing the legality of an optimisation | Instantiating existing proof obligations |
| Writing another experimental Rust kernel | Applying a parameterised transformation |
| Explaining how memory traffic would change | Evaluating resource semantics |
| Deciding what to inspect in assembly | Running transformation-specific inspections |
| Discovering two proposed variants are equivalent | Comparing canonical representations |
| Designing another benchmark harness | Instantiating a standard comparison |
| Re-explaining why a combination failed | Reusing a stored counterexample |

The greatest savings would arise when a whole family of research questions can be answered without another LLM invocation.

### The agent becomes a language designer

Instead of asking an agent to invent twenty new implementations, you might ask it to invent one new optimisation operation that generates twenty implementations.

Instead of asking it to reason about twenty combinations of optimisations, you might ask it to identify one missing compositional law.

Instead of asking it to propose a fresh explanation for an inaccurate performance projection, you might give it the smallest pair of programmes that the current abstraction fails to distinguish.

This gives the agent considerably more intellectual leverage.

It also allows a type of cumulative progress that is difficult to achieve with journals alone.

---

# 8. What I would build first

I'd resist the temptation to start by writing a new general-purpose intermediate representation for decompression.

There is a very small experiment available that could tell you whether this entire direction is worth pursuing.

## Experiment A — A programmable storage transformation library

Take the storage operations shared by mibz2 and upigz.

Define a small vocabulary.

| Operation | Meaning |
|---|---|
| `Read` | Observe a region |
| `Write` | Produce a logical result |
| `WideWrite` | Physically write more than is logically produced |
| `Advance` | Advance the logical cursor |
| `Retain` | Require previous values to remain available |
| `Release` | End a region's lifetime |
| `Borrow` | Use currently unneeded storage |
| `Relocate` | Move live contents |
| `Fold` | Introduce circular addressing |

Give that vocabulary:

1. An executable reference interpretation.
2. A Lean model of storage validity.
3. An interpretation producing memory effects compatible with the projectors.
4. A small number of hand-written Rust implementation templates.

Then attempt to recover two independently useful optimisations from it.

- mibz2's borrowed output scratch space.
- upigz's circular speculative history buffer.

Require it to reject the invalid wide-write composition described above.

That last requirement is particularly valuable. A system which successfully expresses the optimisations but cannot detect their dangerous interactions will have achieved relatively little.

## Experiment B — A fusion language for decoder stages

Select two or three known examples.

- mibz2 move-to-front into Pass 1.
- upigz symbol resolution into CRC calculation.
- upigz decoding into different history consumers.

Give each stage a description of:

- What it consumes.
- What it produces.
- What state it carries.
- Whether it can suspend.
- What ordering it requires.
- What it observes on failure.

See whether a common fusion operation can reproduce useful existing implementations, then attempt one previously unimplemented combination.

## Experiment C — Parameterised lowering of LZ77 match copies

The existing `Sym` abstraction in upigz is already a promising entry point.

It explicitly differentiates byte and 16-bit representations, with respectively eight and four symbols per eight-byte word.

Externalise the remaining decisions:

- Word width.
- Number of unrolled words.
- Minimum distance for a particular copy strategy.
- Splat strategy for distance one.
- Tail handling.
- Permitted surplus writes.
- Ring wrapping.
- Bounds-check strategy.

You would get a surprisingly substantial family of variants from a very small specification.

For example, even a modest search space of

\[
3\times5\times4\times3\times3\times2
=1080
\]

combinations would be impractical for an LLM to implement individually, while being perfectly reasonable for a generator to enumerate.

The legality rules should eliminate invalid combinations. The performance interfaces should eliminate or deprioritise many of the remaining candidates. Actual compilation and hardware testing can be reserved for the informative survivors.

This is probably the easiest place to establish a measurable saving in agent computation.

---

# 9. What would merely move the complexity?

There are some things I would be quite wary of.

### Building a universal decompression IR

You could spend months designing a language capable of expressing every algorithm in both projects.

Whenever you discover an interesting new mathematical construction, you might then discover that your language cannot express it.

That would make the research language an impediment to research.

I'd let new mathematical primitives initially exist as ordinary Lean definitions and Rust implementations. Promote them into the reusable transformation vocabulary when you identify opportunities for repeated application.

### Treating every optimisation as an equality

Some optimisations depend on assumptions about:

- Memory availability.
- Input validity.
- Error observability.
- The presence of a fallback.
- Available machine features.
- The consumer's requirements.

You need conditional refinement and explicit preconditions. An unrestricted equality-rewriting system would lose important distinctions.

### Trying to prove physical performance

You could build an extraordinarily sophisticated formal model of your workstation and still fail to predict the effect of an unexpected LLVM lowering decision.

I'd preserve the division of labour you've begun establishing.

| Layer | Appropriate standard of evidence |
|---|---|
| Mathematical equivalence | Proof |
| Abstract resource changes | Proof or exact evaluation |
| Generated instruction properties | Inspection or translation validation |
| Microarchitectural cost | Calibrated prediction |
| Integrated throughput | Measurement |

### Generating an enormous variant space

A programmable optimiser can easily create a new problem in which generating a million candidates becomes trivial and evaluating them consumes every available resource.

This is where the performance interfaces and decision-theoretic approach from our previous conversation become especially valuable.

Search should be progressively informed by uncertainty, evidence and the worth of obtaining more information.

### Requiring the language to generate all production Rust

I wouldn't make that an initial objective either.

The system could be fantastically useful purely as an experimental instrument that derives candidate implementations, establishes their legality at the model level and prices them.

A winning candidate can be rendered into straightforward, readable Rust for production, subject to checking that it corresponds to the model.

That keeps the resulting libraries maintainable.

---

# 10. How I'd judge whether this research has succeeded

I'd actually give the research infrastructure its own performance evaluation.

Take a historical sequence of optimisations whose eventual outcomes are known. Give the system access only to the earlier state and ask it to recover or explore those improvements.

Measure:

| Metric | What it establishes |
|---|---|
| Agent tokens per evaluated candidate | Reasoning economy |
| Agent tokens per useful discovery | Research productivity |
| Implementation time per candidate | Reuse of transformations |
| Proportion rejected before compilation | Analytical leverage |
| Proportion rejected before workstation testing | Projector effectiveness |
| Incorrectly rejected winners | Search bias |
| Proof effort per new variant | Compositionality |
| Previously unseen successful transformations | Actual discovery capability |

I'd be particularly interested in whether the marginal cost of investigating a further optimisation decreases as the library grows.

That is the economic justification for the whole endeavour.

---

# My overall view

I think you have independently developed three of the components of a potentially very interesting research system.

- **Lean mathematics** describes what computations mean and why certain transformations are valid.
- **Performance interfaces** describe the resources consumed by computations and support counterfactual reasoning.
- **Agentic development** discovers new mathematical constructions, implementation strategies and defects in the existing models.

Exocompilation suggests a fourth component.

- **A programmable algebra of implementation decisions** connects the other three.

The longer-term architecture I'd aim for is something like this.

```mermaid
flowchart TD
    A["Agent proposes a new transformation"] --> B["Transformation library"]
    C["Lean mathematics"] --> B
    B --> D["Generate legal candidates"]
    D --> E["Evaluate abstract costs"]
    E --> F["Calibrated performance interfaces"]
    F --> G["Select informative experiments"]
    G --> H["Rust compilation and measurement"]
    H --> I["Refine accumulated knowledge"]
    I --> B
    I --> F
    I --> A
```

There is something I find especially attractive about this approach for your particular projects.

Every successful investigation could leave behind more than a faster decompressor. It could leave behind a new operation that makes subsequent investigations cheaper.

Every failed investigation could leave behind more than a negative result. It could leave behind a mechanically applicable condition explaining why an entire class of implementations cannot work, or why its predicted benefit was illusory.

**The research programme itself would become progressively more computationally efficient.**

And if I had to choose where to begin, I'd take the shared storage-effects problem, particularly the relationship between logical writes, physical writes and live storage. It is small, genuinely common to both projects, mathematically tractable, and already has real examples of subtle mistakes that an effective system should be capable of preventing.

That would be a much more revealing demonstration of the potential of exocompilation for your work than porting either decompressor into Exo.
