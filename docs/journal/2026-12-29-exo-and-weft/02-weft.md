Oh, this is very interesting. I've read through the [Weft paper](https://arxiv.org/abs/2612.40002), including the compiler implementation, cost comparison and experimental ablations.

**I think you've identified a genuine connection, and it's a deeper one than the terminology initially suggests.**

There is a distinction between what Weft means by *state* and what you mean by worker/host state. But I think the two ideas are complementary, and combining them would give you something particularly useful for your research programme.

There's also a section of the paper I think you'll find even more interesting than Table 1. It's **Equation 8 and Table 8**.

## 1. What Weft has realised

The four decisions in Weft are quite carefully chosen.

| Decision | What it expresses | What the compiler can consequently determine |
|---|---|---|
| **Fields** | What the stored bits mean | How to load, extract and arrange operands |
| **Arithmetic** | How intermediate results are formed | Which instruction sequences are equivalent |
| **Preparation** | Which computations share prepared information | Whether preparation can be amortised |
| **State** | Which values persist across successive computations | Whether to retain, partition or materialise them |

The fundamental idea is that the programmer specifies the *logical organisation* of the computation, leaving the compiler considerable freedom over its physical realisation. genui{"citation":{"refs":["turn578895508view0","turn139519859view0"]}}

There's a subtlety here that I think makes Weft particularly significant in relation to Exo.

Exo gives you a language for expressing **how to transform a programme**.

Weft gives you a language for expressing **facts about the organisation of a computation from which efficient implementations can be derived**.

These are different kinds of knowledge.

And the latter is also exactly the kind of knowledge a performance interface needs.

## 2. The connection to your CFAR observation

Taking your note about halving the prediction error — I couldn't independently locate that precise result in the mibz2 records, although I found the related calibration experiments — consider what happened when you introduced worker and host state.

Initially, you had something resembling

\[
T = f(\text{work})
\]

You then found that a better model was

\[
T = f(\text{work},\text{availability},\text{competition})
\]

Because knowing that a particular operation occurs tells you remarkably little about how much time its execution will add.

For example, a cache miss might:

- Stall the entire computation.
- Overlap with independent arithmetic.
- Overlap with another cache miss.
- Be hidden by hardware prefetching.
- Encounter a congested memory subsystem.
- Occur on a worker whose completion is irrelevant to the current critical path.

The operation is identical in each case. Its contribution to elapsed time is quite different.

Now consider what Weft is doing.

Weft establishes considerably more information about **why an operation exists, who requires its result, when they require it, and what state must survive in the meantime**.

Your extension establishes information about **which resources are available to perform it, when they become available, and who else is competing for them**.

I would distinguish three kinds of state.

| State | Examples | Determines |
|---|---|---|
| **Algorithmic state** | BWT permutation, history window, Huffman state | What must be computed |
| **Organisational state** | Prepared operands, retained accumulators, shared intermediates | What work can be reused or avoided |
| **Execution state** | Available workers, occupied registers, cache residency, outstanding requests | How expensive the remaining work is |

Weft makes the middle category unusually explicit.

Your recent performance modelling addresses the third.

**Together they give you a considerably richer object from which to predict performance.**

## 3. Equation 8 is essentially a performance interface

The authors consider two alternative implementations of the same computation.

One invests more effort preparing data, making subsequent uses cheaper. The other does little preparation and performs more work at each use.

Their compiler chooses between them using:

\[
P_d + uW_d < P_e + uW_e
\]

Where:

- \(P\) is preparation work.
- \(W\) is work per consumer.
- \(u\) is the number of consumers sharing the preparation.
- \(d,e\) identify the two implementations.

The extraordinary thing here is **where \(u\) comes from**.

It is derived from the organisation of the programme itself. The scope sharing a prepared operand tells the compiler how much reuse exists.

When the extent is known, selection happens during compilation. When it's dynamic, the compiler emits a runtime guard choosing between the implementations. They aren't continuously monitoring the CPU's resource contention at runtime. genui{"citation":{"ref":"turn155146355view0"}}

And look at their experimental result in Table 8.

### Two implementations of the same logical programme

| CPU | Consumers | Prepared fields | Decode at consumption | Winner |
|---|---:|---:|---:|---|
| SG2044 | 1 | 11.69 ms | 8.19 ms | Decode |
| SG2044 | 128 | 657.54 ms | 767.53 ms | Prepare |
| K1 | 1 | 99.32 ms | 16.44 ms | Decode |
| K1 | 128 | 1,420.87 ms | 1,639.29 ms | Prepare |

The break-even point their model derives differs between processors, with decoded execution selected through four and nine consumers respectively. genui{"citation":{"ref":"turn449179727view1"}}

This is remarkably close to your permutation atlas's separation of **product, constructor and consumer**.

You've independently arrived at much of the same decomposition.

The difference is that Weft has embedded sufficient information into the representation of the programme to derive part of the valuation automatically.

## 4. I think there is a natural generalisation of their equation

I'd like to take their model and introduce your worker/host observation.

Let an implementation \(i\) have:

- Preparation cost \(P_i\).
- Consumption cost \(W_i\).
- Resource requirements \(R_i\).
- A state lifetime \(L_i\).
- A number of consumers \(u\).
- An execution environment \(H\).

A first approximation might be:

\[
C_i =
P_i(H)+uW_i(H)+I_i(R_i,L_i,H)
\]

Where \(I_i\) represents the additional interference resulting from the resources occupied over the lifetime of the computation.

For example, an implementation that retains a large intermediate:

- Avoids future recomputation.
- Occupies cache throughout its lifetime.
- Potentially evicts another worker's data.
- May constrain how many independent computations can proceed.

But there's something even more interesting.

**The implementation changes the environment in which its subsequent operations execute.**

That is where I think your hybrid dynamical systems work comes back into the picture.

The more general formulation is a state transition.

\[
\boxed{
\mathcal C(P,H)=(H',\Delta t)
}
\]

A programme fragment consumes an execution state and produces a new execution state, together with an elapsed time.

Composition then has a natural definition:

\[
\begin{aligned}
(H_1,t_1)&=\mathcal C(P,H_0)\\
(H_2,t_2)&=\mathcal C(Q,H_1)\\
\mathcal C(P;Q,H_0)&=(H_2,t_1+t_2)
\end{aligned}
\]

This describes sequential composition, with outstanding work represented in the state where necessary. Concurrent composition would additionally require a model of simultaneous progress, resource allocation and dependencies.

There is a familiar mathematical structure here from programming language semantics — a state transformer combined with accumulated cost.

And I think this is a much more useful conception of a performance interface for your purposes.

The performance interface becomes an executable model of **how a computation changes the conditions under which computation occurs**.

## 5. This explains an existing difficulty in mibz2 exceptionally well

I went back to the [known limitations of your projectors](https://github.com/lmmx/mibz2/blob/master/research/projectors/README.md).

Your calibration work found that the loaded-L3 model overprices the ten-worker Open walk by 61%, while the Lazy kernel requires a considerably larger fraction of the modelled latency charge.

You couldn't find a single L3 calibration that held for both.

That seems particularly significant in light of Weft.

Consider two implementations performing the same number of loads into the same cache hierarchy.

| Property | Implementation A | Implementation B |
|---|---|---|
| Loads | 1,000 | 1,000 |
| Cache misses | 100 | 100 |
| Available independent chains | 1 | 16 |
| Intermediate state lifetime | Short | Long |
| Register demand | Low | High |
| Opportunity to overlap latency | Low | High |
| Competition for resources | Low | High |

A model that sees only the memory operations will struggle.

A model that sees the organisational structure can determine where independent work exists, which results must be retained, when consumption happens and whether a particular latency is potentially exposed.

The execution-state model can then determine how much of that opportunity is actually realised.

I think there's a useful decomposition here:

\[
\underbrace{\text{Demand}}_{\text{what is requested}}
\qquad
\underbrace{\text{Availability}}_{\text{what can be supplied}}
\qquad
\underbrace{\text{Exposure}}_{\text{what delays progress}}
\]

The third term is crucial.

You can accurately predict demand and availability, yet still inaccurately predict the time to completion.

## 6. Applying Weft's four decisions directly to your decompressors

I actually think the correspondence is unusually good.

| Weft decision | mibz2 | upigz |
|---|---|---|
| Fields | Packed links, interval endpoints, run lengths, word labels | Huffman entries, bit fields, marker encoding |
| Arithmetic | LF mapping, induction, endpoint adjustment | Bit extraction, distance computation, match expansion |
| Preparation | Pass 1, wiring, construction of a traversal | Huffman tables, speculative decoding, window construction |
| State | Retained rows, tape contents, active traversal lanes | Bit reservoir, history, unresolved symbols, chunk windows |

Now I'd extend their four decisions with two more.

| Additional decision | mibz2 | upigz |
|---|---|---|
| **Execution availability** | Scanner progress, ready blocks, worker occupancy | Available chunks, established boundaries, resolved windows |
| **Resource competition** | Shared L3, memory bandwidth, output allocation | Symbol buffers, concurrent resolution, DRAM traffic |

Those last two operate at a different level. They can depend on both the chosen implementation and the surrounding system.

But the research question is precisely how to make all six available to the same performance reasoning machinery.

```mermaid
flowchart TD
    A["Mathematical computation"] --> B["Fields and arithmetic"]
    A --> C["Preparation and state lifetime"]
    B --> D["Organised computation"]
    C --> D
    D --> E["Resource demand and dependencies"]
    F["Worker availability"] --> G["Execution model"]
    H["Resource competition"] --> G
    E --> G
    G --> I["Predicted execution and new state"]
    I --> F
    I --> H
```

The feedback arrows are the part I'd particularly like to investigate.

## 7. Weft provides evidence for another of your hypotheses

There's a particularly revealing result in section 5.3.

Retaining accumulator state across 16 input blocks was approximately **twice as fast** as updating it after each block for their single-row workload.

For multirow workloads, the result reversed. Updating after each block was **1.53–2.39 times faster** than retaining the larger state. genui{"citation":{"ref":"turn449179727view0"}}

Same basic optimisation. Opposite verdict.

That is exactly why it is so useful to represent a decision about state lifetime independently of the implementation of the arithmetic.

Think of your own work on:

- How many traversal lanes to keep alive.
- Whether to retain or regenerate intermediate data.
- How many blocks to allow in flight.
- How much output to materialise.
- Whether to keep an entire speculative history or decode again.

These are all decisions about the relationship between the value of retaining information and the cost of occupying resources.

This suggests that your performance interface might eventually be able to derive **break-even surfaces** rather than individual predictions.

Instead of asking:

> Is it faster to retain this representation?

You could ask:

> Under which combinations of reuse, worker occupancy, available storage and memory pressure is retaining this representation cheaper than reconstructing it?

The resulting mathematical object would be much more reusable across algorithms, datasets and machines.

## 8. Something particularly valuable for your Lean work

There is also a beautiful result in Weft concerning **the preservation of knowledge through compilation**.

The authors find that certain integer bounds can be derived from the original representation of the computation. After instruction selection, the same calculation is expressed in a form where conventional range analysis loses the correlation between its terms.

The compiler can no longer easily recover the original bound.

By retaining the source-derived information through lowering, Weft eliminates unnecessary conversions and obtains measured complete-call speedups of 1.19–1.24× in that experiment. genui{"citation":{"refs":["turn155146355view0","turn449179727view0"]}}

This is almost exactly what I would want to investigate with your Lean proofs.

Suppose Lean has established that a particular index is in bounds throughout an induction.

That fact may be obvious in terms of your interval-exchange model, considerably harder to infer from the Rust implementation, and effectively invisible after lowering into pointer arithmetic.

Why should every layer have to discover the fact again?

Ideally, a transformation should carry forward:

- The implementation.
- The mathematical invariants it satisfies.
- The representation relationships.
- The resource consequences.
- Which further transformations those facts permit.

There is a unifying theme developing here.

**Both proofs and performance interfaces benefit from preserving information that is cheap to establish at one level of abstraction and expensive to reconstruct at another.**

## 9. And look at their token measurements

Given your original motivation, I think you will enjoy Table 4.

The authors measure how much additional source code is required to support a second quantisation format after implementing the first.

| Approach | Initial implementation | Additional tokens for second format |
|---|---:|---:|
| Weft | 1,142 | **70** |
| Intrinsic C | 1,661 | 283 |
| Exo 2 | 3,421 | 477 |
| TensorIR | 3,030 | 366 |
| Triton CPU | 1,624 | 379 |

These are source-code tokens, rather than LLM inference tokens. Nevertheless, it's a particularly pertinent measurement of how much knowledge needs to be re-expressed when a decision changes. genui{"citation":{"ref":"turn464261896view0"}}

That's the kind of productivity metric I would like you to adopt.

How much new information must an agent supply to express a genuinely new implementation?

A great deal of the rest ought to follow from what the system already knows.

---

## What this changes about my previous recommendation

Before reading Weft, I was particularly enthusiastic about building a library of programmable transformations in the style of Exo.

I still am. But I would now give greater priority to identifying the **minimal set of organisational decisions from which those transformations can be derived**.

| Research tradition | What it contributes |
|---|---|
| Exo | How an optimisation is performed |
| Weft | Which decisions and relationships should be explicit |
| Lean | Why a transformation is valid |
| CFAR | What resource behaviour follows from a programme |
| Your worker/host modelling | How that behaviour translates into elapsed time under competition |
| Ideal-parts matrices | Where changing the organisation would be valuable |

I think the really interesting possibility is to have **one organisational description with multiple mathematical interpretations**.

One interpretation determines the result.

Another determines legal implementations.

Another determines resource requirements.

Another determines how resources interact with the machine and the other computations executing on it.

And the agent can manipulate that common description, instead of repeatedly translating between mathematical arguments, Rust code, trace transformations, performance models and benchmark hypotheses.

That, to me, is the significance of the observation you've made. Weft potentially supplies a missing connection between the exocompilation discussion and your earlier work on the mathematical foundations of performance interfaces.
