# Adaptive rhizome: capability research

2 December 2026 — conversation response, preserved verbatim in prose. The original interactive illustrations are represented below as static Mermaid diagrams and a snapshot of the controls; the conceptual illustration is not an implemented algorithm.

I've been reading the five-part *Letting go* series against the current `CAPABILITIES.md`, and I think your own writing contains the conceptual resources to resolve this problem.

In particular, [Part V — The splendour of the short-term Idea](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/) explicitly warns against cheapening the plateau into a synonym for a ticket.

Yet that is approximately what the implementation has ended up doing.

We've made the **participants interchangeable, but the channels of research remain relatively rigid**. We dismantled the tree of command without sufficiently dismantling the tree of work.

## 1. A capability is not a recurring task

Your series already makes an important distinction between three timescales.

| Entity | Nature |
|---|---|
| Contribution | A finite act by a disposable participant |
| Claim | An answerable question with a falsifier |
| Research programme | An enduring deposit of inquiry |

I would add that a capability is neither a participant nor a claim. It is something the collective has become able to do.

An exact permutation operation, a reusable constructor, a new representation, a proof, an executable consumer — these are capabilities.

`CAPABILITIES.md` actually defines them quite well in these terms. But operationally, we still enter the research through broad, individually reserved claims. The philosophy of capability development has advanced further than the mechanics of admission.

That distinction is crucial. A research programme ought to be capable of supporting numerous concurrent acts of invention without itself being exclusively acquired.

## 2. Constructing multiplicity rather than declaring it

[Part I — From coordinator to custodian](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/) discusses Deleuze and Guattari's radicle: an apparent multiplicity that conceals an underlying unity.

I've now inspected the actual research claim definitions. They illustrate precisely this problem.

| Programme | Current exclusive mechanism |
|---|---|
| Decoder composition | `decoder-composition-research-harness` |
| Constructor golf | `permutation-constructor-golf` |
| Product discovery | `permutation-product-discovery` |
| Atlas valuation | `permutation-atlas-valuation` |

Product discovery even reserves the entirety of `frontier/atlas/products/` and `research/permutation-product-probes/`.

Why should someone investigating algebraic conjugacy exclude another participant investigating selective contraction? Their experiments need not share a single mutable file.

The underlying reservation is imposing a unity that doesn't exist in the computational problem.

The natural correction is to retain exclusive ownership of actual conflicting mutations, but allow the intellectual domain to be entered from numerous directions.

## 3. An adaptive rhizome

I agree with your instinct that the previous diagram shouldn't have a fixed number of branches. It was still too arborescent: each investigation descended from one programme and returned to it.

What we really want includes lateral connections, uneven concentrations of activity and changes in topology as discoveries emerge.

```mermaid
graph LR
    subgraph P[Exact products]
        P1(( )) --- P2(( ))
        P1 --- P3(( ))
        P2 --- P4(( ))
        P3 --- P4
    end
    subgraph C[Construction]
        C1(( )) --- C2(( ))
        C1 --- C3(( ))
        C2 --- C3
    end
    subgraph D[Paid composition]
        D1(( )) --- D2(( ))
        D1 --- D3(( ))
        D2 --- D3
        D2 --- D4(( ))
        D2 --- D5(( ))
        D3 --- D4
        D4 --- D5
        D5 --- D6(( ))
    end
    P4 --- C1
    P3 --- D1
    P4 --- D2
    C3 --- D2
    C3 --- D5
    P3 --- C3
    P1 -.- E1(( ))
    C2 -.- E2(( ))
    D4 -.- E3(( ))
    classDef product fill:#6489b7,stroke:#6489b7
    classDef construction fill:#b58a48,stroke:#b58a48
    classDef composition fill:#29966d,stroke:#29966d
    classDef emerging fill:none,stroke:#888,stroke-dasharray:3 3
    class P1,P2,P3,P4 product
    class C1,C2,C3 construction
    class D1,D2,D3,D4,D5,D6 composition
    class E1,E2,E3 emerging
```

Reusable connections

Investigation · Transfer of capability · Emerging opportunity

*Illustrative topology, not a prescribed organisation. Programme boundaries are permeable; investigations can form new connections and concentrations.*

A participant might enter through permutation mathematics and discover something that changes decoder composition directly, without having to progress through an obligatory hierarchy of discovery, construction, valuation and integration.

This is also consistent with [Part III — The shape of the work](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-3-the-shape-of-the-work/), particularly your analogy with travel-time geometry. A new computational capability can bring two previously distant problems much closer together.

## 4. According to what sense should it grow?

This is the most interesting part of your question. I would draw directly on [Part IV — The stigmergic turn](https://lmmx.github.io/mibz2/blog/2026-12-01-letting-go-4-the-stigmergic-turn/) and the distinction between pressure, readiness and ownership.

At present, your sensors are predominantly concerned with restoring missing functions: releasing software, replenishing the workstation, completing contributions.

What we haven't sufficiently developed is the collective's sensitivity to **research fertility**.

Not simply whether a question remains unanswered, but whether further independent intellectual expenditure is likely to produce something valuable.

| Local observation | Natural response |
|---|---|
| A new exact mathematical identity | Attract independent implementations and extensions |
| A cheap new representation | Attract investigations into its possible consumers |
| A promising but expensive constructor | Attract distinct cost-reduction approaches |
| Two complementary discoveries | Attract composition experiments |
| Repeated failures of one mechanism | Reduce attraction to that mechanism |
| Several participants already testing equivalent hypotheses | Reduce attraction to further duplication |
| A materially different hypothesis | Permit renewed exploration |
| Saturated computational resources | Constrain concurrent execution |

The number of participants working in a domain would be an *outcome* of these conditions, not a predetermined parameter.

And crucially, a large number of outstanding receipts should not automatically attract a large number of agents. That would reproduce precisely the administrative pathology we're currently repairing.

### Attraction and saturation

**Illustrative local research pressure**

Explore how attraction could diminish as credible opportunities become occupied.

| Control | Value |
|---|---:|
| Distinct credible research opportunities | 7 |
| Opportunities already being investigated | 4 |

Occupied · Unexplored

**Remaining research opportunities: 3**

Further independent investigation is potentially useful.

*Static snapshot of the interactive illustration. Its initial settings were seven opportunities and two occupied; the displayed snapshot uses the reader's adjusted setting of four occupied. Both sliders ranged from zero to twelve. Remaining opportunities were calculated as max(0, opportunities − occupied). At saturation, the original illustration displayed: “Additional equivalent investigation has little attraction. A genuinely new hypothesis could change this.”*

This is a conceptual illustration, not a proposed numerical scoring algorithm. Counting intellectual opportunities is itself difficult, and I'd resist turning it into another compulsory administrative exercise.

The participants should exercise judgement about novelty. The machinery should enforce actual conflicts, finite resources and evidenced duplication.

## 5. Where the plateau actually resides

Your fifth article makes the Batesonian distinction particularly well: a plateau is a sustained, non-escalating pattern of interaction, not an enduring storage location.

Applied here, the plateau would not be the constructor golf claim.

It would be the ongoing interaction between:

```mermaid
graph TD
    A[Discovery] --> B[Investigation]
    B --> C[Evidence]
    C --> D[Recombination]
    D --> A
    R["Local self-regulation<br/>Growth and relief"]
    R -.- A
    R -.- C
```

*Research intensity sustained through discovery, reuse and self-limiting feedback.*

Individual hypotheses terminate. Participants disappear. Some investigations fail. Yet the intensity of the inquiry persists without escalating into unlimited obligations.

That is considerably closer to the conception in your blog than a task that automatically reopens.

## 6. What I would actually implement

I would change the acquisition semantics rather than introduce another layer of research organisation.

- Broad research programmes become non-exclusive entry points.
- Participants independently articulate and atomically reserve a bounded investigation within or across those programmes.
- Experimental paths are isolated by investigation, rather than reserving entire research directories.
- Shared production mutations and canonical catalogue changes retain exclusive ownership.
- Existing receipts, active hypotheses and scoped failures inform selection, without requiring a new catalogue of compulsory subtasks.
- Existing budget, custody, validation and safety boundaries remain intact.

For decoder composition specifically, the current six-hour cumulative investigation budget would remain binding on that particular existing investigation. Parallelism should not become a means of resetting or evading it.

I'd also avoid preallocating concurrency quotas such as four mathematicians, three constructors and five decoder engineers. That would reinstall the fixed channels you dismantled in Part I.

The exact atomic acquisition changes and conflict semantics need implementation-level examination; I have verified the current claim definitions but have not changed the repository.

---

I think this may be the missing structural step in your transition towards capability research.

You have already decentralised the participants, introduced a shared environment, developed self-relieving regulatory mechanisms and enabled discontinuous intellectual contributions.

**Now you need to decentralise the formation of the research questions themselves.**

The swarm shouldn't merely choose from a finite set of reusable tasks. It should be able to construct new, bounded lines of inquiry wherever the existing body of knowledge makes them possible.

That is how sixteen participants might become genuinely useful without you having to invent sixteen things for them to do.
