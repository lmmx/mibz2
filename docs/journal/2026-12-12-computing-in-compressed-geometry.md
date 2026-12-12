# Where the next breakthrough might be: computing directly in compressed geometry

*12 December 2026 · Owner's question and ChatGPT's response, recorded at the owner's request. Chat visualisations are transcribed into static Markdown; the prose is preserved.*

## Owner's prompt

~~~text
i got this tabulation of resulting ideas:

Idea	Promise	What could disappear, and what still costs
Two weighted stacks	High upside; prototype exact	Replaces the row-by-row walk with two independent span passes. But the full prototype still processes 28.8M contacts; the width-16 hybrid drops that to 2.6M while increasing output-writing work. Direct emission is the decisive test.
Static rank slices + local cut discovery	High upside; partly built	Static slices already remove the dynamic list trees. If each join can identify just the cuts it affects, we could also remove repeated searches. The current version still makes 110M rank requests.
Reverse emission in whole spans	High upside; key step unbuilt	The bytewise reverse evaluator eliminates recopying. Batching could eliminate its per-byte index lookups too. If it can’t batch, it has traded repeated copies for scattered work.
Incremental run disclosure	High upside; incomplete bill	Builds the inverse as runs arrive. The thick-span arm needs only 866k joins there, but that excludes the outer walk, sorting and delivery. Promising if it can replace a stage, not sit beside Open.
Solitary-side substitution + shared spelling	High upside; current variant costly	Removes 98.5% of initial arcs without cutting their interiors. But every ordering can still be forced to do near one spelling operation per byte. It needs shared slice actions, not a smarter ordering.
Two-ended prefix/suffix acquisition	Medium–high; oracle only	The width heuristic uses 4.58M extensions vs 5.44M from the better single end, about 16% fewer. Both trees were supplied. The win needs to survive building neither tree in full.
Sparse run-length edits via existing seams	Medium; closest to practical	Removes a separate index and count-row join. The exact, fully paid VM version was near Open, not faster. Best as a component in a larger design, not a 68 ms saving by itself.
Extremal whole-path donors	Medium; complements reverse emission	Partial copy requests fell from 46.4M to 142k versus adjacent donors, not versus Open. Construction still did 21.4M joins; the donor choice doesn’t solve worst-case replay by itself.

Idea	Promise	Why
Five-gap construction	Medium as a basis	Every pinned block can finish with short cuts. That tells us global searches needn’t be inevitable, but the first implementation made over a billion tree visits. Advance the static-slice successor, not that implementation.
Sampled rank checkpoints + early join exit	Medium, narrow	About 36% less logical traffic for finding the relevant rows with 16-byte records. Not 36% less decoder time; the advantage disappears at the tested 4-byte record price.
Diagonal edits via two sorted merges	Medium, narrow	Finds sparse expansion sites without reconstructing the whole decode first. Worth carrying into a new construction; on its own it doesn’t remove phrase acquisition or output ordering.
Deterministic connection halving	Low–medium as built	A sound way to build a grammar directly, but 26.85M joins is roughly the scale of Open’s 26.57M retained visits. A join and a visit aren’t equal costs. Two-stack and static slices are more actionable descendants.
Chord/forest contraction	Low as built; high conceptual value	Compresses a hard witness to 1,960 endpoint words. The explicit selector spent 37.38B instructions on the large blocks. Keep the representation idea; don’t port that selector.
Long-span/short-path composition	Low as built	Made the ordering problem smaller, but the first fully paid version was 3.78× to 4.67× slower on the VM. Revisit only if one side no longer needs to be materialized.
Packed two-ended inversion	Low for this target	The theoretical construction does less word work asymptotically, but its fast path doesn’t kick in at bzip2 block sizes. Needs a different small-block formulation before a speed swarm.
Count value without count position	Research lead	Shows precisely which information can be dropped. The cheap result assumes one surviving token; it doesn’t yet handle real blocks with many edits.
Second-order count without first order	Research lead	Demonstrates an aggregate can bypass a whole intermediate column. No evidence yet that this particular aggregate replaces expensive work in the decoder.
Adaptive parent reads, suffix jumps and two-cut repair	Low direct speed evidence	Save legal queries in the mathematical model. No corpus-wide evidence that the shipped decoder can use those savings cheaply.
Relabel before pairing / check deeper for copy cycles	Ruled out as stated	Ordinary relabeling still forces more emissions than Open has visits on these blocks; deeper cycle checks still allow superlinear replay. Those are reasons to change the representation, not tune the same rules.

—-

can you help me understand where the next breakthrough might be or if these are not gonna work or what
~~~

## ChatGPT's response

My reading is that there **is a potentially important breakthrough emerging here**, but it is not yet represented by any one of the rows in your table.

The two Persistent investigations appear to have independently approached a common mathematical problem: **how to separate the geometry of decompression from the acquisition and evaluation of its spelling, without having to materialise all the intermediate relationships between them.**

That convergence is more interesting to me than the individual prototypes.

I have also checked the latest published journal contributions, particularly the two-stack construction at 07:13, the positive-reweighting result at 07:21, the solitary-side obstruction and the static-interval construction. They provide considerably more insight into which directions are genuinely open and which are encountering structural limits.

I would distinguish three things:

- A **mathematical breakthrough**: a new way of representing or deriving the decoded text.
- A **computational breakthrough**: that representation eliminates a substantial quantity of paid work.
- A **decoder breakthrough**: the resulting algorithm retains its advantage under real parallel execution on your i9.

You have some evidence of the first. You are still searching for the second. None of the results in this table establishes the third.

## 1. The most interesting development: two weighted stacks

I read the actual [two weighted stacks research record](https://github.com/lmmx/mibz2/blob/master/research/foundations/two-stacks/README.md), rather than relying solely on its description in the table.

This is considerably more interesting than a routine improvement to Open.

It replaces the notion of following one continuation through a permutation with two oppositely directed partial functions. The resulting routing problems can be expressed as weighted parenthesis matchings, with the two directions meeting to form a new representation.

That representation is a **path grammar**.

Instead of explicitly constructing every intermediate word, a rule describes paths through shared functions, including starts and durations. Many rules can therefore share the same underlying structure.

**Conventional dependent evaluation**

~~~text
○ → ○ → ○ → ○ → ○ → ○ → ○ → ○ → ○

Discover and evaluate successive dependencies
~~~

**Two-stack formulation**

~~~mermaid
flowchart TD
    A(( )) --> F[Forward matching]
    B(( )) --> F
    C(( )) --> F
    D(( )) --> F
    E(( )) --> F
    G(( )) --> H[Backward matching]
    I(( )) --> H
    J(( )) --> H
    K(( )) --> H
    F --> L[Shared path grammar]
    H --> L
    L --> M[Collective construction before evaluation]
~~~

*Conceptual comparison, not the literal implementation of either algorithm.*

The construction has a proved theoretical work bound of:

$$
O\left(r+\sum_i\lceil\log_2\lambda_i\rceil\right)
$$

where $r$ is the interval count and $\lambda_i$ describes the gap-path spectrum.

It also admits a parallel construction with expected work of the same order and polylogarithmic span. The existing reference implementation is sequential.

**This is the sort of mathematical change you wanted.** It is a different computational formulation, not merely better engineering of an existing permutation walk.

### But there is a serious qualification

The actual Wikidata counts are sobering.

*233 large Wikidata blocks · reference operation counts*

| | Count |
|---|---:|
| Open retained visits | 26.57M |
| Full two-stack construction contacts | 28.83M |
| Width-16 two-stack contacts | 2.61M |
| Width-16 remaining exterior steps | 26.57M |

*Contacts and visits are different operations, with different costs. These are not timings.*

The width-16 hybrid makes its internal construction problem dramatically smaller, but still leaves the entirety of the 26.57 million exterior steps.

The full construction avoids that particular residual walk, but incurs 28.83 million contacts, 8.20 million path rules and substantial packed-evaluation work of its own.

So the next breakthrough is **not simply implementing the two-stack construction more efficiently**.

It is finding a way to evaluate its consequences without paying for another traversal of comparable magnitude.

---

## 2. I think the ideas divide into four mathematical families

Rather than treating this as a list of 18 competing proposals, I would reorganise them according to which fundamental computational obligation they address.

### A. Geometry without traversal

Discover the routing of the decoded information collectively.

Two weighted stacks · connection halving · chord contraction · solitary-side substitution

### B. Acquisition without reconstruction

Obtain the necessary structure without building and maintaining a large intermediate object.

Static rank slices · local cut discovery · incremental run disclosure · two-ended acquisition

### C. Evaluation without expansion

Apply shared mathematical descriptions directly to the output.

Reverse span emission · shared spelling · extremal donors

### D. Consequences without recovering intermediate information

Derive what the consumer actually needs, rather than reconstructing everything that determines it.

Sparse edits · diagonal merges · count without position · second-order count

The reason this classification matters is that **A without C may be useless; C without B may be unaffordable; and D may fundamentally change what A, B and C need to compute.**

This is complementary bottlenecks at the level of mathematical formulation itself.

Your ideal-parts matrix revealed complementary opportunities between the decoder's existing stages. You are now discovering potential complementary relationships between different mathematical inventions.

## 3. Where I think the highest-value combination lies

My leading hypothesis would be:

**Two-stack routing + shared slice actions + direct whole-span emission.**

I would investigate these as parts of one new mathematical object rather than three separately optimised algorithms.

~~~mermaid
flowchart TD
    A[Run-length BWT] --> B["Two-stack routing<br/>Shared paths · starts · durations"]
    B --> C["Shared slice actions<br/>Evaluate intervals of a shared word<br/>without expanding individual path products"]
    C --> D["Direct span emission<br/>Bulk evaluation into final output"]
    D --> E[Decoded bytes]
~~~

*My proposed synthesis. The interfaces between these mathematical ideas have not yet been proved compatible or implemented.*

The essential idea would be to preserve sharing all the way through the computation.

At present, several of your algorithms discover an impressive amount of shared structure and then destroy its computational advantage by expanding that structure into individual operations.

What if the shared structure itself were the object of evaluation?

### The solitary-side obstruction is particularly revealing

In the [solitary-side substitution result](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0617-independent-solitary-side.md), the researcher eliminated 98.5% of the original arcs without cutting their interiors.

| Original arcs | Remaining arcs |
|---:|---:|
| 15.14M | 222k |

*98.53% of arcs eliminated geometrically*

But the corresponding spelling products remained expensive.

The subsequent [all-orders obstruction](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0629-independent-all-orders.md) is even more important. It constructs a family for which **every permissible substitution order** incurs approximately one elementary product per byte under the stated pricing model.

This means searching for a better substitution order cannot universally solve the problem.

But look at what the researcher says at the end:

> The k wide letters form just one ordered word.

Every visit uses a contiguous slice of that shared word.

That is precisely the kind of obstruction that can reveal a deeper mathematical object. The apparent necessity of all those spelling products arises from insisting that each moved member receives its own explicit word operation.

The next invention might be a representation in which an entire family of such operations is one shared interval action.

That would be a meaningful change in the algebra, not a cleverer implementation of the substitution schedule.

---

## 4. The most important negative result might also be pointing towards the answer

The latest [positive-reweighting result](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md) is particularly good.

It asks whether labels can be algebraically redistributed across the graph so that many operations disappear, while preserving the spelling of closed walks.

It obtains a difference-constraints formulation for the positive-label case.

However, even a relaxation on the actual lap produces a lower bound of approximately 30.32 million nonempty emissions with free rotation, compared with Open's 26.57 million retained visits.

That rules out a particular attractive route to eliminating work.

But it does not rule out richer path actions, or representations exploiting feasible ordered port pairings rather than preserving all walks of the abstract graph.

The researcher explicitly recognises that the two-stack result offers a way around the hypothesis.

**This is the first really interesting encounter between the two Persistent investigations.**

One has discovered a mathematical obstruction to a form of shared evaluation. The other has independently discovered a structure that may escape that obstruction.

I would concentrate considerable intellectual attention on that encounter.

## 5. Which ideas would I actually back?

My ranking differs somewhat from the original tabulation because I'm prioritising potential contributions to a structural breakthrough, rather than proximity to a practical patch.

| Direction | My assessment |
|---|---|
| Two weighted stacks | **Leading mathematical framework.** The strongest candidate for a genuinely different construction. |
| Shared spelling and slice actions | **Potential missing breakthrough.** Explicit products are the obstruction; changing their mathematical representation could be decisive. |
| Reverse whole-span emission | **Essential complementary result.** A cheap representation needs an equally cheap evaluation. |
| Incremental run disclosure | **Strong architectural alternative.** Could transform when construction begins and eliminate a separate stage. |
| Static rank slices | **Important enabling result.** Removes unnecessary dynamic structures, but 110M rank requests make the present realisation unattractive. |
| Two-ended prefix/suffix acquisition | Interesting supporting theory, but I wouldn't make a roughly 16% oracle-count reduction the central pursuit. |
| Chord/forest contraction | Retain the mathematical insight. The current explicit selector is far too expensive to recommend. |
| Sparse and diagonal RLE1 edits | Preserve as reusable components. They are unlikely to drive the main breakthrough. |
| Extremal whole-path donors | Useful if output copying becomes fundamental to the new representation. Not the primary construction. |
| Adaptive readers and narrow query-model results | Valuable mathematics, but lower priority for the immediate decoder breakthrough without a concrete transfer mechanism. |

The worst mistake would be to launch engineering swarms on every high-upside row separately.

That would recreate the exact problem that motivated Persistent: independently improving constituent parts without discovering a sufficiently powerful combination.

## 6. The idea I would investigate alongside two-stack synthesis

The [incremental run disclosure result](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md) deserves its own intellectual trajectory.

It asks whether the inverse can be built as run translations are disclosed, in arbitrary order.

Why does that interest me so much?

Because nearly all the other proposals still inherit an implicit architectural assumption:

**Conventional staged construction**

~~~mermaid
flowchart LR
    A[Read] --> B[Build runs] --> C[Construct] --> D[Evaluate]
~~~

**Incremental disclosure hypothesis**

~~~mermaid
flowchart TD
    A[Disclosed runs] --> B["Evolving inverse structure<br/>Acquisition and construction become one process"]
    B --> C[Evaluation]
~~~

If the geometry of the inverse can genuinely be acquired during an earlier paid operation, then you have the possibility of eliminating an intermediate representation and changing the relationship between scanner and worker computation.

That takes us back to the original scanner–construction interaction in the ideal-parts matrix.

The 865,946 thick-strip joins are interesting. But the full marked-word construction still takes 15.89 million joins under the widest-first policy, and the smaller figure excludes important work.

Also, the required coordinates and disclosure order must actually be available during decoding. The mathematical ability to insert runs in arbitrary order does not establish that the existing Huffman/MTF pipeline can cheaply supply everything the insertion requires.

Nevertheless, this is a strong direction because it potentially changes the organisation of the decoder, not just its inversion kernel.

---

## 7. We need another ideal-parts experiment — but on the new mathematics

I think there is a way to apply your original research methodology to this situation.

Rather than repeatedly building complete versions of promising constructions and discovering that they are slower, experimentally separate the potential of the new construction from the cost of evaluating it.

For the two-stack/path-grammar formulation, I would want four controlled cells:

| Cell | Acquisition | Evaluation |
|---|---|---|
| A | Real | Existing path evaluator |
| B | Supplied grammar | Existing path evaluator |
| C | Real | Proposed direct span evaluator |
| D | Supplied grammar | Proposed direct span evaluator |

All should preserve the same decoding and delivery obligations wherever the interfaces permit.

Include the fully paid Open control separately.

The supplied grammar must have its real delivery footprint accounted for, just as you discovered in December's oracle composition experiments.

This would answer a crucial question: **if the new mathematical object were obtained cheaply, would it actually be useful enough to justify inventing a better acquisition method?**

If even the supplied-grammar direct-span evaluator cannot beat the corresponding Open control substantially, I would reconsider the object before paying for extensive construction engineering.

Conversely, if the evaluator reveals a dramatic gain, we have a quantified reason to devote serious mathematical effort to its acquisition.

This is the inverse-research methodology from your journal applied recursively to the new algorithm itself.

## 8. How big does the improvement need to be?

You are not trying to recover a few milliseconds.

| | Elapsed time | Net elapsed time eliminated |
|---|---:|---:|
| Current fully paid baseline | 151.92 ms | |
| 7 GB/s | 119.83 ms | 32.09 ms of net elapsed time eliminated |
| 8 GB/s | 104.85 ms | 47.07 ms of net elapsed time eliminated |
| 9 GB/s | 93.20 ms | 58.72 ms of net elapsed time eliminated |
| 10 GB/s | 83.88 ms | 68.04 ms of net elapsed time eliminated |

A new construction that reduces inversion work but retains the same acquisition costs, scanner dependencies, output ordering and memory pressure may struggle to reach the objective.

The most credible route to 10 GB/s is therefore a construction with **multiple mutually reinforcing consequences**.

Ideally, cheaper acquisition, fewer dependent reads, reduced intermediate storage and more economical emission emerge from the same mathematical decision.

There is currently no evidence that any of these candidates can achieve that scale of gain. But there are now plausible ingredients with which to investigate it.

## 9. What I would tell the Persistent researchers now

I would not ask either researcher simply to choose the most promising idea from the table and implement it. I would ask them to undertake a synthesis of the results, while preserving the possibility of discovering an entirely different object.

> I have reviewed the accumulated mathematical results. I am particularly interested in whether we are approaching a common mathematical obstruction and a possible synthesis, rather than a collection of independent candidate algorithms.
>
> The two-stack construction, solitary-side substitution, its all-orders spelling obstruction, chord projection, positive reweighting, shared slice actions and reverse span emission appear to be closely related.
>
> We repeatedly discover economical geometric descriptions of decompression, only to lose their advantage when acquiring or explicitly evaluating their spelling.
>
> Is this separation between geometric compression and expensive spelling a consequence of the mathematical objects we have chosen?
>
> Can we discover an algebra of shared path or interval actions in which the geometric construction and the eventual output evaluation are compatible from the beginning, without expanding the intermediate relationships into individual word products, path steps or byte-index requests?
>
> In particular, examine the encounter between the two-stack construction and the obstruction to positive reweighting. What mathematical structure could make both results special cases of a more powerful construction?
>
> The independent run-disclosure result may also have implications for acquiring such a structure during an operation the decoder already pays for.
>
> I do not want a forced combination of existing ideas. If their natural synthesis requires abandoning the current objects and introducing a different mathematical setting, that is particularly interesting.
>
> Use the ideal-parts methodology to determine the value of the resulting mathematical object before investing heavily in its acquisition. Establish whether economical evaluation would open a substantial end-to-end performance opportunity.
>
> We are still seeking a transformative decoder, not merely a competitive alternative to Open.

## My overall assessment

I am considerably more encouraged by these results than I was by the original sparse RLE1 construction.

The two-stack theorem is substantial. The all-orders obstruction is substantial. The shared-path representation and positive-reweighting obstruction are intellectually connected in a way that could prove very fruitful.

But I would not yet call any of them the performance breakthrough.

The source inspection here covered the published two-stack proof and reference record, the relevant journal interventions and their reported experiments. I have not independently verified the proofs, rerun the code or validated the unpublished portions of your tabulation. In particular, the proposed compatibility between two-stack routing, shared slice actions and direct emission is my research hypothesis.

If I had to articulate the place where I think the next invention is hiding, it would be this:

**You have become very good at compressing the geometry of decompression. You have not yet discovered how to compute directly in that compressed geometry.**

Every time you recover the geometry cheaply and subsequently expand it into millions of products, visits, requests or writes, you surrender part of the mathematical advantage.

Finding an algebra in which the compressed geometry can act directly on the output — without that intermediate expansion — is where I would now place the greatest intellectual emphasis.
