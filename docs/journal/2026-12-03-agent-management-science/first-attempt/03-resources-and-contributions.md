## 7. The practical AMS resources: what is worth borrowing?

I would distinguish the resources that might change the quality of your research from those that principally make conventional agent orchestration easier.

**[AMS experimental results repository](https://github.com/agent-sciences/agent-management-science-results)**

High intellectual relevance. Contains experimental code, transcripts, result tables and methodological qualifications. Particularly useful for understanding communication effects and alternative search arrangements.

*Scientific evidence and experimental reference material*

---

**[Shepherd](https://github.com/shepherd-agents/shepherd/)**

Potentially high methodological relevance. Its strongest attraction is the ability to examine counterfactual agent behaviour without rerunning everything from scratch.

*Experimental instrumentation*

---

**[Agent Systems Builder](https://github.com/agent-sciences/builder)**

A visual editor and portable specification format for assembling agent workflows. Useful as a catalogue of organisational patterns, but its predefined flow representation is less naturally suited to your emerging research architecture.

*Workflow design and teaching tool*

---

**[Example systems](https://github.com/agent-sciences/systems)**

Includes proof generation, independent document review, counterfactual checkout testing, flat and pipelined software repair, and creative exploration. These demonstrate small, reusable organisational mechanisms.

*Illustrative experiments and portable workflow specifications*

---

**[Managing Agents that Manage Agents](https://meta-agents-workshop.github.io/)**

ASRI's associated NeurIPS workshop. Relevant as an intellectual community concerned with the oversight, evaluation and governance of agent organisations.

*Research community*

### The Builder's organisational vocabulary

The Builder is particularly revealing because its available primitives make the authors' conception of agent organisation tangible.

It offers ten building blocks grouped into four categories:

| Category | Operations |
|---|---|
| Explore | Sample diverse ideas, work apart |
| Develop | Work alone, divide the work, work together |
| Converge | Choose, combine, ask the human |
| Verify | Outside check, test a counterexample |

These compile into a seven-primitive workflow specification and can be shared through GitHub as portable systems. ([Builder](https://github.com/agent-sciences/builder))

Most of these operations are individually compatible with your approach.

An independently formulated investigation might naturally require counterexample testing, temporary collaboration or multiple independent mathematical derivations.

What I would resist is elevating those operations into a universal, obligatory research lifecycle.

A participant should be able to recognise that an outside check is appropriate without the entire research organisation acquiring a permanent outside-check stage.

The difference resembles that between a programming language and a prescribed program. A vocabulary of useful organisational operations can increase expressive freedom; a compulsory composition of those operations can diminish it.

This is also how I would understand transferable agent skills: **available capabilities rather than prescribed occupations**.

Your existing capability documentation already establishes an important version of this distinction. A participant can draw on another programme's materials without acquiring ownership of that programme or accepting its research direction. Provenance, intellectual access and write authority are deliberately separate. ([Frontier capabilities](../../../../frontier/CAPABILITIES.md))

---

## 8. Cooperative physical experimentation: an especially promising contribution

There is another aspect of mibz2 that differentiates it from most of the initial AMS experiments: the agents participate in research involving a physically situated experimental apparatus.

Your workstation is not merely additional compute. It has epistemic significance.

Cloud agents can develop a hypothesis, implement a prototype, derive expected behaviour and prepare a reproducible experiment. But particular claims about scaling, cache interference, memory bandwidth or machine-specific performance ultimately depend on measurements obtained under appropriate physical conditions.

The research environment therefore contains heterogeneous sources of evidence and asymmetric capabilities.

```mermaid
flowchart TD
    M["Mathematical investigation"] --- E["Shared evidence"]
    S["Software prototype"] --- E
    I["Independent interpretation"] --- E
    P["Production validation"] --- E
    E --- W["Physical measurement"]
    M --- S
    I --- P
```

*Conceptual representation of distributed scientific cooperation mediated through shared material and a physical experimental apparatus. The functions do not imply permanent agent roles.*

This has several implications for AMS.

**Material constraints provide a non-linguistic basis for coordination.** A returned benchmark result, an unavailable dependency or a measurable hardware bottleneck can alter what investigations become worthwhile without another model having to issue instructions.

**Capabilities need not correspond to social roles.** Access to particular equipment or experimental tools creates local asymmetry without establishing a general hierarchy of intelligence or authority.

**The world can correct collective beliefs.** An entire swarm might endorse a performance conjecture that a properly controlled workstation experiment falsifies.

**Experimental capacity is itself an organisational variable.** The system must maintain a useful supply of experiments without treating continuous hardware utilisation as an end in itself.

The workstation replenishment sensor is a small but instructive example. It responds to a verified shortage of repository-local experimental work, not an instruction to keep the machine busy regardless of scientific value. ([Sensate backpressure](../../../../frontier/sensate-backpressure.md))

This brings your research closer to the organisation of a scientific laboratory than to a software company populated by artificial employees.

That is a potentially fruitful framing for discussions with ASRI. Many problems in scientific organisations arise from the relationship between intellectual exploration, limited experimental apparatus, independently produced evidence and changing scientific questions.

Agent organisations offer an unusually inspectable setting in which to study those relationships.

---

## 9. Genuine divergences — including weaknesses in your own approach

A comparative reading would be incomplete if it treated AMS merely as external confirmation of your existing intuitions.

There are several places where its findings present useful challenges.

### 9.1 Temporary tightly coupled work may be valuable

Your rejection of permanent roles is well motivated. It does not necessarily follow that every useful investigation should remain individually conducted.

The AMS prover suggests that convergence can benefit from concentrated collaboration.

A particularly difficult mathematical identity may be better developed through immediate exchanges between several reasoning trajectories than through serial publication of small repository artefacts.

That does not require a standing mathematical team. A temporary concentration of intellectual activity around a problem is entirely compatible with rhizomatic organisation.

Indeed, insisting that every interaction must be mediated through committed files would itself become a rigid organisational prescription.

Acentric organisation should leave open the possibility of locally emerging intensive collaboration.

### 9.2 Environmental representation is not neutral

Your generated brief is an interface between the repository and the arriving participant.

It necessarily selects, compresses and arranges the available material.

That makes it an instrument of attention allocation even where it does not issue instructions.

The capability guide acknowledges that the research-conditions surface is based on structured records and uses bounded rotation of older material. It cannot automatically expose every potentially important relation buried in prose. ([Frontier capabilities](../../../../frontier/CAPABILITIES.md))

This produces a kind of agenda-setting power without an agenda-setting agent.

The danger is that the frontier becomes increasingly good at making certain classes of problem perceptible while rendering others comparatively invisible.

Your own distinction between the map and the tracing is directly relevant. An increasingly elaborate representation of the research territory can inadvertently become a substitute for encountering the territory.

### 9.3 Fresh contexts may sacrifice useful tacit understanding

The case against persistent conversational identity is compelling, particularly where a session has become intellectually committed to a poor hypothesis.

Nevertheless, some investigations require prolonged accumulation of mathematical intuitions that are not easily externalised.

A fresh participant can read the proof, experimental receipt and surviving code. It may not recover the same understanding of why several superficially plausible alternatives failed.

Shepherd's execution traces raise an interesting possibility here: the value of retaining a trajectory without retaining an obligatory identity.

There is a tension between preserving sufficient intellectual continuity and avoiding the accumulated bias of a long-running agent.

I would not assume that either maximum persistence or maximum rupture is optimal for every kind of work.

### 9.4 Autonomous problem formation may become autonomous rationalisation

Agents are extremely capable of constructing plausible explanations for why an investigation is interesting.

That is not equivalent to the investigation having genuine scientific fertility.

Your emerging research-conditions mechanism might elicit original mathematics. It might also elicit a proliferation of superficially distinct inquiries that continually reformulate the same unproductive idea.

Syntactic distinctions between investigation identifiers will not resolve this intellectual problem.

Conversely, an aggressively semantic deduplication mechanism could suppress genuinely different approaches.

This is an unresolved scientific difficulty, not necessarily an invitation to build a more complicated task-admission system.

### 9.5 Negative feedback can become excessively restorative

Sensate backpressure is intended to maintain the collective's operational form.

But a research organisation must sometimes allow that form to change.

A sufficiently dominant collection of restorative signals could repeatedly attract participants away from uncertain investigations and towards the completion of established obligations.

This would reproduce the exploration–exploitation problem identified by March, through environmental signals rather than managerial instructions.

The tension is especially significant because restorative work usually has a clear completion criterion, while fundamental research often does not.

An organisation can become highly effective at finishing the work it already understands while losing its ability to discover unfamiliar work.

Your advisory generative surface is an interesting response, but its effectiveness cannot be assumed in advance.

---

## 10. Where mibz2 could contribute to Agent Management Science

ASRI's eight open research questions provide a useful framework for identifying potential contributions.

| AMS research question | Potential contribution from mibz2 | Evidential maturity |
|---|---|---|
| Q1. When does adding another agent help? | Distinguishing launch, physical-compute and integration capacities | Documented operational experience |
| Q2. What generalises across models and tasks? | A common repository-mediated environment across different harnesses | Promising, not controlled |
| Q3. What communication medium works best? | Stigmergic evidence, leases, research conditions and provisional findings | Implemented mechanisms |
| Q4. How do separate teams interact? | Independently clocked activity and shared experimental material | Partial operational evidence |
| Q5. Which work properties predict organisational structure? | Oracle-mediated decoupling and exact technical interfaces | Particularly strong case material |
| Q6. What structures emerge without imposed organisation? | Independently formed investigations and temporary intellectual concentrations | Emerging hypothesis |
| Q7. What organisations become possible without human self-interest? | Interchangeable workers, disposable identities and state-dependent participation | Strong conceptual relevance |
| Q8. What can agent organisations teach us about human ones? | Environmental regulation, scientific memory and laboratory cooperation | Exploratory |

The question numbering follows ASRI's published research agenda. ([AMS](https://agent-sciences.org/blog/ams/))

I would identify four particularly substantive contributions.

### A. Experimental decoupling as organisational design

This is probably the strongest existing contribution because it emerges from demonstrated technical work rather than solely from a proposed agent architecture.

Your paired-oracle experiments show how appropriate experimental controls can make otherwise coupled investigations more independently evaluable.

The generalisable hypothesis would be that scientific and engineering abstractions can reduce the need for explicit organisational coordination.

This takes contingency theory a step further: instead of merely matching organisation to the work, one can reshape the experimentally accessible work.

It is a useful connection between agent management, software architecture and the philosophy of experimental design.

### B. Self-relieving environmental coordination

Sensate backpressure supplies a concrete alternative to intelligent dispatch.

Its scientific interest lies in the distinction between a fixed assignment, a persistent incentive and a locally generated signal that loses its influence once the relevant condition changes.

The most valuable questions concern whether this produces stable operational cadence with reduced human intervention, and under what conditions competing pressures cause oscillation, starvation or congestion.

These are empirical questions about collective dynamics, not a requirement to add more sensors.

### C. Durable research without durable agents

Your separation of ephemeral participants from persistent, independently verifiable artefacts is a particularly interesting departure from the human organisational analogy.

Human organisations must contend with staff turnover, tacit knowledge and expensive training. Agent organisations can instantiate new participants cheaply, while externalising substantial portions of their intellectual continuity.

Your research asks whether deliberate turnover can become an epistemic resource.

The important outcome would not merely be reduced context consumption. It would be the capacity to recombine knowledge without inheriting all the commitments of the participant that first produced it.

### D. Endogenous scientific problem formation

This is the most original and ambitious direction, but also the least established empirically.

ASRI studies how agent organisations improve their ability to solve problems. Your emerging system investigates how an agent collective might become capable of discovering which problems are worth formulating.

That opens a different research question:

> Under what environmental and epistemic conditions can a collective of independently instantiated reasoning agents generate materially novel, scientifically productive problems without a central allocator or a predetermined decomposition?

This goes beyond the original AMS question of emergent organisational structure.

Even if agents spontaneously develop appropriate working relationships, that does not demonstrate that they can collectively produce a changing scientific agenda.

Problem formation deserves treatment as an object of study in its own right.

---
