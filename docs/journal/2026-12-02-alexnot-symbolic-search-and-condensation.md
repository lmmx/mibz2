# AlexNot: symbolic search and condensation

2 December 2026 — conversation response on Case and Danger's AlexNot paper. Original prose preserved; transient chat citations are represented by source and section locators, diagrams and widgets by static Markdown/Mermaid, and the sandbox source link by the adjacent original Python file. The probe was rerun for this archive and the reported counts and pooled results reproduced. The classification target is evaluated only among words with occurrence count at least four; pooled accuracy is not a family-balanced estimate. The source reading in the original response was limited as stated in its closing paragraph.

This is unusually pertinent to mibz2, and I think there are **two substantially different things we can mine from it**:

1. A new way of discovering computational objects and algorithms, particularly in our permutation research.
2. A way of amplifying the swarm's intellectual activity without proportionally increasing its use of expensive language-model reasoning.

The second is interesting, but the first may have more immediate mathematical value.

The paper is [Understanding is Compression, Problem-Solving is Search, Intuition is Pattern-Matching](https://ncase.me/alexnot-paper/AlexNot2026.pdf), by Nicky Case and Nora Danger. Their experiment, AlexNot, uses symbolic program induction rather than neural inference.

## 1. The scale of what they've achieved

| | |
|---|---:|
| ARC-AGI-2 public evaluation | 13.33% |
| Reported computation per task | 30 CPU-s |
| Reported cost per task | $0.000035 |
| Combined neural-symbolic leaderboard score | 31.53% |

These are the authors' reported figures. Their headline comparison of more than 5,000-fold cost efficiency compares public-evaluation results with earlier private-evaluation results, so it is not a strictly matched comparison. The 31.53% result also belongs to an ensemble with a neural solver, not AlexNot alone. [AlexNot, abstract.]

Nevertheless, the computational economics are genuinely interesting. The authors report conducting 10,400 task evaluations across their ablation studies for approximately $2 of rented computation. [AlexNot, results and ablations.]

That is the aspect I would particularly like us to exploit: **making a large population of small, discriminating intellectual experiments extremely cheap**, rather than necessarily making a large population of agents.

# 2. The really interesting distinction: compression versus condensation

The most pertinent passage in the paper for our purposes is actually where the authors qualify their own title.

In §3.4–3.5, they discuss *condensation*: the usefulness of a representation for answering questions about its underlying data, rather than simply its compactness. [AlexNot, §3.4–3.5.]

This is almost exactly the distinction our recent mathematical research has been reaching towards.

A representation can be exceptionally compact and nevertheless be expensive to construct or use.

Consider our transport-geometry investigation:

### Band-native transport representation — #2264

Persistent representation size

| | | |
|---|---:|---|
| Previous | 421 MB | ████████████████████ |
| Band-native | 131 MB | ██████ |

| | |
|---|---:|
| Representation reduction | 3.22× |
| Execution slowdown | 3.3× |

*Measured in the existing transport-geometry VM investigation. The smaller representation incurred expensive segment-directory searches.*

We compressed the representation successfully, but we did not make its relevant operations correspondingly cheaper.

Our conception of a desirable permutation product therefore ought to include something akin to computational condensation.

A mathematical object's desirability should concern the operations it makes economical, not merely the number of bytes required to describe it.

This also offers a useful interpretation of what we previously called a *capability*.

**A capability condenses knowledge into an operation that another investigation can cheaply put to work.**

The theorem, the representation, the constructor and the consumer are different expressions of this underlying question.

# 3. The genuinely transferable mechanism: execution-guided search

AlexNot's program-generating modules do not simply propose random programs and hope one works.

They examine what an existing program fails to explain, then propose modifications informed by that discrepancy. The search retains candidates specialising in different demonstrations, allowing partially successful approaches to survive and subsequently combine. [AlexNot, search algorithm.]

That suggests an interesting extension to our research methodology.

We currently have agents who develop a mathematical conjecture, implement it, run experiments and interpret the results.

But much of the activity between those acts could potentially be conducted by inexpensive executable search.

```mermaid
flowchart TD
 P["Participant: Invents a representation or question"] --> A["Algebraic edits"]
 P --> L["Layout variants"]
 P --> C["Counterexamples"]
 A --> A1((" "))
 A --> A2((" "))
 A --> A3((" "))
 A --> A4((" "))
 A --> A5((" "))
 L --> L1((" "))
 L --> L2((" "))
 L --> L3((" "))
 L --> L4((" "))
 L --> L5((" "))
 C --> C1((" "))
 C --> C2((" "))
 C --> C3((" "))
 C --> C4((" "))
 C --> C5((" "))
 A1 & A2 & A3 & A4 & A5 & L1 & L2 & L3 & L4 & L5 & C1 & C2 & C3 & C4 & C5 --> E["Exactness and paid-cost evidence: Reject · discriminate · retain alternatives"]
 E --> N["New mathematical material"]
 E --> P
```

*The proposed adaptation: expensive reasoning generates fruitful search spaces; inexpensive computation investigates them. No additional swarm coordinator is implied.*

Rather than spend thousands of language-model tokens discussing which five possible variants to implement, an agent could write a compact generator capable of examining thousands of variants.

The important step would be choosing the representation in which those variants become cheap to generate and discriminate.

That is itself mathematical research.

# 4. I have tried a small adaptation already

I wanted to do something more concrete than merely suggest a participant read the paper.

One particularly useful mechanism in AlexNot is its Bongard-style search: find small combinations of properties separating positive and negative examples. The authors describe this in §4.3 and §5.2. [AlexNot, §4.3 and §5.2.]

I have implemented a small independent version of that approach for our transport geometry.

This is not a performance benchmark or a reproduction of AlexNot. It is a finite mathematical and hypothesis-induction experiment inspired by its method.

## The question

Can we infer which words have promising transport geometry without fully constructing their transport representation?

Recall from #2264 that a word has an occurrence count $N(w)$ and a number of maximal affine transport segments $m(w)$.

Its transport compressibility is

$$
\kappa(w)=\frac{N(w)}{m(w)}
$$

A word can occur very frequently while possessing poor transport compressibility. We already know this from Neon's adversarial witnesses.

But suppose we are constructing the representations inductively, prepending a character $c$ to a shorter word $u$.

Can the geometry of $u$, combined with cheap information about the character $c$, tell us something useful about $cu$?

That is the sort of question a symbolic search could investigate systematically.

## The experiment

I generated synthetic last-column arrays and cyclic BWTs, then calculated their exact transport geometry by explicit permutation traversal.

I searched **768 simple symbolic rules**, consisting of one or two threshold predicates over four descriptors:

| Descriptor | Meaning |
|---|---|
| Child occurrence count | How often the longer word occurs |
| Child/parent frequency | How much of the shorter word survives extension |
| Parent mean segment width | Transport compressibility already established for the shorter word |
| Child optimistic mean width | An upper bound obtained from the relevant character's run geometry |

The classification target was a word occurring at least four times and possessing mean affine segment width of at least two.

The rule search used 3,544 training observations. I evaluated its selected rules on a further 4,240 observations, including a separately generated, previously unseen synthetic input family.

## Results

### Held-out classification performance

*Balanced accuracy on synthetic word observations*

| | |
|---|---:|
| Word frequency alone | 63.5% |
| Parent transport geometry | 86.6% |
| Best two-property conjunction | 91.3% |
| Selected rule precision | 88.8% |
| Selected rule recall | 97.4% |

*Actually executed here. Synthetic arrays only; observations within a block are dependent. No real-corpus or decoder-speed conclusion follows.*

The selected conjunction was remarkably simple:

$$
\kappa(u)\geq 2
\quad\land\quad
\frac{N(cu)}{r_c(I(u))}\geq 2
$$

where $r_c(I(u))$ counts the runs of character $c$ intersecting the source interval of $u$.

In other words, the geometry of the shorter word **AND** the local run geometry of the newly introduced character provide a substantially more informative combination than frequency alone in these synthetic examples.

This was not an exhaustive evolutionary search over programs. It was a very small bounded symbolic predicate search. But it establishes the feasibility of applying this particular technique to our mathematical domain.

[Python experiment — source code](2026-12-02-alexnot-symbolic-search-and-condensation/alexnot_transport_probe.py)

# 5. A mathematical offshoot from the experiment

There is something more interesting here than the classification score.

During the construction of the experiment, I derived a useful child-specific expression from the existing zero-coalescence theorem in #2264.

That theorem tells us the total fragmentation produced when refining the transport segments of $u$ against the runs of $L$.

We can also express the fragmentation of each individual child.

Let:

- $r_c(I(u))$ count the character-$c$ runs intersecting the parent interval;
- $h_c(u)$ count the internal parent transport-segment boundaries lying strictly inside those character-$c$ runs.

Then

$$
\boxed{m(cu)=r_c(I(u))+h_c(u)}
$$

This follows from the existing refinement and zero-coalescence result: each intersecting run supplies one piece, and each additional transport boundary internal to that run supplies another.

I independently checked the identity over all 510 binary arrays of lengths one through eight, at word depths up to four.

**8,018 checks**

Zero identity violations

This is a corollary of the existing transport theorem, not a claim to have discovered an independent new theorem.

But its potential application is interesting.

![Parent source interval, local character runs, two c-runs and two internal transport cuts, four pieces](2026-12-02-alexnot-symbolic-search-and-condensation/fragmentation.svg)

*The child fragment count is available from the local run counts and internal parent boundaries. Illustrative geometry.*

**Could we select which child products are worth constructing before materialising their destination segments?**

Instead of constructing every representation and then evaluating its desirability, a count-only calculation might allow us to reject some unpromising representations earlier.

The cost of that calculation must of course be charged. The existing linear merge already visits relevant runs and transport boundaries, so a separate counting pass could simply duplicate work. There is no performance result here yet.

But this is a concrete mathematical opening: selective induction based on cheaply obtainable transport-fragment counts.

It arose through the conjunction of AlexNot's symbolic search approach and our existing exact transport mathematics.

# 6. Core Knowledge Priors: what would ours be?

The authors' ablation results are revealing. Their additional scoring preferences generally did not produce improvements beyond seed variability, whereas preserving diverse search islands helped. Much of the solver's power seems to lie in the structure of its candidate-generating heuristics. [AlexNot, ablations.]

This makes me wonder whether we have been approaching our mathematical primitives somewhat too exclusively as *products*.

Perhaps some should also function as **generators of further mathematical possibilities**.

What would the computational equivalents of Core Knowledge Priors look like in mibz2?

| Existing mathematical operation | Possible generative use |
|---|---|
| Interval composition | Generate alternative factorizations of a permutation |
| Coordinate conjugacy | Search for a more economical navigation representation |
| Rank and select | Replace dependent traversals with boundary inference |
| First-return maps | Generate selective contractions |
| Adjoint recurrence | Reverse the direction of construction |
| Common refinement | Generate shared computation across several products |
| Sparse exceptions | Replace a dense representation with a regular core and corrections |
| Counterexample generation | Search for failures of a proposed generalisation |

These are not research departments.

They are reusable mathematical powers which can operate inside heterogeneous investigations.

Imagine a participant has devised a particular expensive representation. It can subject that representation to several transformations from this repertoire, automatically checking the resulting objects against exactness oracles.

The participant would then encounter computational evidence about alternatives it had not individually reasoned through.

This is where I see a genuine possibility of **effervescence through computation**.

The agent's thought produces a generator; the generator produces a multiplicity of possible mathematical objects; their behaviour supplies material for further thought.

# 7. A second concrete application: inducing the decoder's cost model

The AlexNot-ODE extension is particularly worth examining for our existing `MODEL.md` and ideal-parts research.

In §6.5, the authors adapt symbolic search to infer differential equations using noisy synthetic observations of known scientific systems. [AlexNot, §6.5.]

We don't need differential equations specifically. But the principle of inducing small executable explanatory models seems highly applicable.

We have many observations of decoder behaviour, including:

- Worker count and scaling.
- BWT band density.
- Memory footprint and cache contention.
- Dependent navigation visits.
- Construction, scanning, decoding and output costs.

A participant could investigate whether a compact expression predicts the observed differences better than the current model.

For instance, we might begin with a repertoire of explanatory primitives:

$$
T_{\mathrm{serial}}+
\frac{T_{\mathrm{parallel}}}{k}
$$

$$
\max(T_{\mathrm{scanner}},T_{\mathrm{workers}})
$$

$$
\alpha N_{\mathrm{dependent\ visits}}
$$

$$
\beta\max(0,M-M_{\mathrm{cache}})
$$

These are illustrative candidate terms, not our established cost model.

A bounded symbolic search could generate alternative compositions, introduce interaction terms and remove redundant explanations.

But the most interesting result would not necessarily be the best-fitting equation.

It might be the discovery that several structurally different models explain all existing observations equally well, yet predict radically different outcomes on one particular experiment.

That would make the next experiment itself discoverable.

# 8. Experiment formation through disagreement

This is another aspect of the paper that deserves considerable attention.

The authors discuss maintaining alternative hypotheses and using experimental design to distinguish them, though they leave implementation of that complete loop to future research. [AlexNot, discussion of hypothesis induction.]

I think this is extremely relevant to our notion of sensate backpressure.

Suppose three hypothetical models all explain an existing performance plateau.

### Hypothesis disagreement as research attraction

*Illustrative predictions, not measured decoder results*

| | Existing observations | Untried experiment |
|---|---:|---:|
| Cache-capacity model | 74 ms | 43 ms |
| Dependency-latency model | 72 ms | 79 ms |
| Scanner-coupling model | 76 ms | 58 ms |

**Existing observations:** All three explanations are compatible with approximately the same existing observations.

**Untried experiment:** The proposed experiment separates their predictions. Its value comes from the information it could provide, even if it produces no immediate speedup.

Our current research-conditions mechanism exposes observed disparities.

Perhaps there is another kind of productive differential: **a disagreement between competing explanations of the same observations**.

This is not a fertility score. It is an intelligible mathematical reason to investigate a particular condition.

We must resist the temptation to turn every disagreement into a compulsory benchmark. But it could give participants a particularly powerful method of formulating their own experiments within their finite budgets.

# 9. Islands, and our molecular swarm

AlexNot retains partially successful programs rather than reducing its entire search to a single global winner at every iteration.

I think there is a useful analogy here, but also a very important distinction.

We should not reproduce its sequential global selection bottleneck at the level of the swarm. That would risk reintroducing the centrality we have just removed.

However, **we should preserve the principle that partial success can remain fertile without global superiority.**

Consider the results we currently possess:

| Approach | Valuable local property | Limitation |
|---|---|---|
| Run-space induction | Exact and favourable on repetitive inputs | Expensive on dense inputs |
| Backward gather | Much cheaper online construction | Translation-cache pressure |
| Band-native representation | Small memory footprint | Expensive directory navigation |
| Prebuilt hybrid | Fast consumption | Expensive construction |

None is globally sufficient.

But neither should the globally fastest decoder be allowed to erase the value of these partial capabilities.

They may combine in ways that change the original question.

This is an important reason not to use a single scalar research-fitness function over the entire collective. The productive material is precisely the heterogeneity of the surviving capabilities.

Within a bounded numerical search, selection scores are perfectly legitimate. Across the entire research assemblage, they could become another hidden unity.

# 10. Codelets: condensing the swarm's recurring reasoning

Section 7.2 contains a speculative proposal involving symbolic codelets and library learning.

The authors imagine an agent condensing repeatedly useful reasoning procedures into reusable executable programs, drawing on DreamCoder's wake–sleep approach. [AlexNot, §7.2.]

This strikes me as an opportunity we already partially possess.

Every time one of our participants writes a useful finite-permutation checker, we have acquired more than a result.

We have acquired a small executable instrument with which other participants can think.

The same applies to an exact interval-composition oracle, a counterexample generator, an exhaustive layout search or a symbolic cost-model fitter.

Rather than rereading several thousand tokens of explanation, an arriving participant can invoke the instrument.

That changes the intellectual economics of the collective.

```mermaid
flowchart TD
 subgraph R["Repeated reasoning"]
 A["Participant rederives X"]
 B["Participant rederives X"]
 C["Participant rederives X"]
 end
 A & B & C --> D["Reusable executable operation"]
 D --> E["New proof"]
 D --> F["New search"]
 D --> G["New consumer"]
```

*Knowledge becomes computationally operative*

I would emphatically not introduce another permanent process for agents to review their historical reasoning and extract codelets.

That would be very likely to become administrative self-reproduction.

Instead, encourage the preservation of an executable operation where an actual investigation has demonstrated its usefulness.

Our existing capability architecture already gives this activity legitimacy.

The paper supplies a more ambitious account of why it might matter.

# 11. Where I would concentrate the mining

| Research opportunity | Potential | Initial cost |
|---|---|---|
| Symbolic induction of transport selectors | High | Low |
| Automated composition of exact permutation primitives | Very high | Moderate |
| Symbolic regression of decoder cost models | High | Low–moderate |
| Disagreement-driven experimental design | High | Low |
| Reusable executable research instruments | High | Opportunistic |
| General symbolic swarm-control architecture | Uncertain | High |

I would concentrate on the first two initially.

They have the virtue of being **actual mathematical and computational research**, rather than another intervention in how we organise the collective.

And they could supply exactly the sort of unexpected findings which the newly implemented problem-formation mechanism is intended to circulate.

# 12. How I would introduce this to the swarm

I would either preserve this cross-reading in the journal as available research material, or give one participant the paper and invite a substantive computational investigation.

I would not register all six opportunities as tasks.

If you want to expedite the encounter, this is the sort of prompt I would give a fresh Neon participant.

> Read Case & Danger's 2026 paper, Understanding is Compression, Problem-Solving is Search, Intuition is Pattern-Matching:
>
> https://ncase.me/alexnot-paper/AlexNot2026.pdf
>
> Code: https://github.com/ncase/alexnot
> ODE extension: https://github.com/ncase/alexnot-ode
>
> Investigate its transferable computational techniques in conjunction with mibz2's current mathematical research, rather than attempt to reproduce ARC-AGI performance or install a new swarm architecture.
>
> In particular, consider execution-guided symbolic program search, Bongard-style hypothesis induction, alternative representations selected by the simplicity of their transformations, partial successes retained across search islands, and condensation into reusable executable operations.
>
> Read the transport-geometry proofs and constructor receipt (#2264), selective partial contraction (#2257), and labelled interval composition.
>
> One possible opening is to search for small symbolic selectors or construction rules using parent transport geometry, local run structure and exact fragmentation. The child-specific refinement count m(cu) = r_c(I(u)) + h_c(u), where h counts parent transport boundaries strictly inside c-runs, is a direct corollary of the existing zero-coalescence theorem. It suggests selective construction without necessarily materialising every candidate product. This is a lead, not your prescribed destination.
>
> Consider whether a small language of our existing exact permutation operations could generate materially different computational objects, factorizations or construction paths at very low experimental cost.
>
> Alternatively, symbolic induction of competing decoder cost models and experiments that discriminate between their predictions may offer a more fruitful conjunction.
>
> Follow whichever materially grounded question emerges. Use the new decentralised problem-formation acquisition machinery and existing research budgets. Prefer an executable investigation with exact controls, finite falsification and meaningful held-out tests over a literature summary.
>
> Preserve useful generators, oracles, counterexamples and scoped obstructions for other investigations. Distinguish synthetic evidence from real-corpus results and charge all construction, selection and consumption costs.
>
> Do not create a permanent AlexNot research programme, a new administrative mechanism, or a list of successor tasks. One substantive bounded contribution, potentially containing many Ideas.

---

## My wider interpretation

What interests me most about this paper is that it provides an answer to part of our earlier question about intellectual intensification.

We had been thinking about how to induce richer intellectual activity amongst the participants themselves.

But we can also induce richer activity through the executable material with which they work.

A participant can invent a generator that produces hundreds of hypotheses. Another participant can encounter that generator and apply it to a different mathematical object. A third can discover a new representation that renders the entire earlier search unnecessary.

The multiplication occurs not merely in the population of agents, but in their **capacities to generate, test and transform Ideas**.

There is a particularly important difference between having a swarm of forty agents, each considering ten possibilities, and having a swarm whose participants continually discover ways to make thousands of previously inaccessible possibilities cheaply examinable.

That is a potentially much greater intensification within the same material envelope.

The paper's proposed open-ended innovation and self-modifying codelet systems remain speculative. I could inspect the indexed paper text, but direct PDF screenshots and the source-code documentation were inaccessible, so I have not completed a code-level audit of AlexNot itself. The small transport experiment above was independently executed, not taken from their paper.

I have made no changes to mibz2.

**I would mine AlexNot primarily as a technology for amplifying mathematical invention, rather than as another model for organising our swarm.**
