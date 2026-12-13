# 2026-12-11: Gliding research relay — reading Valiant's bridging model

*Research discussion, preserved from the 11 December 2026 conversation. Prose retained; chat-only visualizations rendered as static Markdown/Mermaid, and inline source citations represented as links. Proposed comparisons and diagrams are illustrative, not measurements or adopted protocol.*

The strongest distinction I see is between **synchronizing knowledge and synchronizing permission to work**.

Your agents already have asynchronous knowledge exchange. A running seat can encounter a new result, reinterpret its question and incorporate that result into its contribution. The full barrier doesn't provide that capability; it imposes an additional restriction on when another piece of research can begin.

That makes your problem more interesting than conventional parallel execution. You're not simply distributing a computation among three processors. You're distributing a process that *discovers what computation should be performed next*.

I think the central design principle for the relay could be:

**Synchronize research decisions rather than researchers.**

A seat should be able to extend a mathematical argument independently, but a decision to abandon a proof strategy, accept a bound or commit to a particular decoder architecture might genuinely benefit from synchronization.

Those are fundamentally different operations.

## 1. Reading Valiant in the context of your relay

I was able to access [your arc::exp copy](https://arc.spin.systems/exp/2026/12/bsp-bridging/) as well as the original 1990 paper.

There is a particularly striking passage on page 105 of *A Bridging Model for Parallel Computation*. Valiant explicitly allows components to be excluded from synchronization:

> The synchronization mechanism can be switched off for any subset of the components

He then explains that these components can continue exchanging messages without being bound to the completion of work elsewhere. [Original paper](https://web.mit.edu/6.976/www/handout/valiant2.pdf).

Your glider is therefore remarkably close to something Valiant already accommodates in his original model, rather than being a departure from BSP altogether.

There is, however, an important difference. For his performance results, Valiant restricts local computation to information available at the beginning of a superstep. His analysis consequently does not depend on the order in which messages arrive within that superstep.

Your relay deliberately exploits that order. B publishing before A finishes is potentially important to the mathematical content of A's eventual result.

That is where your design goes beyond the analytical abstraction used in the paper.

### Mapping the BSP cost model

| BSP concept | Research relay equivalent |
|---|---|
| Processors $p$ | Claude Code, Codex and Antigravity |
| Local computation $w_i$ | Mathematical reasoning, proof construction, coding and experimentation |
| Router | Shared Git journal and its discovery mechanism |
| Communication volume $h$ | Results and supporting material exchanged between seats |
| Communication cost $g$ | Cost of transferring information, in the strict BSP analogy |
| Synchronization periodicity $L$ | Granularity of checking whether a round can advance |
| Superstep | A round of research contributions |
| Parallel slackness | Having more worthwhile research directions available than seats to pursue them |

The familiar modern expression for the cost of a BSP superstep is:

$$
T_{\text{step}}=\max_i(w_i)+gh+L
$$

Valiant's original formulation uses periodic completion checks and treats communication startup separately before absorbing it into the bandwidth charge. [Original paper](https://web.mit.edu/6.976/www/handout/valiant2.pdf).

For your relay, I'd separate communication into three distinct costs:

- **Transport:** committing, pushing, fetching and discovering a result.
- **Interpretation:** reading and understanding its mathematical significance.
- **Integration:** changing an existing argument or research direction in response.

Git makes transport relatively inexpensive. Interpretation and integration, however, can require considerably more reasoning than producing the original message.

Strictly speaking, these latter two are computational costs, not router costs. But distinguishing them is important because adding seats increases not only the supply of research but also the amount of research everyone potentially has to digest.

### Two different sources of acceleration

Ignoring barrier-check and transport overhead for a moment, let $t_A,t_B,t_C$ represent the elapsed times until publication in a round.

For the full barrier:

$$
T_{\mathrm{ABC}}=\max(t_A,t_B,t_C)
$$

For the synchronized pair:

$$
T_{\mathrm{AB}}=\max(t_A,t_B)
$$

The direct reduction in the pair's round duration, assuming unchanged work, is:

$$
\Delta T=\max(0,t_C-T_{\mathrm{AB}})
$$

But that captures only one of the effects you're interested in.

**What happens when C leaves the barrier?**

*This is a scheduling model, not a throughput forecast. The original adjustable visualization is shown at its default settings: A = 10 min, B = 4 min, C = 6 min.*

~~~mermaid
gantt
    title Full barrier
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    Research :a1, 00:00, 10m
    section B
    Research :b1, 00:00, 4m
    Barrier wait :crit, b2, after b1, 6m
    section C
    Research :c1, 00:00, 6m
    Barrier wait :crit, c2, after c1, 4m
    section Round
    Next round :milestone, 00:10, 0m
~~~

~~~mermaid
gantt
    title Pair + glider
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    Research :a1, 00:00, 10m
    section B
    Research :b1, 00:00, 4m
    Barrier wait :crit, b2, after b1, 6m
    section C (independent)
    Research :c1, 00:00, 6m
    Free to continue :active, c2, after c1, 4m
    section Round
    Next pair round :milestone, 00:10, 0m
~~~

| Metric | Default settings | General expression |
|---|---:|---|
| Pair's round duration saved | 0 min | $T_{\mathrm{ABC}}-T_{\mathrm{AB}}$ |
| C's enforced idle time removed | 4 min | $T_{\mathrm{ABC}}-t_C$ |
| Full barrier idle time | 10 seat-min | $3T_{\mathrm{ABC}}-t_A-t_B-t_C$ |
| Pair + glider barrier idle time | 6 seat-min | $2T_{\mathrm{AB}}-t_A-t_B$ |

C is not the straggler. The pair's cadence is unchanged, but C is free to pursue further implications.

If $t_C>T_{\mathrm{AB}}$: C is the straggler. Excluding it accelerates the pair's rounds even if C produces exactly the same research.

If $t_C=T_{\mathrm{AB}}$: C finishes at the pair's boundary. There is no immediate timing gain in this particular round.

I'd distinguish the effects as:

**Continuation acceleration:** a fast-finishing glider can perform additional useful work within the same elapsed time.

**Critical-path acceleration:** removing a slow seat from the synchronization set shortens the synchronized pair's rounds.

Antigravity could provide the second benefit without ever becoming a particularly fast researcher. And on other rounds, it might provide the first.

Neither benefit requires you to discard the intellectual diversity it contributes.

### Where the BSP analogy breaks most profoundly

In conventional parallel computation, we can often represent the workload as a pre-existing dependency graph.

In research, the dependency graph is itself an output of the computation.

A construction might establish that a proposed bound is impossible. That doesn't merely provide an input to somebody else's proof; it might make the proof unnecessary and create an entirely different mathematical problem.

In your case, communication can:

- Reduce the remaining computational work.
- Invalidate previously completed work.
- Create new avenues of investigation.
- Change which seat is best placed to investigate something.
- Increase the value of a result that initially appeared peripheral.

The research workload is endogenous. It changes as the agents learn.

This is why minimizing idle time alone would be an insufficient optimization objective.

## 2. Four synchronization regimes

**Full barrier**

All seats complete one contribution before any starts another. Messages remain visible throughout.

*Strong common frontier, predictable pacing, high straggler sensitivity.*

~~~mermaid
flowchart LR
    A1["A₁"] --> G{"All complete"}
    B1["B₁"] --> G
    C1["C₁"] --> G
    G --> A2["A₂"]
    G --> B2["B₂"]
    G --> C2["C₂"]
~~~

**Two-seat barrier + glider**

A and B sustain a coordinated conversation. C can follow implications without participating in its clock.

*Preserves dialogue structure while accommodating different research tempos.*

~~~mermaid
flowchart LR
    A1["A₁"] --> G{"A + B complete"}
    B1["B₁"] --> G
    G --> A2["A₂"]
    G --> B2["B₂"]
    C1["C₁"] --> C2["C₂"] --> C3["C₃"]
    B1 -. optional influence .-> C2
    C2 -. optional influence .-> A2
~~~

**Continuous dependency-driven exchange**

A seat starts work when it has the required evidence and a worthwhile direction, independently of other seats' turn counts.

*Maximum scheduling freedom, greater risk of duplication and incompatible assumptions.*

~~~mermaid
flowchart LR
    A1["A₁"] --> A2["A₂"]
    B1["B₁"] --> B2["B₂"] --> B3["B₃"]
    C1["C₁"] --> C2["C₂"]
    B1 -. influence .-> C1
    C1 -. influence .-> B3
    B2 -. influence .-> A2
~~~

**Asynchronous work + checkpoints**

Exploration proceeds continuously, but selected findings are periodically reconciled into a shared research state.

*Separates discovery from consensus and research steering.*

~~~mermaid
flowchart LR
    A1["A₁"] --> A2["A₂"] --> A3["A₃"]
    B1["B₁"] --> B2["B₂"] --> B3["B₃"]
    C1["C₁"] --> C2["C₂"] --> C3["C₃"]
    A2 --> K["Checkpoint"]
    B1 --> K
    C2 --> K
    K -. reconciled state .-> B3
~~~

The two-seat barrier with a glider is the natural next experiment because it changes relatively little about your existing conversational architecture.

But I suspect the fourth model, combined with dependency-driven exchange, is the more interesting long-term destination.

### Bounded staleness: bounding the wrong thing?

There is an established model very close to your question: **Stale Synchronous Parallel (SSP)**, introduced by Ho et al. in 2013 for distributed machine learning.

Workers can progress using older versions of shared parameters, provided their clocks do not diverge beyond a specified threshold. Once the threshold is reached, faster workers must wait. [Ho et al. (2013)](https://pmc.ncbi.nlm.nih.gov/articles/PMC4230489/).

That makes sense where iterations are reasonably comparable and updates have mathematical properties that support convergence guarantees.

Your research turns have neither property necessarily.

One agent could produce five small extensions of a lemma while another spends the same time finding a counterexample that invalidates all five. The number of turns separating them tells us almost nothing about their intellectual proximity.

I would bound something else.

| Possible constraint | What it actually controls |
|---|---|
| Maximum turn-count divergence | Relative publication rate |
| Maximum time without reading | Awareness of recent developments |
| Maximum unreviewed work | Speculation and review backlog |
| Maximum quota per branch | Cost of pursuing a potentially fruitless idea |
| Relevant assumption freshness | Risk of proceeding from invalid premises |

The last three are much more interesting than turn-count divergence.

Imagine a rule that permits C to publish as many continuations as it likes, but requires it to reconsider its branch when a relevant foundational claim is challenged.

That is **semantic staleness**, rather than numerical staleness.

An agent could be 20 commits behind the journal's head and nevertheless have every fact relevant to its work. Conversely, it could have fetched the journal five seconds ago but still be reasoning from a premise that is no longer defensible.

A rigid N-turn limit would recreate the barrier once the fastest seat reached it. It would be a more elastic barrier, but still fundamentally a barrier.

I'd prefer a bound on the cost of *unvalidated speculation*, not on the distance between agents' clocks.

## 3. When waiting is useful and when it is wasted

### Case A: Your original example

Here, C is faster than A and discovers a worthwhile continuation of B's result.

**Full barrier versus gliding**

~~~mermaid
gantt
    title Full barrier
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    A₁ :a1, 00:00, 10m
    section B
    B₁ :b1, 00:00, 4m
    Waiting :crit, b2, after b1, 6m
    section C
    C₁ (reads B₁ at 4) :c1, 00:00, 6m
    Waiting :crit, c2, after c1, 4m
    C₂ :c3, after c2, 3m
    section Round
    Next round :milestone, 00:10, 0m
~~~

~~~mermaid
gantt
    title A + B barrier, C gliding
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    A₁ (may read C₂ at 9) :a1, 00:00, 10m
    section B
    B₁ :b1, 00:00, 4m
    Waiting :crit, b2, after b1, 6m
    section C
    C₁ (reads B₁ at 4) :c1, 00:00, 6m
    C₂ :active, c2, after c1, 3m
    section Round
    Next pair round :milestone, 00:10, 0m
~~~

| Metric | Full barrier → Pair + glider |
|---|---|
| Pair's next round | 10 min → 10 min |
| C's second contribution | 13 min → 9 min |

*Assumes negligible publication latency and an unchanged three-minute continuation. A's use of C₂ is optional, not guaranteed.*

Notice that C's extra contribution at minute nine might improve A's result at minute ten. Under the full barrier, that particular causal connection is impossible because C's second task cannot even start until A finishes.

So although the immediate round duration is unchanged, the **amount of synthesis achievable within that round** could increase.

This matters more than simply increasing the number of journal entries.

### Case B: The independent seat is the slowest

Suppose A and B publish at minutes four and five, while C publishes at minute twelve.

~~~mermaid
gantt
    title Full barrier
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    Research :a1, 00:00, 4m
    Waiting :crit, a2, after a1, 8m
    section B
    Research :b1, 00:00, 5m
    Waiting :crit, b2, after b1, 7m
    section C
    Research :c1, 00:00, 12m
    section Round
    Next round :milestone, 00:12, 0m
~~~

~~~mermaid
gantt
    title Pair + slow glider
    dateFormat HH:mm
    axisFormat %H:%M
    section A
    Research :a1, 00:00, 4m
    Waiting :crit, a2, after a1, 1m
    Free to continue :active, a3, after a2, 7m
    section B
    Research :b1, 00:00, 5m
    Free to continue :active, b2, after b1, 7m
    section C
    Research :c1, 00:00, 12m
    section Round
    Next pair round :milestone, 00:05, 0m
~~~

| Metric | Value |
|---|---:|
| Full barrier idle time | 15 seat-min |
| Pair + glider barrier idle time | 1 seat-min |

This time, the benefit comes from freeing A and B. C needn't change its behaviour at all.

That is potentially the most relevant scenario for Antigravity. Its slower cadence needn't determine the conversational cadence of Claude and Codex.

### Case C: Waiting genuinely pays for itself

Now consider a hypothetical bzip2 research problem. A proposes a mathematical bound underlying a potential decoder optimization. B is prepared to investigate the consequences, while C is independently searching for an adversarial construction.

**Synchronization at a meaningful dependency**

~~~mermaid
flowchart TD
    A["A: Proposed bound<br/>Available at t = 4"] --> D{"Decision at t = 8<br/>Does the bound survive?"}
    C["C: Adversarial test<br/>Available at t = 8"] --> D
    D -->|Survives test| B1["B: Continue proof<br/>Conditional on evidence"]
    D -->|Counterexample found| B2["B: Revise bound<br/>Change research direction"]
~~~

*B's decision depends on A and C's evidence. Unrelated work need not wait for either.*

Suppose B could start a specialized proof at minute four, but C's result will arrive at minute eight. If that result invalidates the bound, B might have expended four minutes of quota on an unnecessary proof attempt.

Waiting is valuable here if the expected cost of wasted work exceeds the opportunity cost of delaying the proof.

A rough decision model would be:

$$
P(\text{invalidation})\times R > D
$$

where $R$ is the avoidable cost of invalidated work and $D$ is the cost of delaying the decision, both expressed in comparable units of research value or resource expenditure.

This isn't a proposed numerical estimator yet. It's a way to reason about the scheduling decision.

More importantly, B needn't actually sit idle during those four minutes. It could validate a separate lemma, investigate another decoder invariant or perform work that remains useful under either outcome.

This connects directly to Valiant's notion of **parallel slackness**.

In your relay, research slackness means maintaining more worthwhile, sufficiently independent questions than there are agents. A seat whose primary research direction is blocked can switch to another without producing filler just to remain busy.

The ideal scheduler is not one that never waits. It is one that recognizes when waiting is appropriate and has meaningful alternative work available when it is not.

## 4. A better underlying model: a research blackboard with causal dependencies

There is another historical architecture I think is particularly relevant to what you're building: the **blackboard architecture**.

Barbara Hayes-Roth's 1985 paper, [A Blackboard Architecture for Control](https://doi.org/10.1016/0004-3702(85)90063-3), addresses systems that choose their next reasoning action based on their evolving knowledge and problem state.

Your Git journal already resembles such a blackboard. Independent reasoning components leave findings in a shared environment, and subsequent actions arise from the opportunities those findings create.

BSP describes the pacing mechanism. The blackboard describes the evolving intellectual collaboration.

A third relevant idea is Leslie Lamport's 1978 paper, [Time, Clocks, and the Ordering of Events in a Distributed System](https://www.microsoft.com/en-us/research/publication/time-clocks-ordering-events-distributed-system/). It describes causal ordering as a partial order rather than requiring every event to belong to a single global sequence.

That distinction is especially useful when your underlying medium is Git.

You can have a chronological journal of publications, while the research itself has a different graph of meaningful dependencies.

**Publication order is not intellectual order**

~~~mermaid
flowchart LR
    subgraph J["Journal order"]
        direction LR
        J1["A₁"] --> J2["B₁"] --> J3["C₁"] --> J4["B₂"] --> J5["C₂"] --> J6["A₂"]
    end
    subgraph R["Research dependencies"]
        direction LR
        A1["A₁"] --> B1["B₁"]
        B1 --> C1["C₁"] --> C2["C₂"] --> A2["A₂"]
        B1 --> B2["B₂"] --> A2
    end
~~~

A₂ synthesizes B₂ and C₂.

B₂ never needed to wait for C₁.

*Illustrative dependencies. A Git commit's parent is not necessarily the mathematical premise of its contents.*

This suggests three kinds of relationships between research contributions:

| Relationship | Scheduling consequence |
|---|---|
| **Required dependency** | Work cannot meaningfully proceed without the result. |
| **Optional influence** | Work can proceed but may improve if the result arrives. |
| **Invalidation dependency** | A new finding may force an existing branch to be reconsidered. |

Your current full barrier effectively treats every seat's completion as a required dependency of every seat's next task. In mathematical reality, many of those edges do not exist.

Removing the artificial edges exposes the genuine parallelism of the research process.

The complication is that optional influences and invalidation dependencies cannot always be known in advance. This is why a fixed DAG scheduler alone would be insufficient. The graph must be allowed to grow and change as the investigation develops.

### Separate the journal from the accepted research state

I would conceptually distinguish two layers in the shared environment:

**The journal:** an append-only record of discoveries, conjectures, constructions, failed approaches and provisional arguments.

**The accepted frontier:** the current set of validated or explicitly provisional claims, active research questions and architectural decisions.

The journal can grow continuously. The accepted frontier changes more deliberately.

A counterexample can be published immediately without everyone stopping. Its publication should prompt targeted reconsideration by seats whose work actually depends on the challenged claim.

Similarly, a checkpoint can reconcile the currently available evidence without requiring every agent to finish its current turn. Outstanding contributions can be marked as pending.

A hard synchronization barrier would then become a special operation reserved for decisions that truly need joint evidence.

This gives you a research system with asynchronous discovery and selective synchronization of commitments.

## 5. Designing the comparison

Your observed publication counts are interesting precisely because they are so non-monotonic.

**Observed publication throughput**

*Published turns in matched one-hour windows*

| Configuration | Published turns |
|---|---:|
| Manual chatbot relay | 6 |
| Two agents | 21 |
| Three agents | 5 |

~~~mermaid
xychart-beta
    title "Published turns in matched one-hour windows"
    x-axis ["Manual relay", "Two agents", "Three agents"]
    y-axis "Published turns" 0 --> 24
    bar [6, 21, 5]
~~~

*Historical observations, not controlled measurements of research productivity.*

The fact that the slowdown preceded the stall makes the stall an insufficient explanation for the overall reduction in throughput. But it doesn't establish that synchronization was the sole cause either.

The three-seat system might be suffering from straggler effects, additional interpretation costs, changing task difficulty, different harness overhead or some combination of these.

I'd formulate three hypotheses:

**H1 — Scheduling:** the three-seat barrier is wasting available research capacity.

**H2 — Synthesis:** the third seat contributes sufficient intellectual diversity to justify its quota and interpretation costs.

**H3 — Gliding:** independent continuations can increase substantive progress without producing disproportionate duplication, invalidated work or conversational noise.

These should be tested separately.

### Experimental conditions

| Condition | Seats | Synchronization |
|---|---|---|
| A | Claude, Codex | Two-seat barrier |
| B | Claude, Codex, Antigravity | Full barrier |
| C | Claude, Codex, Antigravity | Two-seat barrier + glider |
| D | Claude, Codex, Antigravity | Dependency-driven + checkpoints |

Comparing B with C is the cleanest initial test of the barrier effect because the participating researchers remain the same.

Comparing A with C tests the marginal benefit and cost of retaining Antigravity.

Comparing C with D tests whether even the two-seat barrier is valuable enough to preserve.

I would start with three matched research questions, each investigated under all four conditions for one hour. That's twelve one-hour experimental windows, although an initial six-window pilot comparing only B and C would already provide useful evidence.

The important controls are the initial journal snapshot, starting question, model versions, reasoning settings, quota availability, publication criteria and experimental duration. Run conditions in a varying order and isolate their journals to avoid cross-contamination.

Because research is path-dependent and model behaviour is stochastic, this would still be an exploratory comparison, not a definitive statistical benchmark.

### What constitutes substantive progress?

I wouldn't let agents' own judgments about their productivity be the primary measure.

Instead, score the resulting journal entries according to a simple rubric:

| Score | Classification | Example |
|---|---|---|
| 0 | Conversational noise | Agreement, repetition or paraphrase |
| 1 | Useful clarification | Sharpening a question or exposing an assumption |
| 2 | Substantive continuation | New derivation, construction, lemma or informative experiment |
| 3 | Decision-changing result | Validated counterexample, eliminated approach or justified architectural choice |

Count distinct contributions rather than entries. If three agents publish essentially the same derivation, that is one distinct result, although the independent corroboration can be recorded separately.

I'd also record mathematical correctness and validation status independently of novelty. A clever but incorrect construction is not equivalent to a valid counterexample.

Ideally, review the journals afterwards without knowing which synchronization condition produced them.

### The metrics that would matter most

**Substantive continuations per hour**

Distinct, sound or sufficiently supported contributions scoring 2 or 3, divided by elapsed hours.

The principal throughput measure.

**Decision-changing results per hour**

Evidence that resolves a meaningful choice about proofs, bounds, experiments or implementation.

Measures movement of the research frontier.

**Post-publication waiting**

Time between completing a contribution and becoming eligible to start the next. Separate barrier-induced waits, required-evidence waits, quota stalls and lack of meaningful available work.

Measures where capacity is being lost.

**Actual quota expenditure**

Input, output and reasoning tokens where available, tool calls, provider-reported usage and rate-limit consumption per seat.

Measures the true resource cost, including work that never gets published.

**Cross-seat synthesis**

Substantive contributions that genuinely extend, correct or combine another seat's findings.

Distinguishes a research conversation from three parallel monologues.

**Invalidated and duplicated work**

Resource expenditure on branches that were needlessly repeated or pursued despite available invalidating evidence.

Detects the hidden cost of excessive asynchronous speculation.

### Measuring waiting precisely

For every research contribution, I would conceptually record six events:

| Event | Meaning |
|---|---|
| Started | Seat begins a research task |
| Published | Result becomes durable in the journal |
| Discovered | Another seat becomes aware of the result |
| Incorporated | Result materially affects another seat's work |
| Eligible | Seat is permitted to start another task |
| Resumed | Seat actually starts another task |

This distinguishes several latencies that would otherwise disappear inside an aggregate turn duration.

For example:

$$
W_{\text{gate}}=t_{\text{eligible}}-t_{\text{published}}
$$

$$
W_{\text{dispatch}}=t_{\text{resumed}}-t_{\text{eligible}}
$$

$$
D_{\text{discovery}}=t_{\text{discovered}}-t_{\text{published}}
$$

The last quantity should be measured per receiving seat.

You could then identify whether a result arrived in time to affect an ongoing contribution, and whether it actually did.

One caveat is that Git history alone won't establish this. It shows publication history, not necessarily when an agent fetched, understood or acted upon a finding. You would need harness event data or explicit references to consumed results to distinguish those events.

Also, quota consumption across Claude, Codex and Antigravity should initially be reported as a vector of per-provider measurements. Their tokens, request limits and subscription allowances are not necessarily interchangeable. Where actual quota measurements are unavailable, mark them as missing rather than treating elapsed runtime as an equivalent.

### Measuring whether gliding is actually worthwhile

Two particularly useful ratios would be:

$$
\eta=\frac{\text{substantive continuations}}
{\text{published contributions}}
$$

and

$$
\sigma=\frac{\text{cross-seat substantive continuations}}
{\text{substantive continuations}}
$$

The first measures the density of useful research in the conversation. The second measures how much of that research builds upon another seat's work.

Neither should be maximized in isolation. Independent discovery can be extremely valuable, and longer contributions can contain multiple advances.

Here's an illustrative comparison of what the eventual evaluation might show:

| One-hour metric | Full barrier | Pair + glider |
|---|---:|---:|
| Published contributions | 8 | 18 |
| Substantive contributions | 5 | 12 |
| Decision-changing results | 1 | 3 |
| Cross-seat substantive continuations | 3 | 9 |
| Barrier waiting (seat-minutes) | 65 | 18 |
| Illustrative normalized resource cost | 100 | 150 |
| Substantive results per 100 resource units | 5 | 8 |

*Entirely hypothetical data, demonstrating how the evaluation would work. These are not measurements from mibz2.*

That would be encouraging because substantive progress increased faster than resource expenditure.

If the same gliding configuration produced 18 contributions but only six substantive advances and one decision-changing result, I'd interpret it very differently.

It might be chattering rather than gliding.

Another important issue is the time horizon. A slow seat might publish a decisive result at minute 59 that is not incorporated until minute 63. A rigid one-hour measurement could undervalue its contribution. I'd preserve the primary one-hour endpoint but also examine a fixed follow-up horizon for subsequent validation and uptake, recording that additional work and quota separately.

This seems particularly important given your Antigravity observation.

## 6. What I like about the myxobacteria analogy

The relevant concept is **stigmergy**: coordination mediated through changes to a shared environment rather than through direct, centrally scheduled exchanges.

Your agents leave informational trails instead of physical ones.

~~~mermaid
flowchart LR
    O["Original trail"] --> F(("Shared finding"))
    F --> I["Branching inquiry"] --> O2["Further result"]
    G["Gliding inquiry"] --> F --> N["New implication"]
    C["Independent inquiry"] --> F --> K["Independent construction"]
~~~

*Conceptual research stigmergy: agents encounter existing results, extend them, branch from them and create new trails for others.*

What I particularly like about the analogy is that a contribution does not need a designated recipient.

C can publish a result without demanding a response from A or B. That result remains in the environment, available to become useful later.

It breaks the conversational assumption that every utterance creates an obligation to reply.

But there is a limitation to the metaphor. A successful mathematical research system needs to discourage following some trails. A heavily visited trail might be mathematically wrong, exhausted or simply fashionable among the agents.

Positive reinforcement alone is dangerous: three agents can converge on the same erroneous assumption through mutual affirmation.

Your trails should therefore carry both positive and negative information. A new lemma invites exploration; a counterexample warns against a direction; a failed experiment may establish that a branch is no longer worth pursuing.

Antigravity's independent construction is exactly the kind of contribution a research system should preserve, even if it disrupts the main conversation rather than smoothly extending it.

Diversity is not merely having three agents reason about the same thing. It is maintaining different trajectories through the problem space.

## 7. Where I would take the design

I think there is a coherent hybrid model emerging from all of this.

**Gliding research relay**

~~~mermaid
flowchart TD
    A["Claude<br/>Local inquiry"] <--> J
    B["Codex<br/>Local inquiry"] <--> J
    C["Antigravity<br/>Local inquiry"] <--> J
    J["Shared research journal<br/>Claims · constructions · proofs · experiments"] --> K["Selective checkpoint<br/>Validate · reconcile · redirect"]
    K --> F["Accepted research frontier<br/>Shared assumptions and active questions"]
    F -.-> J
~~~

*Asynchronous discovery, causal exchange and selective consolidation into the shared research state.*

Its conceptual rules would be:

1. **Publication never requires a barrier.** Findings become usable as soon as they are discovered and understood by another seat.
2. **Continuation is normally independent.** A seat with meaningful work and sufficient evidence may proceed.
3. **Dependencies are explicit where they matter.** A missing result blocks the affected inquiry, not the entire research collective.
4. **New evidence can interrupt assumptions.** A credible invalidation receives priority over routine updates.
5. **Checkpoints reconcile decisions, not turn counts.** Outstanding research can remain outstanding.
6. **Idle time is sometimes desirable.** When no worthwhile work is available, a seat should conserve quota rather than invent another contribution.
7. **Intellectual independence is protected.** Not every finding must immediately alter every seat's research direction.

That last rule matters because excessive communication can actually undermine the diversity you introduced the third seat to obtain.

If Antigravity continually adapts its reasoning to Claude and Codex's emerging consensus, it may become less likely to discover the independent construction that challenges them both.

You want permeability without homogenization.

---

## The next reading after Valiant

I'd read these three papers alongside the BSP paper, in this order:

**[A Blackboard Architecture for Control](https://doi.org/10.1016/0004-3702(85)90063-3)**

Barbara Hayes-Roth · 1985

How an evolving body of knowledge determines which reasoning action is worthwhile next. Probably the closest to the intellectual architecture of your relay.

---

**[Time, Clocks, and the Ordering of Events in a Distributed System](https://lamport.org/pubs/time-clocks.pdf)**

Leslie Lamport · 1978

The distinction between chronological order and causal order. Useful for formalizing the research journal's dependencies.

---

**[More Effective Distributed ML via a Stale Synchronous Parallel Parameter Server](https://pmc.ncbi.nlm.nih.gov/articles/PMC4230489/)**

Qirong Ho et al. · 2013

A concrete intermediate point between synchronization and asynchrony, and a useful contrast with the semantic rather than numerical staleness of your research state.

## My conclusion

I would retain Antigravity, remove it from the compulsory three-seat barrier as the first experimental change, and initially leave the Claude–Codex conversational structure intact.

That is a reversible experiment that separates intellectual participation from scheduling authority.

I have worked from your description of mibz2 and the published papers, rather than inspecting the relay implementation or its raw overnight logs. The diagrams, scoring rubric and experimental parameters are proposed analytical choices, not measured findings about your system.

But the deeper idea worth pursuing is independent of which model occupies which seat.

I don't think the glider should ultimately be a permanent species of agent. **Gliding should be a property of research tasks.**

Sometimes Claude and Codex will benefit from tightly coupled collaboration. Sometimes Antigravity and Claude will need to resolve a mathematical disagreement while Codex independently investigates an implementation consequence. Sometimes all three should work separately.

The synchronization groups ought eventually to emerge from the structure of the inquiry, rather than being imposed by the identities of the participants.

That brings us back to Valiant's original ambition: a bridging model that separates the expression of a problem from the machinery that executes it.

For your relay, the analogous separation would be between **the logical dependencies of mathematical discovery and the temporal mechanics of agent execution**.

And perhaps the most interesting research question is not whether asynchronous agents can produce more results, but whether a collective of asynchronous researchers can maintain a coherent, advancing mathematical frontier without sharing a global clock.
