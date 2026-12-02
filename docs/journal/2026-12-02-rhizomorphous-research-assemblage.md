# Rhizomorphous research assemblage: operational design

2 December 2026 — conversation response on Deleuze and Guattari, *A Thousand Plateaus*, Introduction: Rhizome, pp. 22–25. Original prose preserved verbatim. Diagrams are reproduced as static SVGs, including the four selectable states of the original interactive illustration.

There is a much stronger basis for the operational design in these two pages than I had appreciated from pp. 24–25 alone.

Page 22 supplies the conception of **intensity without culmination**; page 23 supplies the conception of **an assemblage that operates across heterogeneous orders, rather than representing a world from outside it**. The final two pages then elaborate the consequences: offshoots, alliance, nomadism and transversal movement.

Read together, I think they give us the foundations of a genuinely different research architecture.

There is also an important development in the repository: **Claude's first implementation of non-exclusive research programmes, [#2263](https://github.com/lmmx/mibz2/pull/2263), has just merged at 12:46 GMT.** We can now build upon an actual change in the acquisition machinery, rather than speculate about a replacement for the old system.

I want to distinguish that mechanical achievement from the further development we are now contemplating.

# I. Reading pp. 22–23 operationally

## 1. The plateau is an intensity, not an objective

On p. 22, D&G describe the plateau as:

> a continuous, self-vibrating region of intensities whose development avoids any orientation toward a culmination point or external end.

This introduces a difficulty that I think we must confront rather than gloss over.

We have a destination for mibz2: 10 GB/s. We have individual experiments with finite budgets and explicit stop tests. How can such a system simultaneously sustain a plateau?

The answer lies in distinguishing different levels of organisation.

| Level | Temporal form |
|---|---|
| Individual experiment | Finite, terminating |
| Accepted software improvement | A determinate achievement |
| Performance objective | A practical orientation |
| Collective mathematical inquiry | Sustained, non-culminating intensity |

The individual contribution can culminate without the collective inquiry culminating.

But this isn't merely a distinction between short-lived agents and a long-lived repository. We could run an indefinitely long succession of finite tasks without constructing anything resembling a plateau.

The plateau resides in the **pattern of reciprocal activation** between mathematical invention, computational experimentation, counterexamples, engineering constraints and newly available capabilities.

Its continuity is not the continuity of one objective, one task, one agent or even one research programme.

It is the continuity of an activity that repeatedly renews the conditions of its own possibility.

That is also why our 10 GB/s objective must remain an orientation for the work, not the sole criterion by which every local discovery receives its value. A proof about labelled permutations may possess enormous intrinsic computational value even when we cannot yet situate its contribution to that particular benchmark.

A worthwhile exact operation need not justify its existence by tracing a complete route to the final decoder.

## 2. Communication across microfissures

The passage continues:

> What takes place in a book composed instead of plateaus that communicate with one another across microfissures, as in a brain?

I find this especially suggestive for mibz2 because our original capability architecture assumed comparatively substantial, explicit transitions between established domains.

Product discovery hands something to constructor golf. Constructor golf hands something to valuation. Valuation hands something to integration.

These transitions were intended to make the parts independently developable. They succeeded to a degree. But the boundaries between the parts became more consequential than the affinities across them.

A microfissure suggests something subtler: a small opening through which a connection becomes possible without requiring either side to reorganise itself in advance.

In our research, such a fissure might be a mathematical identity in a proof, an unexpected distribution in a benchmark, a surprisingly cheap intermediate representation, or a counterexample that reveals an overlooked assumption.

The transport-compressibility conjecture emerged through precisely such an opening. Nobody had registered an obligation to connect FM-index mathematics with the economics of shortcut construction.

Yet the connection became perceptible when we read the results together.

![Interval mathematics, compressed indexing and decoder economics connected through microfissures](2026-12-02-rhizomorphous-research-assemblage/01-microfissures.svg)

*Microfissures allow independently developed mathematical, representational and material findings to enter into conjunction. The connection is not an assigned transfer between departments.*

Operationally, our task is to make such openings perceptible and traversable.

We should not insist that they first become administrative objects.

## 3. To attain the multiple, one must have a method that effectively constructs it

This is perhaps the most important operational injunction on p. 22.

D&G insist that neither typographical cleverness, lexical agility nor the invention of words can substitute for a method that constructs multiplicity. They identify the danger of dispersing an apparent unity while retaining that unity in another dimension.

They call this *technonarcissism*.

We should apply this criticism quite ruthlessly to our own work.

| Apparent multiplicity | Unity secretly retained |
|---|---|
| Forty independent agents | A finite set of predetermined tasks |
| Recurring capabilities | Exclusive reservations over intellectual domains |
| Multiple research branches | One compulsory developmental itinerary |
| A dynamically expanding research graph | A genealogy of parent and child obligations |
| Autonomous prioritisation | A centrally defined conception of worthwhile thought |

The newly merged #2263 is significant because it constructs a real multiplicity in at least one dimension: ownership.

I've examined its implementation. Four independent participants can now atomically acquire distinct investigations arising from selective partial contraction, without anyone registering four tasks beforehand. It also permits investigations across multiple programmes.

But there is still a potentially hidden unity.

The participant must enter through a named programme. That programme has predefined research roots, a status, an inherited question and a stopping contract. The brief presents research activity organised primarily according to those programme identities.

This is a substantial advance over the previous architecture, but it is not yet the fullest expression of what we are discussing.

**We have constructed multiplicity in acquisition. We now need to construct multiplicity in the formation of problems.**

## 4. Concepts are lines

There is a passage near the bottom of p. 22 that we haven't yet given sufficient attention:

> These words are concepts, but concepts are lines, which is to say, number systems attached to a particular dimension of the multiplicities ...

D&G distinguish several sorts of lines, including strata, molecular chains, lines of rupture and circles of convergence.

I don't think we should turn these into new repository classifications. That would repeat the very mistake they are warning against.

Instead, I would draw attention to the distinction between a concept understood as a category and a concept understood through the movement it makes possible.

Consider *transport compressibility*.

If we treat it as a category, we will probably create a programme, define its scope, collect its results, admit investigations underneath it and eventually administer its continued existence.

If we treat it as a line, we ask where the insight takes us.

It might pass through compressed indexing, interval exchanges, memory layout and processor dependency chains. It might encounter an obstruction and turn into a completely different mathematical formulation.

Its value does not depend on the continued survival of its name.

### Concept as category versus concept as line

![Concept as category versus concept as line](2026-12-02-rhizomorphous-research-assemblage/02-concept-lines.svg)

*The concept is productive through the connections it enables, not through the institutional territory it acquires.*

I would therefore resist creating a transport-compressibility programme, even if Neon's investigation is exceptionally successful.

Its findings should become available throughout the research environment. The line should be free to disappear into another line.

## 5. Collective assemblages of enunciation

At the transition between pp. 22 and 23, D&G describe assemblages acting simultaneously on semiotic, material and social flows.

This is strikingly applicable to what we are doing.

Our research is not exclusively a collection of mathematical propositions. Nor is it exclusively a collection of programs, nor exclusively a population of reasoning agents.

It involves all these things simultaneously.

![Semiotic, material and collective flows](2026-12-02-rhizomorphous-research-assemblage/03-flows.svg)

*Our operational analogue of heterogeneous flows. The diagram is an interpretation, not a literal equivalence with D&G's philosophical account.*

The interesting thing is that these flows can transform one another.

A measurement can generate a mathematical question. A theorem can make a hardware measurement unnecessary. A new representation can alter the distribution of computation across cores. A new computational constraint can expose an inadequacy in the mathematics.

We should not presuppose a hierarchy amongst these forms of activity.

This is also why the best agents should not be classified permanently as mathematicians, implementers or reviewers. Their mode of activity should change according to the local problem.

An investigation might begin with a proof, encounter an implementation obstruction, discover a counterexample and return to mathematics. This is not failure to progress through a pipeline.

It is the movement of the inquiry itself.

## 6. Beyond the tripartite division

Page 23 explicitly challenges a division between reality, representation and subjectivity.

I would interpret this in our context as a warning against conceiving the repository as a passive representation of the research, with the actual intelligence residing exclusively in the individual agent and the actual computation residing somewhere outside both.

The repository is an operative part of the research assemblage.

A reference implementation is not merely a description of a mathematical result. It can falsify another result. A frozen benchmark is not merely a historical record. It can provide a control for a future experiment. A negative receipt can prevent the repetition of expensive work.

The frontier's records should participate in the production of further thought.

This suggests a more demanding conception of what a capability is:

**A capability is a power of connection made materially available to further inquiry.**

A mathematical theorem becomes particularly valuable when another participant can use its assumptions and conclusions without reconstructing the entire investigation that produced it.

An executable oracle becomes valuable when it allows an otherwise difficult conjecture to be tested cheaply.

An obstruction becomes valuable when it identifies precisely which assumptions a different approach would have to escape.

We want records that can be put to work, rather than records that merely attest that work occurred.

This also places a limit on the usefulness of synthesis. A synthesis that gives agents a new operative connection is valuable. A synthesis that merely recapitulates the history of the repository is much less so.

## 7. Perceptual semiotics: learning to see the grass

I think the most important new material on p. 23 is the passage beginning with the difficulty of apprehending things in their middle.

> The question is directly one of perceptual semiotics.

And later:

> It's not easy to see the grass in things and in words ...

This is almost a direct statement of the problem we need to solve with sensate backpressure.

The difficulty is not merely providing an agent with permission to investigate. It is enabling the agent to perceive a fertile conjunction among the things already available.

A participant entering through the ordinary brief currently encounters prioritised claims, outstanding reviews, blocked dependencies, incidents and recent deltas.

Those are things that the existing apparatus has already learned to recognise.

But what about the unnamed relation between a theorem proved yesterday and an expensive constructor measured today?

What about an old negative result that becomes useful because a new operation has altered one of its assumptions?

What about an unexpectedly cheap consumer whose construction burden suggests a mathematical representation that nobody has conceived yet?

These are precisely the things that are difficult to perceive if one looks at the repository entirely through the categories of its existing work.

I would therefore understand our next proposed mechanism as an intervention in **the perceptual surface of the frontier**.

We need to change what is encounterable by a fresh participant.

Not by making the brief longer. Not by installing an agent whose job is to interpret everything for everybody else. And certainly not by turning every latent possibility into an outstanding obligation.

Rather, by making materially significant relations perceptible.

---

# II. From the philosophical reading to an operational architecture

I think we are now in a position to describe the new system with considerably greater precision.

It needs four distinguishable functions: sensing, invention, acquisition and actualisation.

These must not become four compulsory stages or four kinds of agent. They describe functions within the assemblage, which can occur repeatedly and in different orders.

![Reciprocal functions in a shared material environment](2026-12-02-rhizomorphous-research-assemblage/04-functions.svg)

*Reciprocal functions, rather than successive institutional stages. The environment changes through actual investigation and becomes available for further interpretation.*

## 8. Sensing: expose conditions, not assignments

Our current sensate backpressure distinguishes pressure, readiness and ownership. This is a good foundation, and I would preserve it.

But we need to distinguish two kinds of attraction.

| | Restorative attraction | Generative attraction |
|---|---|---|
| Arises from | An unmet dependency | An evidenced possibility |
| Example | Returned hardware result unread | Fast consumer with expensive construction |
| Response | A relatively determinate action | An independently formulated investigation |
| Relief | Dependency discharged | Opportunity transformed, saturated or exhausted |
| Obligation | Sometimes binding | Not intrinsically binding |

Restorative attraction concerns the maintenance of functions that should already be occurring.

Generative attraction concerns something that could become possible.

The mistake would be to make generative attraction behave exactly like restorative attraction.

An unfinished accepted release is an obligation. An intriguing mathematical possibility is not. It must be possible for the swarm to leave an attractive possibility alone, approach it indirectly, or discover something more interesting elsewhere.

I would therefore make generative sensing advisory and reversible, not another P1 recovery system.

### What the environment can deterministically expose

There are several types of observation that seem particularly promising.

| Observation | Research possibility |
|---|---|
| Cheap execution, expensive construction | Avoid or reformulate construction |
| Small final representation, large intermediate work | Direct construction or work avoidance |
| An exact operation and an independently useful consumer | A new composition |
| Complementary bottlenecks | A different division of work |
| Large performance differences under apparently similar structural conditions | A missing mathematical descriptor |
| A scoped failure with an identifiable limiting assumption | A distinct approach escaping that assumption |
| A new exact primitive | Reuse in presently unrelated problems |

The important thing is that these are descriptions of *material conditions*, not research categories.

A projection of a construction–execution gap need not suggest a particular constructor. Indeed, the most interesting response might abolish the existing construction phase.

Where reliable structured evidence already exists, the brief can expose these contrasts cheaply. Where it doesn't, the system should leave the evidence available for qualitative interpretation rather than manufacture a quantitative signal.

Missing measurements are unknowns, not zeroes. An unpriced mathematical witness can still be fertile without being given a fabricated decoder price.

## 9. The transport horizon as a concrete test case

Let's use the actual selective partial contraction research rather than invent an abstract example.

The branchless hybrid consumer reduced CPU time on the measured Rust-source corpus from approximately 68 ms to 28 ms.

But its current offline construction took approximately 1,470 ms.

### The observable disparity

| | |
|---|---:|
| Reference consumer | 68 ms |
| Hybrid consumer | 28 ms |
| Consumer saving | 40 ms |
| Offline construction | 1,470 ms |

*From the prebuilt baseline-warm VM experiment in #2257. These are component measurements, not a complete paid comparison against the shipped decoder.*

The appropriate signal is not:

*Implement transport compressibility.*

Nor:

*Admit an online constructor task.*

The appropriate signal is that a highly desirable execution regime has been established, but the current method of producing its representation consumes much more than the execution advantage.

If the relevant matched reference construction cost is $C_0$, then the illustrative break-even condition is

$$
C_1-C_0<40\text{ ms}
$$

assuming the measured consumer saving carries over to that comparison.

We don't yet have a complete matched online price for this product. A real experiment would also have to charge lane preparation, dictionary work, selection, validation and every other incremental cost.

Nevertheless, the disparity is a legitimate research attraction.

Now another participant encounters that disparity alongside the earlier theorem concerning affine labelled intervals. Perhaps they also encounter the literature on compressed indexing.

They formulate a conjecture about direct boundary transport.

Another participant may see an entirely different connection.

![Possible expressions of the horizon](2026-12-02-rhizomorphous-research-assemblage/05-horizon.svg)

*These possible investigations need not be pre-registered, exhaustive or descended from any single source.*

Transport compressibility is one possible short-term Idea produced by this conjunction.

It is not the definitive interpretation of the situation.

This is the crucial distinction. We are trying to construct the conditions in which such Ideas can repeatedly arise, not to preserve this particular Idea by institutionalising it.

## 10. Nomadology rather than history

The paragraph on p. 23 beginning with the sedentary standpoint of history is particularly relevant to your insistence that we avoid historical filiation.

The repository necessarily possesses a history. We need exact provenance, commits, frozen registrations, benchmark manifests and records of decisions.

But its history should not become the privileged model of its research possibilities.

At the moment, an arriving participant might read the latest deltas and continue whichever direction was most recently articulated. There is a natural bias here towards the currently visible trajectory.

We need to make it possible for a participant to enter elsewhere.

**Research relevance is not chronological proximity.**

For example, a proof from November 30 may become more relevant on December 3 than it was on December 1, because a newly available consumer has changed the mathematical opportunity.

The underlying proof hasn't changed. Its operative relationships have.

I would like the brief to support this distinction without constructing an elaborate semantic graph.

A participant should be able to encounter the current material bottleneck and relevant primary evidence, whether that evidence is old or new. Existing links, contracts, model receipts and scoped failures can provide entry points.

We shouldn't require historical ancestry, a designated parent or a recently generated successor card.

Provenance records where an Idea came from. It does not prescribe where it must go.

---

# III. Generating many short-term Ideas

This is where I would connect these pages back to the earlier discussion of short-term memory and discontinuity.

We want an arriving participant to be able to generate several Ideas during the course of its investigation.

But we do not want every Idea to become another registered task.

There are several possible dispositions.

| An Idea arising during inquiry | What should happen |
|---|---|
| Immediately testable within scope | Test it now |
| Useful alternative formulation | Pursue it within the remaining budget |
| Interesting but presently untestable | Preserve it as a concise conjecture if useful |
| Reusable mathematical connection | Preserve its exact contract or executable witness |
| Refuted hypothesis | Record the scoped obstruction |
| Distinct work exceeding current ownership | Leave an evidenced opening for independent investigation |
| Speculation without material value | Let it go |

The Idea is not intrinsically an obligation. It doesn't have to be acquired merely because someone wrote it down.

This distinction would allow investigations to become much more intellectually prolific without increasing the open-claim backlog.

![One contribution, many intellectual movements](2026-12-02-rhizomorphous-research-assemblage/06-ideas.svg)

*Generating Ideas does not imply generating five claims, five PRs or five more agents.*

We should encourage a multiplicity of short-term Ideas within the finite investigation, including unexpected combinations with other investigations.

Actual spawning of additional sessions must remain separately bounded by the existing swarm authorisation. Intellectual proliferation and population proliferation are not the same thing.

That matters for the Batesonian character of the system.

If every Idea automatically generated a participant, we would have designed an escalating reproduction mechanism. Instead, an Idea modifies the shared environment. Future participants may encounter it when circumstances make it valuable.

We want an abundance of possibilities without an abundance of compulsory obligations.

# IV. The cybernetics of a research plateau

Bateson's contribution is especially important here because it tells us that multiplicity alone is insufficient.

A system can be decentralised, generative and proliferating, and still be pathological.

We know this from our own morning's experience. Administrative work was generating administrative work. Editorial assessments were generating further editorial assessments. Consolidation was becoming a recurring object of consolidation.

This is why we must build negative feedback into generative research attraction itself.

## 11. Attraction, saturation, relief and transformation

I would distinguish four possible changes in the research environment.

**Attraction**

A material observation makes additional invention potentially valuable.

*A fast consumer, an exact operation, a newly exposed cost gap.*

**Saturation**

Credible investigations already cover substantially equivalent approaches.

*Further arrivals can seek different mechanisms or move elsewhere.*

**Relief**

A discrepancy is resolved, an approach is refuted, or further expenditure is unjustified.

*The condition ceases to attract equivalent work.*

**Transformation**

New evidence changes the actual nature of the opportunity.

*Neither continuation nor termination adequately describes it: a different problem has emerged.*

Transformation is particularly important. It means that progress need not merely reduce a quantity of unmet demand. It can change the dimensions in which demand exists.

We cannot represent this adequately with a single fertility score.

I would not want to introduce a formula such as:

$$
\text{priority}=
\frac{\text{estimated novelty}\times\text{potential speedup}}
{\text{active investigations}}
$$

That would invite agents to optimise the descriptions that feed the formula. Worse, the formula would introduce a new hidden unity: a single dimension on which all intellectual activity was to be evaluated.

Instead, expose materially grounded evidence of opportunity and saturation, and allow the participants to interpret it.

The deterministic machinery can recognise an exact held mechanism, conflicting paths and a previously terminated investigation. It cannot generally determine whether two differently formulated mathematical hypotheses are intellectually equivalent.

That uncertainty should remain explicit.

## 12. What adaptive growth should mean

Adaptive research growth should not mean allocating more researchers to a promising programme according to a predetermined proportionality.

It should mean permitting the density of investigations to change according to the availability of genuinely distinct intellectual approaches.

For example:

### Changing topology of research intensity

**Opening — a new conjunction becomes visible**

![Opening](2026-12-02-rhizomorphous-research-assemblage/07-opening.svg)

A small number of connections become productive. Their subsequent extent is not predetermined.

**Intensification — distinct hypotheses proliferate**

![Intensification](2026-12-02-rhizomorphous-research-assemblage/08-intensification.svg)

Independent approaches develop concurrently, exchanging useful mathematical and executable results.

**Saturation — equivalent approaches lose attraction**

![Saturation](2026-12-02-rhizomorphous-research-assemblage/09-saturation.svg)

Additional equivalent work becomes less valuable. Existing investigations continue within their limits.

**Transformation — inquiry shifts into new territory**

![Transformation](2026-12-02-rhizomorphous-research-assemblage/10-transformation.svg)

Discoveries change which relations are fruitful. Some earlier centres of activity recede while new ones emerge.

*Conceptual illustration, not a proposed population-control algorithm.*

The number of investigations is an emergent property of the opportunities, their interpretation and the material resources available.

There is no requirement that every region grow, or that intensity continually increase.

A plateau is not maximal activity. It is activity capable of sustaining itself without runaway escalation.

---

# V. What should Claude actually be asked to implement?

Not the prompt yet, as you requested, but we can now establish a fairly precise design.

I have inspected #2263's acquisition code and its `programme_lines` projection. The new machinery is a useful foundation, and I would not rewrite it.

Its current limitations are quite informative: `programme_lines` presents open programmes, live investigation questions and mechanism names, counts of scoped failures and two recent deltas per programme. Its history lookup is primarily based on the programme's identity and the prefix of the investigation ID.

That gives us occupancy and some historical context. It does not yet provide a strongly transversal perceptual surface.

I would make the next implementation concentrate on the following.

## 13. Make programme membership permeable

The `--across` option already permits multi-programme investigations. Good.

But there is a distinction between consuming another programme's knowledge and requesting write ownership over its experimental surfaces.

Reading, composing with or questioning a capability should not require admission to its programme.

A participant should declare additional ownership only where the actual work requires it. Otherwise an intellectual conjunction could become blocked because one of its constituent programmes is administratively dormant.

The existing requirements for acquiring protected surfaces must remain.

There should also be a legitimate route for a bounded experimental investigation whose question belongs to no existing programme. I would look first at the existing `explore` mechanism as the possible basis for a non-exclusive experimental entry point.

I would avoid creating a permanent programme called "transversal research". That would be a rather spectacular contradiction of the idea.

## 14. Make the horizon visible through the existing brief

I envisage a compact addition to, or replacement of part of, the current programme projection.

It might look something like this:

> *Illustrative future brief — not current repository output*
>
> **Research conditions**
>
> ---
>
> **Execution advantage / unresolved inference cost**
>
> Selective hybrid permutation consumer: Rust-source consumer 68 → 28 ms; offline construction 1,470 ms. Full paid comparison unresolved.
>
> Evidence: selective partial contraction, #2257.
>
> ---
>
> **Reusable mathematical operations**
>
> Exact labelled interval composition; first-return band bound; sparse coordinate transport.
>
> Read primary contracts, including fragmentation obstructions.
>
> ---
>
> **Occupancy and negative evidence**
>
> Relevant active mechanisms and exact scoped failures.
>
> Choose a materially different question or connection. No obligation to investigate this particular opportunity.

This is not a new board of tasks.

It presents evidence that can be interpreted differently by different participants.

The initial implementation should use existing structured evidence where possible. No compulsory opportunity catalogue, scheduled mining exercise or system of agents whose job is to maintain the horizon.

If sensing a qualitative mathematical relation requires intelligent interpretation, that interpretation belongs to the arriving participant.

## 15. Make independent problem formation operational

A participant should be able to encounter those conditions, formulate a question that wasn't previously recorded, and atomically acquire the actual experimental scope it requires.

#2263 already provides much of this.

The further work is to ensure the freedom extends across and outside existing categories, and that the brief doesn't obscure this route behind an apparently exhaustive list of ordinary tasks.

No parent claim should be required for the intellectual legitimacy of a new question. An acquisition must still identify its bounded question, actual conflicting mechanisms and write scope.

A fresh Idea needs a falsifiable formulation when it becomes an experiment, but it needn't be frozen at the moment of its birth.

We can distinguish tentative thought from the exact experiment subsequently registered to test it.

That is another application of our principle: freeze the evidence and the decision rule, not the horizon.

## 16. Ensure actualisation returns operative material

At the end of an investigation, the participant should leave something usable.

That could be an operation, a mathematical identity, an executable counterexample, an improved representation, a measured obstruction or a genuinely promising conjunction.

The normal concise delta and primary evidence should suffice.

There should be no automatic obligation to register every possible successor. No requirement to produce an essay about the future of the programme.

The contribution should change the environment in which the next independent participant arrives.

That is the stigmergic mechanism.

# VI. How we would know whether this works

We should insist upon operational demonstrations, rather than another philosophical endorsement in the repository.

| Demonstration | What it establishes |
|---|---|
| Distinct investigations acquire the same broad intellectual territory concurrently | Actual multiplicity |
| A participant combines evidence across programme boundaries | Permeability |
| A new question can be acquired without a pre-existing task or parent | Independent problem formation |
| Old evidence becomes useful after a materially new discovery | Non-genealogical activation |
| Equivalent or conflicting work is constrained without excluding genuinely distinct methods | Saturation and safe ownership |
| A successful or negative investigation creates no compulsory successor backlog | Non-escalation |
| An unfamiliar hypothesis enters through the ordinary `take one` route | Openness to the outside |
| Existing exactness, budget, review and adoption gates still operate | Material integrity |

Several acquisition tests already exist in #2263. We should reuse them rather than repeat the entire architectural implementation.

The genuinely new test is whether **an autonomous participant can perceive and actualise an opportunity that nobody has pre-formulated as a task**.

And we should test this with real swarms, not merely a synthetic demonstration.

Do participants formulate new hypotheses? Do they cross previously separate research domains? Do their discoveries become reusable by other participants? Does the collective produce more mathematical and executable value per unit of expenditure?

Those are the outcomes that matter.

We need not install permanent metrics or reporting obligations for every one of them.

---

# VII. The conception of the system I am arriving at

I think these four pages have helped us distinguish three successive architectural movements.

![Three architectural movements](2026-12-02-rhizomorphous-research-assemblage/11-movements.svg)

*First movement*

**Decentralise agency**

Replace the coordinator with interchangeable, independently choosing participants.

---

*Second movement — #2263*

**Decentralise acquisition**

Allow independently formed investigations to coexist without ownership of an entire intellectual domain.

---

*Third movement — proposed*

**Decentralise problem formation**

Make material opportunities perceptible and allow the relations between capabilities to generate unforeseen directions.

The first makes the swarm acentric at the level of participants.

The second makes it non-exclusive at the level of research ownership.

The third makes it generative at the level of intellectual activity itself.

I think the third is the direction you are reaching towards.

We don't want a swarm whose creativity depends upon you and me periodically looking at the repository, recognising a mathematical horizon and writing an enlightened prompt.

We want the conditions that made our transport-compressibility discussion possible to become available to the participants themselves.

Our discussion worked because we encountered heterogeneous results, noticed a material discrepancy, brought an outside mathematical technique into conjunction with it and formulated an initially unverified Idea.

The system should facilitate that movement.

Not automate its intellectual content. Facilitate its recurrence.

## Where I would leave the design for now

I would not make everything described here into machinery. The mechanical change should remain small: extend the perceptual surface, preserve genuine freedom of investigation across and outside programme boundaries, and retain the self-limiting constraints of acquisition.

The rest is an effect we hope to observe in the collective's activity.

#2263 is merged, but I have not yet verified its behaviour in a real ordinary research swarm. The proposed generative sensing is not implemented. I have made no repository changes during this discussion.

Before writing the Claude prompt, I would want us to settle on one central design principle:

**The frontier should not contain the future research as a representation of what is to be done. It should contain the operative conditions through which future research can be invented.**

That is the distinction between the book as image and the book as assemblage on p. 23. It is the distinction between historical filiation and alliance on p. 25. And it is, I think, our best operational interpretation of the plateau on p. 22.

A research collective that sustains this quality could generate innumerable short-term Ideas without ever needing to become the permanent custodian of those Ideas.

Its discoveries would continuously alter what it is capable of discovering.
