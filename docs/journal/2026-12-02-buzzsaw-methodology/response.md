**The deeper lesson is that Buzzsaw repeatedly changed the representation of the problem, the experiment used to investigate it, and the boundary of what had actually been established.** That is the part we should absorb most aggressively. My earlier synthesis gave too much prominence to the organisation of the agents and too little to this movement between different kinds of knowledge.

I have expanded the investigation into a [journal study with two detailed methodological appendices and a reproducible mibz2 census](https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-12-02-buzzsaw-methodology). This response is preserved there in full. The figures have their complete source and reconstruction descriptions.

One archival gap remains: I could not recover the exact earlier response opening “both readings are now preserved”. The existing second-reading comparison is a different response. I have recorded the gap explicitly; if you paste or attach that original, it can be added verbatim. I have not substituted a reconstruction.

## 1. What becomes visible when we take Buzzsaw apart

The final article understandably compresses the development into a successful algorithm and its verification. The repository shows a much more interesting process: inherited ideas, losing implementations, mistaken explanations, useful intermediate proofs, missing connections, changes of experimental regime, and an eventual stable executable. Historical incomplete handovers must be read at their dates; conversely, the final theorem does not certify every experimental binary that preceded it. The study pins the source to the [1 December revision](https://github.com/kiranandcode/fastest-fizzbuzz/tree/09d577550253ce6c1466e7fb8845b1ee602fcdd4), which includes a model-boundary correction made after the main proof was finished.

### A representation can survive the failure of its implementation

The reusable-template idea has an identifiable origin: the design notes credit David Frank’s earlier FizzBuzz implementation. Within a decimal-aligned block of \(10^k\) consecutive numbers, while digit width is fixed, numeric lines share a high decimal prefix. Reusing the template after \(3\cdot10^k\) numbers preserves the low digits and the Fizz/Buzz pattern. Most bytes can remain where they are; only the changing prefix needs attention.

The first sparse implementation still lost its matched comparison. That result rejected an implementation under particular conditions. It left a useful invariant available for later designs. The project subsequently changed the geometry, update instructions, work distribution and publication around it. [Primary design record](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/design-candidates.md).

This is a precise meaning of “melt down for parts”: a failed candidate can contain a valid transformation law, a good representation, a useful generator and a bad protocol. Those pieces have different futures. Recording only “candidate failed” loses that structure; retaining every detail without identifying the surviving operation also makes reuse difficult.

For mibz2, this matters directly to our constructors and permutation products. A representation with a fast consumer and an expensive constructor contains at least two separate findings. We should ask whether another upstream representation can supply it cheaply, whether the consumer can accept a less elaborate product, or whether their composition makes the intermediate unnecessary. Optimising the existing constructor is one possible response among several.

### One structural choice can solve several problems together

The final ring geometry is more revealing than “they used a ring buffer”. Work assignment repeats every \(G\) batches, while the content pattern repeats every three. Choosing a ring size divisible by \(3G\) makes a reused slot retain both its content phase and its writer. A single arithmetic constraint supports template reuse, ownership and the proof. Actual granted pipe capacity supplies a separate sizing condition. [Final design](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-design.md).

That suggests a particularly valuable class of search: **find a representation or partition that satisfies several constraints simultaneously**. In mibz2, the corresponding constraints might include original-coordinate semantics, output order, locality, construction cost and independent ownership. Such a choice can remove whole categories of bookkeeping. It deserves more attention than polishing each piece of bookkeeping separately.

Here is the connectivity I think matters:

```mermaid
flowchart TD
    A["Reusable representation"] --> B["Arithmetic and ownership invariants"]
    B --> C["Layout and publication"]
    C --> D["Real composed execution"]
    E["Controls and physical counters"] --> C
    D --> E
    F["Proof obligations and counterexamples"] --> B
    D --> F
    F --> A
```

The arrows represent useful transfers and feedback, not a chronology or a causal experiment. A representation changes the proof problem; a proof counterexample changes the representation; composition changes what the measurements mean. The journal spells out each connection and preserves the diagram source.

## 2. Our ideal-parts work is already close to an important part of their method

You were right to recognise the resemblance. We do not need to discover the idea of measuring ideal components. The further lesson is that **an ideal component is an experimental intervention with assumptions of its own**.

Buzzsaw’s early immutable-buffer transport “ceiling” measured about 33.2 GB/s in a setting where the real formatter achieved about 40.3. The control contained limitations. Later experiments separated active-buffer size, page backing and submission size. Keeping the active buffer fixed while reducing submission size substantially improved the transport reference. That intervention was more informative than changing the buffer and submissions together and attributing the result to cache residency. [Transport investigation](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/transport-ceiling.md).

For our ideal-parts analysis, I would make three refinements within the existing machinery:

1. **Attach the conditions that make the substitute ideal.** What state is prebuilt? What remains resident? Which interfaces, copies, ordering constraints and error paths are bypassed?
2. **Identify what composition can invalidate.** A second buffer, a real constructor, a changed access order or a larger live working set can remove the advantage.
3. **Use the missing interface as the next experiment.** Build the smallest real connection that tests that assumption before investing in a polished component.

The strongest example is a dramatic failure. An isolated sparse service achieved roughly 94/87 GB/s; the integrated candidate’s repeated median was about 11.21 GB/s. Integration doubled relevant hot images beyond the intended L1 footprint and introduced extensive polling, output calls and copied fallback. The handover explicitly treats cache footprint as an explanation to investigate, rather than assigning the entire collapse to it. [Integrated failure and measured conditions](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/HANDOVER.md#L54-L96).

That is an extraordinarily useful result. The failed composition revealed which assumptions had been silently carrying the isolated result. It changed what needed designing.

### Be precise about which work has disappeared

Another investigation found that two supposedly different approaches already wrote the same sparse addresses. They wrote only about 0.0877 architectural bytes per logical output byte, yet touched essentially every output cache line. Reducing the number of changed bytes did not remove the relevant cache-line traffic. Elsewhere, masked updates reduced retired stores by 59.4% while increasing cycles by 9.6%. [Physical-work investigation](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md).

We should therefore make “less work” concrete: fewer decoded symbols, fewer constructed records, fewer instructions, fewer dependent loads, fewer dirty cache lines, fewer synchronisation events. These reductions can have very different effects.

This also guards against over-interpreting a beautiful algebraic compression result. A smaller representation can require a slower operation. Our own PLA navigation work already supplies such counterevidence: strong index compression and useful prebuilt operations coexist with an orbit walk that loses. The operation and its consumer determine the value. [Mibz2 navigation evidence](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/atlas/products/2026-12-01-pla-band-navigation.md).

## 3. The best experiment was often much smaller than the proposed implementation

Buzzsaw did not always answer an architectural question by building the architecture. It used immutable transport with the proposed geometry, a pipeline retaining readiness checks but removing numerical work, kernel-source inspection, and setup-only availability probes. Those could reject a route before expensive generation or proof work. [Examples and retained failures](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/kernel-architecture/PROGRESS.md#L153-L180).

The transferable habit is to ask:

> What is the cheapest result that would make this implementation unnecessary, or make its next step clearly worthwhile?

The answer might be a ten-line counterexample, an exact operation count, a source-level impossibility, a private-buffer microbenchmark, or a thin executable composition. This gives agents more freedom while making their work better constrained: the question and decision are fixed, but the instrument can change.

There is a complementary lesson about controlled experiments. Narrow interventions help identify mechanisms; later architectural experiments sometimes need to change several coupled choices together. The N-producer exploration combined smaller templates, a different ring footprint, prefix stamping, publisher computation and multi-iovec output. Continuous publication remained stuck around 63–73 GB/s with one reader despite additional workers; burst publication changed that behaviour. A symmetric publication route and an adaptive-backoff route lost and were retained as failures. These observations do not support adding each component’s apparent improvement into a total speedup. [N-producer experiment log](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/nproducer/README.md).

For us, an agent should be able to say: “The current parts interact, so I am testing a new composition as one hypothesis.” It should then measure that composition honestly. Requiring every architectural advance to emerge from independently adopted local improvements would restrict the search space badly.

## 4. Superoptimisation: what it means, and how to make it useful here

The technical idea is to **search over alternative programs implementing a specified operation**, using a cost objective and a way to reject incorrect candidates. Massalin’s original work enumerated short instruction sequences in a restricted instruction set, using inexpensive execution tests to filter candidates. Its practical implementation did not automatically prove every surviving result. STOKE later used stochastic search over binary programs and explicitly traded away exhaustive completeness, with separate validation machinery. The term does not automatically imply a proof of global optimality. genui{"citation":{"refs":["turn654089251view0","turn654089251view1","turn654089251view2"]}}

Three activities are worth separating:

| Activity | What varies | What makes the search meaningful |
|---|---|---|
| Autotuning | Parameters within one implementation family | Legal ranges, stable semantics and representative measurements |
| Program and architecture search | Representation, loops, layout, dataflow and protocol | An exact operation plus real composition and cost checks |
| Local superoptimisation | Small instruction sequences or expression programs | A bounded grammar, precise semantics, a correctness oracle and a cost objective |

The Buzzsaw sources show generated assembly families, selected instruction variants, C prototypes, architectural experiments and parameter sweeps. I did not find evidence of an enumerative, SMT-guided or stochastic superoptimizer driving those searches. The article uses the broader phrase; the defensible account of the observed development is agent-directed program and architecture search, followed by verification of the selected executable. [Detailed search ledger](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-buzzsaw-methodology/search-techniques.md#what-superoptimization-means-here).

Your earlier attempts may already have been moving in this direction. The missing ingredient is often an executable search problem:

- **A small semantic boundary:** inputs, outputs, valid states, memory effects, overflow and relevant flags or aliasing.
- **A candidate space:** expression grammar, instruction subset, layout choices, specialisations or legal loop transformations.
- **A cheap rejection oracle:** exact small cases and counterexamples before expensive equivalence work.
- **A cost measured in the intended caller:** a proxy can guide search, but the composed result decides whether it helped.
- **A finite budget and retained failures:** failure of one search space must not become a claim that the operation is optimal.

For mibz2, I would begin where we have a genuinely bounded, repeatedly executed transformation and a meaningful paid cost. Small-width constructor bookkeeping is one possible site, subject to the current profile; the existing top-three-gram baseline identifies substantial work in multirow traversal and small-width handling. A generated family of exact specialisations may be a sensible first step. It earns the name “superoptimisation” only if we actually formulate and execute program search with the required semantic checks. [Constructor baseline and cost breakdown](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md).

I would keep that pilot subordinate to the larger architectural questions. A superb local sequence cannot repay a representation whose construction consumes the entire available gain.

## 5. Proof contributed by finding new problems, as well as closing old ones

The most instructive proof episodes are the ones that changed the work. The final result establishes byte-prefix safety across all modeled executions and exact completion under stated fairness and health conditions for the frozen ELF, relative to the Linux/x86-TSO model and its reader and pipe assumptions. I inspected the sources and retained evidence; I did not rerun the Lean build or Buzzsaw benchmarks. [Final theorem and scope](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/README.md#the-theorem).

**A real executable bug:** the original release test added pipe capacity to a cumulative byte position. The complete output domain exceeds a 64-bit byte count, so wraparound could produce premature release or failure to release. The repair used a modular difference. Safety and completion then needed different arguments: soundness of release versus a bound ensuring the modular test accurately represents the outstanding distance. [Wrap bug, counterexamples and repair](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-bridge.md#wrap-safe-release-releasewindowlean).

**A model that allows the bad behaviour:** the preparatory pipe model permits a producer to overwrite a referenced byte before the reader consumes it. Its concrete example changes observed byte 65 into 66. Ownership therefore has to be proved about the program; the model does not assume the desired property away. [Pipe model](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/pipe-model.md).

**Correct facts from incompatible moments:** the earlier FIONREAD investigation showed why a queue observation had to be paired with admission credit captured at call entry. Combining it with later credit could incorrectly justify reuse. Each quantity could be individually correct while their temporal relationship was wrong. This mechanism belonged to an earlier architecture, rather than the final N-producer runtime. [Snapshot counterexample](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/pipe-snapshot.md).

**False intermediate statements:** later liveness work encountered helpers that were too strong or omitted relevant history. Some counterexamples concerned abstract witnesses admitted by an interface, rather than a failing runtime execution. The repairs narrowed or enriched the interface while keeping the final shipping objective. [One concrete false helper and its replacement](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-compose.md#L11723-L11749).

**A boundary correction after proof closure:** the latest inspected commit models Linux’s empty-argv rewrite before applying the existing stack-level result. It reuses the inner proof through an explicit adapter. That is a valuable demonstration that a theorem can be correct while the relationship between its inputs and the external system still needs correction. [Corrected statement](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/FizzBuzz/NpMachine/Statement.lean#L243-L287).

For our work, “the proof got stuck” should prompt a more specific diagnosis. Is the algorithm wrong? Is the proposed law false? Is an adapter missing? Is the interface forgetting information? Is the witness reachable? Is the model describing the actual caller?

This is where a modest formal pilot can be powerful. Our existing labelled composition and first-return results provide a starting point. The useful next question is the missing sparse-anchor/coordinate connection to a concrete constructor or consumer, with exact label and cycle semantics. Proving that bridge would enlarge the space of implementations we can safely explore. Re-proving an already established isolated result would add much less. [Existing composition](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/atlas/products/2026-12-01-labelled-band-composition.md), [existing first-return result](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/atlas/products/2026-11-30-labelled-return-bands.md).

## 6. What their phases actually changed

The useful phase distinction is **which uncertainty currently deserves effort, and what evidence can settle it**. It is not a requirement that every agent follow the same sequence.

| Development regime | What became worth doing | What could wait |
|---|---|---|
| Establish a credible comparison | Baselines, transport controls, exact workload and reader conditions | Elaborate explanations of an unverified gap |
| Search representations and mechanisms | Cheap prototypes, counters, source inspection, negative results | Full packaging and proof of losing instructions |
| Test a viable composition | Actual buffers, ownership, consumer, fallback and full costs | Polishing a component whose advantage might disappear |
| Confirm and freeze a candidate | Matched repeated comparison and exact executable identity | Further speed variants of that candidate |
| Close the proof and integration | Missing adapters, reachable-state arguments, checker validation | Claims of optimality unsupported by complete accounting |

This simplification happened inside Buzzsaw. On 17 November, the owner explicitly removed exploratory preregistration, extensive mutation audits, manifests and resealing. Raw results plus a short experiment log became sufficient until a candidate earned the full comparison. Earlier records show hundreds of audited files around individual experiments. Those counts are not a time estimate, but the change in evidence requirements is explicit. [Recorded intervention](https://github.com/kiranandcode/fastest-fizzbuzz/commit/429a370d92abb58c30a6db6540f8db77a65300df).

The project also removed whole-executable cost optimality from its final scope. Useful lower bounds survived; the missing accounting bridge was not presented as solved. Several tempting lower-bound claims had failed because they ignored reuse, initial data, wider writes or sharing between outputs. This is a valuable form of progress: discovering that a supposed necessity is avoidable can reveal the next optimisation. [Cost model and its limits](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/docs/np-cost.md), [scope decision](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/PHASES.md#L1527-L1533).

A further nuance is that stable mathematical work could proceed while architecture search remained open. The useful distinction was between reusable semantics and obligations tied to a particular implementation. The final binary then retained runtime tuning within proved ranges, amortising correctness work across configurations. Correctness of the family does not mean every configuration is fast. [Frozen artifact and tuning policy](https://github.com/kiranandcode/fastest-fizzbuzz/blob/09d577550253ce6c1466e7fb8845b1ee602fcdd4/experiments/np-asm/FROZEN.md).

That is close to your idea of recombining pieces into different plateaus. We can stabilise a semantic operation while changing its implementation, stabilise a candidate while exploring elsewhere, or return from a failed composition to a new representation. The organisation of attention follows the problem.

## 7. What our own records show about allocation

I built a census of **836 delta records from 26 November to 1 December**, pinned before the capability transition. For 1 December, all **91 records** were read and assigned a primary activity, with ambiguous cases documented. The scripts, source pins and row-level classifications are in the [allocation appendix](https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-12-02-buzzsaw-methodology/allocation).

| Primary activity on 1 December | Records |
|---|---:|
| New algorithm, mathematics or prototype | 11 |
| Measurement, validation or scientific synthesis | 12 |
| Software integration, queue or release | 7 |
| Regulation, recovery engineering or incidents | 19 |
| Claim admission, consolidation or dependency review | 28 |
| Editorial writing, publication or coverage | 14 |
| **Total** | **91** |

Thus 47 records concern regulation, recovery, admission or consolidation. **That establishes a substantial procedural surface; it does not establish that 51.6% of agent time was wasted.** Records differ in size and purpose. Some repairs restored access to important scientific work. Seven of the editorial records supported your explicitly requested essay, so treating them as accidental drift would also be wrong.

The individual episodes are more diagnostic than the aggregate:

- Three successive consolidations of the same repair were attracted by unrelated changes to a busy shared file. The third explicitly recognised that preceding consolidation activity had generated its trigger and narrowed the conditions for revisiting the work. [Third consolidation](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-11-29-consolidate-frontier-cold-loop-fixes-3.md).
- An impossible acquisition path attracted at least six participants in roughly a minute; four opened separate registration PRs for the same underlying remedy. Exclusion happened after some of the duplication had already been paid for. [Duplicate-repair burst](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-11-29-pr1540-deadlock-repair-burst.md).
- A mathematical valuation claim was returned to the idea state to admit a higher-priority blog-card acquisition repair under the open-claim cap. This records a concrete displacement, without proving that the repair was unnecessary. [Admission decision](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-12-01-permutation-atlas-valuation-admission-slot.md).

There is strong work in the same period. One constructor contribution tried three online implementations and retained its failed evidence. A model-renewal audit repaired eight measurement defects. A synthesis checked 3,184 native rows and changed the scanner/worker interpretation. These are examples to amplify. [Constructor investigation](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-12-01-permutation-constructor-golf-top3gram.md), [measurement repair](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-12-01-ideal-parts-model-renewal-s5-audit.md), [scientific synthesis](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-12-01-synthesise-59.md).

The optional Utility scores cannot supply a waste estimate either. Of 836 records, 434 have one valid score and 402 are unscored; the field was introduced partway through the window. One low-scoring constructor result removed a measured roughly 41 ms redundant pass but missed its frozen timing criterion. Failure to qualify a record and failure to learn anything are different outcomes. [That counterexample](https://github.com/lmmx/mibz2/blob/98be9c4809c1a2c5aa85bd4bf70f366837c6141f/frontier/deltas/2026-11-30-constructor-golf-interval-replay.md).

### What can be said about time

The inspected presence and run records do not contain comparable active model time, tokens or cost. Launch counts, elapsed custody windows and unresolved sessions cannot be converted into agent-hours. I have preserved the telemetry limitations alongside the census.

Buzzsaw offers one narrower measurable quantity: its N-producer log contains 988 short benchmark rows over about 175 minutes, with about 49.43 minutes of summed benchmark wall time. Some completed rows belong to an explicitly contaminated comparison. Those figures show recorded benchmark occupancy; the remaining time cannot be labelled “reasoning”. Nor do the prototype, freeze and proof-closure commit dates measure labour by phase. [Calculation and source data](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-buzzsaw-methodology/search-techniques.md#time-allocation-what-can-and-cannot-be-recovered).

The next useful allocation question is therefore: **which episodes changed a decision, created a usable operation, exposed an obstruction, or merely repeated settled evidence?** Where runtime telemetry exists, attach measured effort to those episodes. Where it does not, leave it unknown. We should not create an elaborate time-reporting programme to manufacture precision.

## 8. How I would organise the next phase of mibz2 research

The unit of work should be a consequential uncertainty with a usable exit, broad enough to permit several different attempts. The existing claim system can already express that. The agent retains autonomy over how to resolve it and responsibility for carrying useful results through their next eligible steps.

I would concentrate new scientific effort around four connected activities:

**Discover a cheaper operation.** Look for transformations, invariants and representations that remove work. Use exact small cases and counterexamples to test the law. Ask which existing decoder operation would consume the result.

**Search a family of implementations.** Generate or construct multiple substantive variants under the same contract. Let measurements select among them. A losing variant gets a compact retained record and an immediate reasoned next move while budget remains.

**Force contact with the real consumer.** Connect promising pieces early enough to expose construction, mapping, memory residency, ordering and fallback costs. This is where our ideal-parts work becomes an engine for experiments rather than a collection of ceilings.

**Stabilise and finish.** Once a candidate earns expensive verification, freeze that candidate, close the missing obligations, obtain the necessary target-machine evidence, integrate and release. Independent research can continue elsewhere. Compaction, a failed check or a queued result does not dissolve the obligation to finish.

These activities can recur and overlap. A counterexample can send an investigation back to its semantic formulation; a cheap composition can eliminate a whole family before more tuning; a reusable proof can support many subsequent candidates.

### The immediate scientific connections

For the current mibz2 work, the most useful connections are concrete:

- **Existing labelled operations → sparse-anchor adapter → real constructor or consumer.** We already possess substantial mathematics. The next value lies in making it executable at the missing interface, with all labels, coordinates, cycles and storage charged.
- **Constructor cost ledger → upstream representation or consumer redesign.** The top-three-gram baseline is a starting point for changing what is constructed and when, alongside targeted improvements to its remaining expensive traversal.
- **Ideal scanner/worker results → a paid composed challenger.** Experimental components can meet before each independently qualifies as a production default. Removing an intermediate or changing the division of work may matter more than separately perfecting current stations.
- **A genuinely valuable small hot operation → bounded program search.** This is the appropriate place to test actual superoptimisation, after defining the semantic boundary and the composed value of a win.

The **10 GB/s** destination gives these connections scale. The current recorded reference is approximately 4.80 GB/s, or 174.9 ms for the roughly 839 MB primary workload. Ten GB/s corresponds to about 83.9 ms: roughly twice the throughput and a 52% wall-time reduction. With the existing station decomposition unchanged, both the roughly 140 ms scanner and 146.9 ms effective worker term exceed that budget. That directs attention to substantial work removal and recomposition. It does not prove feasibility or dictate that the current decomposition must survive. [Current pinned reference and target](https://github.com/lmmx/mibz2/blob/85b6583a046bf57dfcfaba4dbbe9306fe22fd29c/frontier/DECODER.md#current-target-and-reference).

## 9. Changes to the working system

The [capability transition is merged](https://github.com/lmmx/mibz2/pull/2137). It establishes the 10 GB/s objective, investigations containing multiple variants, shorter entry instructions, point-of-use procedures, and explicit continuation through repair, validation and integration. The existing swarm launch targets, ownership, custody, finite budgets and production checks remain operational. The new scientific investigations cover the labelled-operation bridge and a paid decoder composition.

This deeper study refines that approach: evidence levels are explicitly **not compulsory task phases or fixed agent roles**; source inspection and counterexamples are legitimate instruments; component results carry the conditions that integration may invalidate; narrow diagnostic changes and joint architectural changes have distinct evidential meanings. These refinements live in the existing [capability guidance](https://github.com/lmmx/mibz2/blob/master/frontier/CAPABILITIES.md), with the detailed study available when useful.

The [conservation change is also merged](https://github.com/lmmx/mibz2/pull/2133). It gives passive incident records and already-evidenced dispositions a guarded publication route without creating a separate PR or claim. The completed legacy-closure receipt is preserved in full. This addresses an actual source of administrative work while retaining visibility, immutable records and concurrent-write protection. The incident path passed all 108 swarm tests; applicable integration checks and the exact-head merge checks passed. This work changes research practice and execution support; it does not claim a new decoder speed result.

My recommendation is to keep the autonomous execution engine and change what earns sustained attention inside it. Favour investigations that can change the operation being performed, make an existing result consumable, or falsify a substantial architectural possibility. Let cheap failures redirect work immediately. Concentrate expensive evidence where it decides which candidate becomes trusted software. That is how this phase can produce larger strides without losing the persistence that made the swarm useful.
