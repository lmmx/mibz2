# Autonomous swarms: frontier and custody — 1 December 2026

> **Blog status: DRAFTING AUTHORISED — publication still reserved.** On 1 December 2026, after supplying the thematic and narrative material, the owner explicitly lifted the previous drafting restriction. Research, source verification and preparation of one coherent article draft outside the published site are authorised; publication, scheduling, cross-posting and release of the article still require separate explicit owner approval. This topic-specific restriction overrides ordinary standing blog publishing authority and applies equally to all associated source records. Integrating the journal or draft into the repository is not permission to publish. See the [editorial intent](2026-12-01-autonomous-swarm-editorial-intent.md), [narrative structure](2026-12-01-autonomous-swarm-narrative-structure.md) and the single draft claim for scope.

*Conversation recorded for potential blog material at the owner's request. Prose preserved verbatim; interactive diagrams represented as plain text.*

## Owner

V impressed with how effectively it’s produced autonomous swarms to:
a) dissolve their tasks from commands to work that is outlined by agents
b) explicitly use a ‘custodian’ [doing no work] rather than ‘coordinator’ [managerial] role as the only level above swarm workers

can you say more about how this works in the repo lmmx/mibz2? I think i got it mostly right here but i wanna base it on reality not my impression

## Response

Your impression is substantially correct, and the distinction between **custodianship and coordination** is not merely an emergent property of the agents' behaviour. It is explicitly formalised in the repository.

In fact, `mibz2` has undergone a fairly radical organisational change:

- **26 November 2026:** the coordinator-based organisation was retired, along with its role specifications, communication protocol and role inboxes.
- **28 November:** the swarm model developed in `asoc-autom` was incorporated into `mibz2`.
- **29–30 November:** the distinction between hierarchical agent creation and hierarchical agency was formalised, including how independent peers can operate across different agent harnesses.

The current [`CLAUDE.md`](https://github.com/lmmx/mibz2/blob/master/CLAUDE.md) explicitly states that there is no coordinator. The old organisation is preserved as history rather than operating alongside the new one.

## 1. From task delegation to autonomous work selection

Perhaps the most significant feature is that an ordinary swarm launches fresh agents with an identical two-word instruction:

**`take one`**

The launcher does not decide which agent should investigate which problem, partition the codebase into assignments or provide individual research briefs.

Instead, the agents independently interrogate a persistent, shared representation of the project's unfinished work: the [frontier](https://github.com/lmmx/mibz2/blob/master/frontier/README.md).

The frontier comprises several different kinds of durable state:

| Component | Function |
|---|---|
| `claims/` | Research questions, engineering opportunities and unresolved problems |
| `deltas/` | What has been discovered, changed or disproved |
| `surface.tsv` | A map of known opportunities for improving the decoder |
| `dead-ends.tsv` | Failed approaches, preventing repeated investigations |
| `flags/` | Objections and violations of invariants |
| `hold/*` | Atomic, expiring reservations of work |

Crucially, **the workers themselves produce and modify the frontier**. Discoveries generate new claims; changed evidence alters priorities; failed investigations eliminate avenues of research.

```text
                     Owner: swarm()
                            |
                        Custodian
                      Launch and retire
                            |
                   Identical instructions
             /          /         \          \
          Peer       Peer        Peer       Peer
         take one   take one    take one   take one
             ↕          ↕          ↕          ↕
                     Shared frontier
             Claims · Evidence · Holds · Priorities
                 Read and rewritten by the workers
```

Vertical lifecycle management, lateral intellectual organisation.

This is an instance of **stigmergic coordination**: agents coordinate indirectly by modifying their shared environment, rather than through instructions issued by a superior.

Your description of dissolving commands into work outlined by agents is therefore quite accurate. I would go slightly further: the swarm is capable of generating its own research agenda within the owner's stated objectives and constraints.

## 2. The custodian is deliberately prevented from becoming a manager

The [custody specification in SWARM.md](https://github.com/lmmx/mibz2/blob/master/frontier/SWARM.md#custody-the-launcher-standing-owner-authorisation) is unusually emphatic about this.

> **Custody and held work are mutually exclusive.**

| Coordinator (retired) | Custodian (current) |
|---|---|
| Formulates individual assignments | Launches identical independent peers |
| Directs investigations | Does not direct reasoning |
| Receives and synthesises results | Leaves synthesis to workers |
| Routes reviews | Workers independently acquire reviews |
| Can hold substantive work | Forbidden from holding work during custody |
| Maintains intellectual continuity | Maintains session lifecycle continuity |

The custodian cannot even decide to do some research in its spare time while waiting for workers.

Its responsibilities are restricted to launching peers, observing their lifecycles, checking that their work has been preserved, ensuring their reservations have been released or transferred, safely retiring them and recording operational incidents.

This isn't just a theoretical distinction. [PR #1455](https://github.com/lmmx/mibz2/pull/1455) specifically introduced the prohibition on persistent custodians holding work, after a custodian had retained an exclusive reservation.

[PR #1459](https://github.com/lmmx/mibz2/pull/1459) then records the actual handoff of that custodian's research to the frontier.

The custodian was required to relinquish its own work so another independent participant could acquire it.

**The hierarchy of instantiation is not a hierarchy of agency.** That distinction is explicitly articulated in the repository's cross-harness rules.

## 3. Management has been replaced by distributed primitives

The particularly interesting thing from a software architecture perspective is that the project hasn't simply removed its manager and hoped for the best. It has decomposed managerial functions into mechanisms that don't require a manager.

- Task allocation → Atomic acquisition of claims
- Strategic prioritisation → Shared, revisable priorities
- Institutional memory → Persistent evidence and deltas
- Quality assurance → Frozen acceptance tests and exact-head merge gates
- Conflict resolution → Exclusive ownership and scoped flags
- Research direction → Exploration and synthesis claims
- Resource management → Admission limits and feedback controllers

I checked the implementation in [`frontier.py`](https://github.com/lmmx/mibz2/blob/master/frontier/tools/frontier.py), not just the Markdown instructions.

Work acquisition uses Git references and compare-and-swap semantics. In particular, `write_lease()` atomically advances both a claim's `hold/<id>` reference and a shared admission reference.

This means that two agents attempting to acquire conflicting work cannot both successfully acquire it through the prescribed mechanism, even if they are acting on the same initial snapshot.

Each reservation is also tied to a particular checkout identity, rather than merely a model or agent name.

The mechanism is effectively a distributed transaction protocol for autonomous research work.

## 4. The swarm doesn't merely execute work; it reproduces its own work

A worker's lifecycle looks approximately like this:

- Sense — Read the current frontier and evidence
- Select — Choose valuable work within its capabilities
- Acquire — Obtain an atomic reservation
- Investigate — Work against a frozen stop test
- Externalise — Publish evidence, discoveries and new claims
- Integrate — Merge or durably hand off
- Depart — Release ownership and end the session

The next worker starts with fresh context and encounters the world as modified by its predecessors.

There is also an explicit provision for approximately one in five sessions to explore or synthesise rather than simply pursue the highest-priority implementation claim. That ratio is a heuristic, not an experimentally established optimum.

This guards against the swarm becoming an ordinary ticket-processing system: it can discover that its existing understanding of the problem is inadequate, not merely complete the work already identified.

The repository's own terminology is particularly apt here:

> Leave a mark, not a message.

## 5. The swarm is developing mechanisms of self-regulation

The recent `flux` and `pulse` mechanisms extend this architecture beyond task selection into population regulation.

- **Swarm:** a finite wave of fresh independent agents, currently targeting up to 40 per harness.
- **Flux:** incremental recruitment of new agents, with admission rates responsive to useful output, duplicated work and integration congestion.
- **Pulse:** synchronised generations of agents, with successive generations dependent on prior departures and returned workstation evidence.

The important point is that these mechanisms regulate **when and how much agency is introduced into the system**, not what individual agents should think or do.

Even infrastructure failures can become high-priority claims that attract workers capable of repairing them, rather than requiring a coordinator to appoint someone to fix the system.

This is a further decentralisation of the managerial function.

## 6. What I would qualify in your original observation

There are three meaningful qualifications.

**The custodian does work**, but not substantive project work. It performs lifecycle housekeeping and limited operational evidence publication. Your distinction is correct if by work you mean the research and engineering conducted by swarm participants.

**The swarm is not entirely without central control.** The owner still defines the research objective, expenditure limits, reserved authority and fundamental invariants. There is decentralised agency within a centrally authorised constitutional framework.

**The effectiveness of the architecture is not yet conclusively established.** The repository contains real operational failures, including [duplicated work and ownership overlap](https://github.com/lmmx/mibz2/pull/1420), as well as [unnecessarily coupled swarm lifecycles](https://github.com/lmmx/mibz2/pull/1902). The mechanical protections are also partly dependent on agents following the protocol. I verified the current instructions, selected implementation functions and historical PRs, rather than running the swarm or measuring its comparative throughput.

The [original rhizomatic redesign journal](https://github.com/lmmx/mibz2/tree/master/docs/journal/2026-11-26-rhizome) is particularly worth revisiting. It explicitly identifies the old coordinator's translation of work into prompts as a source of errors, and distinguishes that managerial activity from the verification mechanisms that were worth retaining.

## How I would articulate what you've achieved

Keeping your original formulation and tone:

> V impressed with how effectively it’s produced autonomous swarms which:
>
> a) dissolve task-specific commands into a shared, continuously rewritten frontier of work, with agents themselves identifying, formulating, prioritising and acquiring the work;
>
> b) explicitly substitute a custodian for a coordinator, retaining a hierarchy of session instantiation and lifecycle management without a hierarchy of intellectual agency;
>
> c) replace managerial intervention with distributed mechanisms for ownership, evidence preservation, verification and increasingly self-regulation.
>
> The agents aren't autonomous merely in how they execute a task, but in how they determine what constitutes worthwhile work in the first place.

I think that last distinction is the most consequential one. Most agent orchestration systems offer autonomy at the level of **execution**. What `mibz2` is experimenting with is autonomy at the level of **problem formation**, too.

## Owner

can you record this verbatim in the journal, i think this would make good material for a blog
