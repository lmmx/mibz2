# Agent Management Science and mibz2: from organising agents to cultivating autonomous research

*A comparative critical reading — 3 December 2026*

## 1. The central distinction

There is a much more interesting relationship between Agent Management Science (AMS) and your work than a straightforward opposition between hierarchical and decentralised agent systems.

The distinction I would initially draw is between **the organisation of agents around a problem and the organisation of conditions from which problems can emerge.**

The Agent Sciences Research Initiative (ASRI) defines AMS broadly enough to encompass decentralised organisations, emergent coordination, environmental communication and autonomous adaptation. Its research programme is not committed to the existence of a managerial agent. Indeed, one of its eight foundational research questions explicitly concerns the structures that agents develop when none are imposed. ([AMS](https://agent-sciences.org/blog/ams/); [ASRI](https://agent-sciences.org/))

Nevertheless, its initial experimental programme predominantly considers situations in which:

- The problem is specified in advance.
- Successful performance has a reasonably well-defined external measure.
- The organisation of the agents is an experimental variable.
- The purpose of the organisation is to improve performance against that measure.

Your recent work in mibz2 is beginning to investigate something more open-ended. The research object is not merely the solution to a given software engineering problem, but the continual transformation of a shared technical understanding into new research problems.

That distinction becomes especially clear in your 2 December article. Removing a coordinator was an intervention in the distribution of authority. Removing the requirement for a pre-existing task is an intervention in the production of research itself. ([Dropping the coordinator](https://lmmx.github.io/mibz2/blog/2026-11-26-dropping-the-coordinator/); [From choosing tasks to inventing research problems](https://lmmx.github.io/mibz2/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/))

```mermaid
flowchart TD
    subgraph A["Predominant AMS experimental framing"]
      P["Specified problem"] --> E["Explore"]
      P --> S["Solve"]
      P --> V["Evaluate"]
      E --> M["Measured task performance"]
      S --> M
      V --> M
    end
    subgraph B["mibz2's emerging research framing"]
      I["Investigation"] --- R["Shared research environment"]
      Q["New question"] --- R
      N["Negative result"] --- R
      X["Experiment"] --- R
      I --- N
      Q --- X
    end
```

*Conceptual comparison, not a literal representation of every AMS system. The lower system continually changes the material from which subsequent investigations arise.*

My initial thesis is that mibz2 could be a particularly interesting case within the AMS research programme precisely because it challenges some of the assumptions of its initial experimental settings, without necessarily contradicting its findings.

## 2. The intellectual foundations: two different inheritances

Both projects are unusually interesting because they draw on intellectual traditions outside contemporary LLM engineering. But they enter the problem through different traditions.

### AMS: organisational science

ASRI draws on the accumulated study of human organisations, particularly organisational learning, information processing, decision-making and the relationship between organisational structure and task characteristics.

Its intellectual programme can be understood through several established ideas:

| Intellectual foundation | Relevance to autonomous agents |
|---|---|
| James G. March: exploration and exploitation | Different conditions favour discovering possibilities and exploiting established knowledge. |
| Contingency theory | Organisational effectiveness depends on the character of the work, rather than a universally superior structure. |
| Groupthink | Communication can produce premature intellectual conformity. |
| Superstitious learning | Organisations can mistakenly learn causal lessons from favourable but noisy outcomes. |
| Organisational information processing | The interdependencies of the work determine how much information must move between participants. |
| Independent decision rights | Separating the production and evaluation of a result can improve judgement. |
| Counterfactual organisational learning | Alternative histories can help distinguish genuine causal improvements from accidental successes. |

These traditions supply ASRI with hypotheses to investigate experimentally rather than requiring the researchers to discover effective agent arrangements through blind optimisation. ([AMS](https://agent-sciences.org/blog/ams/))

### mibz2: acentrism, cybernetics and the geometry of research

Your methodological writings approach organisation through a substantially different route.

The five-part *Letting go* series brings together:

- **Pierre Rosenstiehl and Jean Petitot:** acentric automata, interchangeable participants, emergent channels and the limits of central memory.
- **Gilles Deleuze and Félix Guattari:** rhizomatic multiplicity, rupture, cartography, short-term memory and non-arborescent development.
- **Pierre-Paul Grassé:** stigmergy as coordination mediated through environmental modifications.
- **René Thom:** the maintenance of collective form through local responses to boundaries.
- **Systems biology and feedback control:** the regulation of collective activity through conditions that stimulate and subsequently relieve particular pressures.

What distinguishes this inheritance is that it directs attention away from the constitution of a workforce and towards the constitution of the environment in which activity occurs.

The operative question changes from *how should these agents work together?* to *what conditions would make useful cooperation possible without requiring agents to be collectively directed?*

This does not remove organisation. It relocates it.

The Git lease, benchmark receipt, measured frontier, dead-end record and release dependency are all organisational instruments. They simply do not require a permanent agent to interpret and administer them.

### The productive tension between the traditions

Management science can readily accommodate decentralisation, but the rhizomatic critique introduces a more demanding question: can a formally decentralised system continue to reproduce a centralised conception of work?

Your progression from coordinator to frontier to generative sensing is a concrete illustration.

A flat pool of agents taking items from a centrally specified backlog has decentralised execution, but not necessarily decentralised problem formation. Removing the manager while retaining a complete managerial decomposition of the work does not resolve that distinction.

This is where the philosophical material begins to have genuine experimental significance rather than merely supplying evocative metaphors.

## 3. What AMS has actually demonstrated

It is worth treating the four principal AMS experiments individually. They differ considerably in what they establish, how strongly they establish it, and how relevant they are to mibz2.

### 3.1 Groupthink: communication is not an unqualified good

ASRI studied eight Qwen3.5-9B agents working on each of 25 mathematical problems, varying how frequently agents could inspect another participant's Python work.

**Effect of peer reading on agreement**

*Percentage of agent pairs reaching the indicated outcome*

| | Both correct | Same incorrect answer |
|---|---:|---:|
| Independent | 28.4% | 11.3% |
| Peer reading on 25% of turns | 32.4% | 25.3% |
| Peer reading every turn | 43.7% | 32.9% |

*Source: ASRI experimental repository. These are pairwise outcomes, not team-level success rates.*

([Experimental repository](https://github.com/agent-sciences/agent-management-science-results); [AMS](https://agent-sciences.org/blog/ams/))

The important result is not that communication makes agents worse. Communication increased agreement on correct answers and incorrect answers alike.

It creates a coupling between the agents' epistemic trajectories.

This is highly relevant to your rejection of compulsory message passing, although it does not directly validate it.

Your agents still communicate indirectly through:

- Shared technical records.
- Benchmark evidence.
- The generated frontier brief.
- Previously established mathematical claims.
- Provisional findings and cross-references.

Stigmergy is a communication architecture, not an absence of communication. A shared repository can transmit a mistaken assumption just as effectively as a messaging channel if every new session treats its contents as authoritative.

Indeed, fresh contexts could produce an especially interesting phenomenon: independence from previous conversational commitments alongside dependence on a common environmental representation.

An agent might be freed from its own historical biases while remaining susceptible to the accumulated biases of the repository.

**The transferable insight is selective exposure, rather than blanket isolation.**

There may be good reasons for certain investigations to begin from primary material before consulting previous interpretations. The degree to which agents should encounter one another's hypotheses is an epistemic question, separate from the question of how they coordinate file ownership.

#### Experimental limitations

The public results repository is commendably explicit that the groupthink study used one seed and did not control for the additional turns associated with reading peers' work.

Furthermore, the 700 agent pairs per condition are not 700 independent experiments: many pairs contain the same agents and concern the same problems.

The study establishes a credible phenomenon worth investigating. It does not establish an optimal communication frequency, much less an optimal architecture for sustained software research.

### 3.2 Contingency theory: the structure depends on the work

The ProgramLab experiment compared two arrangements of ten agents:

- One coupled group of ten.
- Two partially separated groups of five.

Both used GPT-6 Luna through Codex across 18 program-reconstruction problems.

**Which organisation performed better?**

| | |
|---|---:|
| Coupled team | 14 |
| Decoupled teams | 4 |

*Relative performance varied from a 13.1 percentage-point advantage for the coupled organisation to a 6.5-point advantage for the decoupled organisation.*

([AMS](https://agent-sciences.org/blog/ams/); [Experimental repository](https://github.com/agent-sciences/agent-management-science-results))

This is probably the AMS finding with the strongest direct connection to your existing technical methodology.

But there is a subtle difference.

ASRI asks which organisational structure is most appropriate for a particular task. Your work on the measured frontier asks whether the technical structure of the task can itself be changed to make independent work possible.

Consider your paired-oracle experiments. An improvement to the scanner can be concealed by the cost of another decoder stage. Providing an idealised version of that other stage allows the scanner investigation to measure its own potential independently.

The organisational consequence follows from the technical intervention.

Rather than coordinating two researchers more effectively around their coupled bottlenecks, you have altered their experimental conditions so that they need less coordination in the first place.

That is a potentially significant extension of the AMS contingency argument:

> The information-processing demands of research are not always intrinsic to the original problem. They can sometimes be changed through experimental abstraction.

This could be described as **endogenous decomposability**: deliberately making research more independently investigable through the construction of oracles, exact interfaces, mathematical contracts and suitable experimental controls.

The Permutation Atlas develops a related principle at a higher level. Consumer value, constructor cost, reusable mathematical primitives and production viability can become independently investigable dimensions rather than successive steps of one mandatory development pipeline.

#### Experimental limitations

ASRI appropriately acknowledges that its ProgramLab comparison does not yet identify which task properties determine the better arrangement.

Calling the result a no-free-lunch theorem is arguably stronger than the empirical evidence warrants. A reversal of relative performance across 18 tasks demonstrates a lack of universal dominance within that experiment; it does not constitute a mathematical theorem concerning every possible organisation.

Nor are program reconstruction and open-ended algorithmic research equivalent activities.

Your methodology offers a possible way to deepen the underlying question rather than simply choosing between ASRI's two configurations.

### 3.3 Superstitious learning: agents can optimise towards noise

ASRI examined 150 modifications that had initially appeared beneficial during 43 agent-harness optimisation runs using GEPA, MetaHarness and AdaEvolve.

When the selected modifications were evaluated again, most of their apparent gains were not retained.

**Re-evaluation of 150 initially successful modifications**

**22%** retained gain

| | |
|---|---:|
| Better | 22% |
| Within one standard error | 71% |
| Worse | 7% |

*Better and worse denote differences of at least one standard error relative to the parent configuration.*

([AMS](https://agent-sciences.org/blog/ams/))

This is an unusually pertinent finding for mibz2.

Your research already confronts the same fundamental problem through benchmark variation, cache effects, clock hysteresis, competing bottlenecks, machine-dependent behaviour and changes to baselines.

Your frozen experimental gates, matched controls, negative results, exact commit pins and distinction between VM observations and physical-machine evidence are not simply good software engineering hygiene. They are mechanisms for preventing an autonomous organisation from learning false lessons.

There is, however, an additional dimension in your work.

An improvement can be entirely real and still fail to deliver an overall performance gain because it belongs to the wrong computational regime or because another stage dominates.

This gives us at least three distinct classes of apparently unsuccessful research:

| Result | Epistemic interpretation |
|---|---|
| Apparent improvement disappears on replication | Likely noise or selection bias |
| Local improvement survives but whole-system performance does not improve | Genuine result whose value is constrained by other costs |
| Proposed method fails but establishes a mathematical obstruction | Negative result that changes the research landscape |

The AMS harness-optimisation experiment principally addresses the first category.

Your Atlas is designed to preserve the second and third as well.

That distinction is important because the proper treatment of a false improvement is not the proper treatment of a genuine but presently uneconomic mathematical primitive.

#### Experimental limitations

The superstitious-learning results are persuasive as a warning about selection bias, but the one-standard-error threshold is not a conventional strong significance criterion. The 71% in the middle category should not be interpreted as proof that every one of those changes is ineffective.

I also found that ASRI's public experimental repository describes the underlying logs for this particular study as not yet deposited. Its headline finding is therefore less independently auditable from the currently published repository than the groupthink result.

### 3.4 The mathematical prover: exploration, convergence and independent verification

ASRI's flagship system combines independent exploration, collaborative proving, separate evaluation and the ability to revisit previous search states.

**Success on 23 difficult ArXivMath problems**

*GPT-6.1 Sol, medium reasoning effort*

| | |
|---|---:|
| Independent swarm | 35% |
| Coupled prover | 57% |
| Full exploration and proving system | 78% |

([AMS](https://agent-sciences.org/blog/ams/))

The system is designed to prevent a collection of agents from becoming trapped in one conceptual approach. It retains previous search states and can restart from an alternative trajectory after a proposed proof fails.

The architecture is deliberately heterogeneous across phases: independence is advantageous for exploration, whereas tightly coupled collaboration can be advantageous when developing a proof.

I see three relevant parallels with mibz2:

First, independent review is already a familiar mechanism in your repository. ASRI's separation of generation and evaluation reinforces its value but does not require a new permanent reviewer identity.

Second, the preservation of previously explored states is conceptually related to your practice of retaining mathematical results and unsuccessful investigations.

Third, the prover recognises that exploration and convergence need different conditions.

The deepest divergence is that the prover still seeks the answer to an externally supplied problem. Its archive permits alternative paths towards that answer.

Your Atlas permits a previously unsuccessful path to become valuable in relation to a different problem that did not exist when the original investigation took place.

The latter is a substantially more open form of research memory.

### An important qualification about the prover's headline result

The underlying results repository reveals two details that materially change how I would interpret the headline improvement from 35% to 78%.

| Configuration | September: median cost | October: median cost |
|---|---:|---:|
| Full prover | $12.28/problem | $27.13/problem |
| Four-agent proving team | $2.91/problem | $10.36/problem |
| Lone agent | $0.56/run | $0.47/run |

The independent baseline aggregates success across up to eight attempts in September and four in October.

The full system's improvement is therefore not demonstrated under equal expenditure. It may be a very worthwhile way of spending additional compute, but the published comparison does not isolate organisation from computational investment.

Moreover, success required acceptance by a model-based judge and agreement with the paper's answer. The repository explicitly states that the proofs have not been checked by a person. ([Experimental repository](https://github.com/agent-sciences/agent-management-science-results))

These are important qualifications for the broader claim that management science can substantially improve reasoning performance.

In mibz2, your executable correctness contracts provide a complementary advantage: many claims can be checked against a computational reality that does not depend on another model finding the argument persuasive.

That gives your domain particular value for studying autonomous cooperation.

---
