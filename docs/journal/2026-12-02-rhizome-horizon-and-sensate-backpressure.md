# Rhizome, horizon and sensate backpressure

2 December 2026 — conversation response on Deleuze and Guattari, *A Thousand Plateaus*, Introduction: Rhizome, pp. 24–25, and the capability shift. Original prose preserved verbatim; equations are rendered in Markdown math and diagrams are reproduced as static SVGs.

I think the two pages push us beyond the proposal for adaptive parallel research that we formulated earlier. That proposal is a necessary mechanical change, but it still risks preserving the intellectual organisation from which we are trying to escape.

We have to distinguish **the multiplicity of participants from the multiplicity of thought**. The former is a question of concurrency; the latter concerns the very constitution of the problems being investigated.

What follows is my reading of pp. 24–25 of *A Thousand Plateaus*, and how I would instrumentalise the passages in mibz2 without reducing them to another set of standing instructions.

# 1. The precarious and pragmatic framework

On p. 24:

> Even in the realm of theory, especially in the realm of theory, any precarious and pragmatic framework is better than tracing concepts, with their breaks and progress changing nothing.

The particularly interesting qualification is *with their breaks and progress changing nothing*.

There can be immense apparent activity within a conceptual structure without the structure itself ever changing. We can develop better constructors, find new products, refine the valuation machinery, and nevertheless remain committed to an unquestioned conception of what construction, products and valuation are.

This is relevant to our recent experience. The transition from tasks to capabilities changed the stated purpose of the work, but largely preserved its operational form: a participant takes a claim, completes it, and releases it for another participant.

The capability became a recurring task.

We changed the vocabulary without sufficiently changing the conditions under which thought operates.

### Instrumentalisation

I would preserve the mechanical integrity of the frontier while making its intellectual categories provisional.

| What should be stable | What should remain precarious |
|---|---|
| Exactness contracts | Research categories |
| Preservation of evidence | Choice of mathematical primitive |
| Atomic ownership | Boundaries between investigations |
| Resource constraints | Distribution of research intensity |
| Experimental integrity | Conception of the problem |

This distinction matters because precariousness must not be confused with unreliability.

The machinery should be reliable precisely so that the thought it supports can be adventurous.

# 2. The assemblage and its outside

D&G ask on p. 24:

> How can the book find an adequate outside with which to assemble in heterogeneity, rather than a world to reproduce?

Later, they distinguish the nomadic assemblage from the installation of another model.

I think this has an unexpectedly concrete application to our research environment.

The frontier must not become a model of the entire space of possible research. If it does, the agents will increasingly reproduce the frontier's existing conception of the problem rather than encounter something genuinely outside it.

Consider what has been fruitful in mibz2:

- Interval-exchange mathematics entering permutation construction.
- Compressed indexing entering inverse-BWT navigation.
- Cache geometry entering mathematical partitioning.
- Queueing theory entering decoder architecture.
- Cybernetics entering the organisation of the research collective.

The value of these encounters wasn't that someone had anticipated them and created the appropriate research lane. It was that heterogeneous material could enter into composition with what already existed.

Our frontier should facilitate encounters of this kind, rather than attempt to enumerate them beforehand.

The [capability direction](https://github.com/lmmx/mibz2/blob/master/frontier/CAPABILITIES.md) already gestures towards this by explicitly allowing investigations outside its capability map. The new acquisition semantics should make that freedom operational, rather than merely declarative.

# 3. Don't sow, grow offshoots

> Don't sow, grow offshoots! Don't be one or multiple, be multiplicities!

This is where I would reconsider the nature of research recruitment itself.

Sowing, in our context, would mean preparing a population of tasks in anticipation of a population of agents. We want sixteen agents, so we manufacture sixteen independently acquirable questions.

Growing offshoots is different. Research changes the environment in such a way that further research becomes possible.

The selective partial contraction result is fertile because its existence has changed what can now be investigated.

![Sowing: anticipated multiplicity. Growing: emergent multiplicity. New connections alter the available territory.](2026-12-02-rhizome-horizon-and-sensate-backpressure/01-offshoots.svg)

*The lower topology is not a predefined collection of descendants. Its connections arise through investigation.*

There is an important qualification here. Even the metaphor of offshoots can become genealogical if we insist that every new investigation must descend from one particular previous result.

We need to allow connections that have no single parent.

# 4. Alliance rather than historical filiation

On p. 25:

> The tree is filiation, but the rhizome is alliance, uniquely alliance.

I would take your qualification about historical filiation very seriously.

It would be a mistake to replace the existing task system with a research graph in which every discovery generates a set of child investigations, which themselves generate more children.

That would be a dynamically expanding tree, not necessarily a rhizome.

It might even reproduce the administrative escalation that we've spent this morning correcting.

Instead, the agent should be able to encounter an old mathematical result, a recent performance obstruction and an external mathematical technique, and construct an alliance between them.

Their chronological relationships are irrelevant to their potential composition.

![Historical filiation and alliance](2026-12-02-rhizome-horizon-and-sensate-backpressure/02-alliance.svg)

*The new problem arises through the compatibility of heterogeneous material, not through its descent from a designated ancestor.*

Provenance must of course remain intact. We want to know where evidence comes from, what it establishes and what its limitations are.

But **provenance should not determine the topology of future thought.**

An old receipt is not necessarily less fertile than a new one. A negative result may be more fertile than a positive result when placed in conjunction with some other capability.

# 5. The horizon and sensate backpressure

This is where I think we can make a genuinely interesting extension of the existing [sensate backpressure mechanism](https://github.com/lmmx/mibz2/blob/master/frontier/sensate-backpressure.md).

Most of our current sensations are of things that should be happening but have stopped happening.

The workstation queue is empty. An accepted release has stalled. A returned result remains unread.

These are relatively determinate conditions, with identifiable remedies.

Research is different. We can sometimes sense that something is becoming possible without knowing precisely what it is.

**The horizon is not an unfinished task. It is an incompletely actualised possibility.**

Transport compressibility is our case study.

We sensed a relation between several discoveries:

| Existing evidence | Unactualised possibility |
|---|---|
| Sparse boundary geometry | Navigation could be constructed geometrically |
| Labelled interval composition | Families of paths can share computation |
| Expensive shortcut constructors | Much dependent work remains avoidable |
| Fast prebuilt hybrid consumers | There is value in finding a different construction |
| FM boundary transformations | Destinations might be inferred without chasing rows |

We formulated transport compressibility as one possible expression of that relation.

But we must not now freeze transport compressibility into a permanent recurring programme. That would be to confuse our present apprehension of the horizon with the horizon itself.

Perhaps Neon will discover that our rank-boundary formulation is inadequate, but that a different algebraic representation captures something more powerful.

That would be a successful outcome.

## What should the sensor actually sense?

I would call the underlying condition a *capability gap*, rather than a missing task.

Consider construction and execution costs:

$$
T_0=C_0+E_0
$$

$$
T_1=C_1+E_1
$$

We have established cases where the challenger consumer is substantially cheaper:

$$
E_1<E_0
$$

Yet construction consumes the advantage:

$$
C_1-C_0>E_0-E_1
$$

That discrepancy is an observable condition. It is not a direction to implement transport compressibility.

It tells the arriving participant that a desirable operation exists, but its actualisation is obstructed by some paid cost.

### Illustrative capability gap

![Existing operation, promising but expensive operation, and economical construction — horizon. Construction and execution.](2026-12-02-rhizome-horizon-and-sensate-backpressure/03-capability-gap.svg)

*Conceptual costs, not benchmark measurements. The discrepancy attracts invention without specifying its method.*

The sensation should expose the discrepancy. The intelligence of the participants should determine how to respond.

Perhaps they reduce construction. Perhaps they discover a different consumer. Perhaps they find that a joint representation makes the distinction between the two costs obsolete.

We should not have to know which of these will happen to make the opportunity attractive.

# 6. Attraction without escalation

There is a danger in the mechanism I'm describing. Every promising result could generate an inexhaustible attraction towards further investigation.

That would not be a plateau in the Batesonian sense. It would be positive feedback, potentially reproducing the schismogenesis we discussed in the blog series.

Research attraction needs its own self-limiting links.

![Sensed capability gap, independent inquiry, new evidence and changed opportunity, with saturation, refutation and verified relief.](2026-12-02-rhizome-horizon-and-sensate-backpressure/04-attraction.svg)

*The evidence can intensify, diminish, redirect or extinguish the original attraction.*

An active credible investigation should diminish the attraction of equivalent investigations, without extinguishing attraction to a materially different approach.

A scoped mathematical obstruction should reduce attraction to the refuted formulation, not necessarily to the entire problem.

A successful result may dissolve the original discrepancy and reveal a completely different one.

And if nothing credible remains, the research should be capable of resting.

I would not implement a numerical fertility score at this stage. We don't have evidence that such a score could capture the qualitative relations involved. The deterministic machinery should expose grounded discrepancies, resource constraints, actual occupancy and known negative results. The agents supply the intellectual judgement.

That is consistent with our original conception of sensation: **sensation resides in the environment; cognition remains distributed.**

# 7. The middle is where things pick up speed

The final paragraph seems to bring everything together.

> The middle is by no means an average; on the contrary, it is where things pick up speed.

And:

> Between things does not designate a localizable relation going from one thing to the other and back again, but a perpendicular direction, a transversal movement that sweeps one and the other away.

This makes me think that our capability shift shouldn't merely make transitions between existing research domains cheaper.

Transport compressibility is interesting precisely because it could undermine the distinction between product discovery and constructor golf.

Previously, we asked:

1. What permutation products are desirable?
2. How can we construct them more cheaply?

But if the transport geometry of a word determines how cheaply its shortcut representation can be inferred, then construction is already implicated in the discovery of the product.

The two questions become something different:

**What exact computational objects are simultaneously economical to infer and economical to consume?**

![Product discovery and constructor golf crossed by a transversal line: a different computational primitive, economical inference AND consumption.](2026-12-02-rhizome-horizon-and-sensate-backpressure/05-transversal.svg)

*Transversal movement changes the formulation of the problem, not merely the rate of exchange between its former categories.*

This is our version of the logic of the AND.

The conjunction doesn't simply connect established entities. It produces something that could not have been formulated quite the same way within either of them.

# 8. What I propose we actually change

I would incorporate this into the capability acquisition work already commissioned, rather than establish another separate project.

There are three mechanical consequences.

| Existing tendency | Proposed direction |
|---|---|
| Acquire a recurring capability claim | Form and acquire a bounded investigation |
| Follow a recorded successor | Sense a material opportunity and independently formulate an approach |
| Remain within a research category | Permit transversal investigation across or outside categories |

The existing receipts should be available as evidence of possible leverage, not as compulsory historical itineraries. Programme labels should aid navigation, not determine permission or intellectual scope.

We should not require an agent to nominate a parent investigation. Nor should every discovery produce a new card, a new pressure mechanism or an obligatory follow-up.

Where existing evidence permits a cheap deterministic projection of a capability gap, expose it through the existing brief. Where that requires qualitative interpretation, let the arriving participant encounter and interpret the primary material.

Transport compressibility is not yet an established general mathematical or performance capability. Its proposed identity and economical implementation still require independent verification. That uncertainty is precisely what makes it a useful case study, rather than something to install as doctrine.

I would first establish the acquisition changes Claude is implementing, and use the next autonomous research waves to observe whether this kind of transversal investigation actually occurs. We should add mechanical sensing only where we find a concrete recurring failure to perceive a valuable opportunity.

---

## The deeper objective

The aim is not a swarm that perpetually completes research tasks.

Nor is it a swarm that perpetually reproduces a collection of research programmes.

It is a collective capable of sustaining an intensity of mathematical invention, where each local discovery can change the conditions under which further discoveries become possible.

Individual contributions are finite. The knowledge they leave behind is durable. But the relations through which that knowledge becomes active should remain mobile.

**Freeze the evidence, not the horizon. Preserve the traces, not the itineraries. Regulate the intensity, not the direction of thought.**

That is how I would instrumentalise these pages.
