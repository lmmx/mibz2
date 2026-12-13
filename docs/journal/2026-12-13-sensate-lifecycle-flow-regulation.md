# Sensate lifecycle flow regulation

13 December 2026 — response to the owner's question about whether admission obstruction was being signalled and how to resolve it structurally, recorded at the owner's request. The response is preserved verbatim in prose, with interactive figures and controls transcribed into static Markdown. This is a proposed architectural direction, not enacted policy or authorisation to change the enforcement machinery.

---

I've committed the previous response to master: [The accumulated cost of admission obstruction](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-13-admission-obstruction-audit.md), commit [`cc8e02e`](https://github.com/lmmx/mibz2/commit/cc8e02eb1ba542f180a581d89610d56ddd3ea977). The prose is preserved verbatim, with the interactive figures converted into static Markdown.

And I agree with the distinction you're drawing. Rather than continually correcting individual manifestations of congestion, we should examine the regulation of flow itself.

The question is not merely whether the swarm can detect an obstruction. It is whether **the detection of an obstruction changes the dynamics of the swarm in a way that removes it**.

## 1. Yes, the swarm was already signalling this

There are several distinct mechanisms in mibz2, and they were detecting different aspects of the problem.

| Existing mechanism | What it was communicating |
|---|---|
| **CODE RED** | Integration and acquisition obstructions requiring first-priority recovery. |
| **Incidents** | Concrete failures of the regulatory machinery. |
| **Flags** | Evidence-backed recommendations to focus, narrow, merge or reconsider work. |
| **Workstation pressure** | Starvation of the physical validation queue despite useful research awaiting execution. |
| **Convergence pressure** | Mature investigations accumulating unresolved dependencies or being repeatedly passed over. |
| **Sensate flow regulation** | Congestion, contested work and insufficient completion relative to recruitment. |

These mechanisms were not wholly blind.

For instance, the [6 December continuation diagnostics record](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-06-continuation-cas-push-diagnostics-defer.md) contains both an incident reference and an explicit flag:

> a finished, green fix is waiting only on admission capacity, so admit it at the next free slot rather than a fresh idea.

The [8 December consolidation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-08-admit-slot-shared-capacity-merge.md) also carries a flag explicitly identifying the shared admission-capacity accounting defect.

And on 2 December, the swarm recorded an especially remarkable condition: [all twelve admission places were occupied, but zero claims were independently takeable](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-research-supply-1940-deferral.md).

Eight were held. Four were obstructed by a single parked reservation.

So the nominal fullness of the frontier bore very little relationship to the availability of productive work.

**The failure was not simply one of communication. It was a failure to translate communicated conditions into effective regulatory behaviour.**

CODE RED can correctly identify a blocked integration, but if its remedy must pass through the very admission mechanism causing the blockage, the alarm cannot necessarily bring about relief.

## 2. We already have the conceptual foundation for the solution

I've reread the original [sensate backpressure](https://github.com/lmmx/mibz2/blob/master/frontier/sensate-backpressure.md) specification and the [sensate flow regulation claim](https://github.com/lmmx/mibz2/blob/master/frontier/claims/sensate-flow-regulation.toml).

The latter contains a remarkably pertinent sentence:

> Reduced recruitment is not a sufficient resolution of congestion.

It specifically requires that each remediable restraining signal be coupled to a constructive response derived from the same evidence.

This is precisely the direction we need. I wouldn't introduce an entirely new regulatory system. I would develop the existing conception of sensate flow beyond its current emphasis on recruitment.

The present `flow_decide()` implementation regulates the arrival of new participants through bounded recruitment rates, integration congestion, observed dispositions and recovery supply.

However, there are really **three different flows**.

**Flow I — Participants**

Recruitment → Acquisition → Contribution → Departure

**Flow II — Investigations**

Idea → Implementation → Validation → Disposition

**Flow III — Scientific value**

Discovery → Evidence → Composed decoder improvement → Release

These flows are coupled, but they are not equivalent.

A participant departing does not necessarily complete an investigation. Completing an investigation does not necessarily improve the decoder. A successful mathematical result does not necessarily transfer physically.

We have developed substantial machinery around the first flow, but the admission pathology exposes a weakness in the regulation of the second. That weakness is ultimately constraining the third.

## 3. A structural solution: conservation of obligations

I would make the **obligation**, rather than the claim card, the principal unit of work-flow regulation.

Currently, a single investigation can generate multiple administrative objects: an implementation claim, a review continuation, a queue claim, a readback obligation and an adoption claim.

These are often representations of successive stages of the same undertaking.

**Current fragmented lifecycle**

```text
Implementation
      ↓ Gate
Review
      ↓ Gate
Physical validation
      ↓ Gate
Readback
      ↓ Gate
Production transfer
```

Administrative boundaries can require separate acquisition and admission, even where no new scientific question has been introduced.

**Proposed conserved lifecycle**

```text
┌─ One bounded investigation ─┐
│ Implementation              │
│       ↓                     │
│ Review                      │
│       ↓                     │
│ Physical validation         │
│       ↓                     │
│ Readback                    │
│       ↓                     │
│ Disposition                 │
└─────────────────────────────┘
```

Separate verification and ownership transitions remain, but they do not consume fresh research-admission capacity merely because the investigation advances.

This does not mean every conceivable successor experiment automatically inherits unlimited authority. A materially new scientific question, expanded scope or additional expenditure must still be justified and admitted appropriately.

What should be conserved is the identity and remaining authorised budget of the bounded investigation.

There is already a basis for this in the cooperative experimental lifecycle's investigation identity. We should generalise its significance rather than invent a competing identity system.

## 4. An actual flow law

Consider the number of genuinely outstanding, admitted obligations, \(W\).

Over a given interval:

\[
W_{t+1}=W_t+A_t-D_t
\]

Where:

- \(A_t\) is the number of genuinely new obligations admitted.
- \(D_t\) is the number of obligations legitimately dispositioned.

Advancing an existing investigation from implementation to measurement should ordinarily change neither quantity.

A successful validation, a justified STOP, or a properly authorised terminal disposition can reduce the outstanding work. A handoff, new PR or change of claim status does not necessarily do so.

The key regulatory requirement is therefore:

\[
\text{Congestion rises}
\quad\Longrightarrow\quad
\begin{cases}
\text{Restrict new obligations}\\
\text{Facilitate existing dispositions}
\end{cases}
\]

At present, we sometimes restrict both.

**Illustrative admission model**

Explore the difference between the present cap and a lifecycle-conserving cap. This is a conceptual model, not a simulation of measured mibz2 throughput.

The interactive example defaults to an admission ceiling of 15 and 15 outstanding obligations (15 of 15 places occupied). Its conditional behaviour is transcribed below.

| | Current cap, below ceiling | Current cap, saturated | Proposed, below ceiling | Proposed, saturated |
|---|---|---|---|---|
| New research | Eligible | Blocked | Eligible | Blocked |
| Existing reviewed experiment requiring admission | Eligible | Blocked | Eligible* | Eligible* |
| Existing readback | Eligible* | Eligible* | Eligible* | Eligible* |

\* Subject to actual ownership, capability, independent verification, budget and resource availability.

That establishes a much stronger property than simply reserving two or three extra queue slots. It removes the unnecessary coupling between the progress of an existing obligation and the creation of new ones.

## 5. Pressure must propagate backwards through dependencies

There is another important structural issue.

Imagine a completed decoder prototype waiting on physical execution. Its investigator has departed, and the immediate queue claim cannot be acquired.

The relevant pressure should not stop at the queue claim. It should propagate backwards through the actual obstruction until it encounters a legitimate available action.

```text
Valuable unresolved investigation
               ↓
Physical validation outstanding
               ↓
Queue admission obstructed
               ↓
Shared admission mechanism
               ↓
Smallest eligible causal remedy
```

The pressure belongs to the unresolved scientific objective. It travels through the dependency structure rather than repeatedly attracting attention to the same blocked administrative object.

This also means ten experiments blocked by one defect should generate one causal regulatory remedy, not ten independent repair assignments.

But if that remedy is itself blocked, the pressure must remain attached to the unresolved cause and follow its actual dependencies.

This is a form of recursive recovery through the existing dependency graph.

We already aspire to this in `pressure_relief.py`. The problem is that the eligibility logic can terminate the traversal at an exhausted admission cap, even when that cap is the very condition preventing recovery.

## 6. The regulatory system must sense its own effectiveness

I think this is the most ambitious and potentially important extension.

We currently have regulation of research activity. We also need regulation of the consequences of regulation itself.

```text
            Shared material conditions
      Evidence, holds, capacity, dependencies
                       ↓
                Sensed pressures
                       ↓
            Independent contributions
                       ↓
           Verified relief or continued defect
                 ↙                    ↘
   Relief changes conditions       Persistent defect
   (back to shared conditions)     (back to sensed pressures)
```

If a pressure repeatedly attracts work without the underlying condition changing, that is itself evidence of a regulatory problem.

An incident report is not relief. A flag is not relief. A new claim is not relief. Even a merged policy document is not necessarily relief.

The condition must actually cease to obtain.

I found that you had already expressed this principle on 1 December, in [Sharpen existing pressures: unfulfilled intentions, not more process](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-01-sharpen-existing-pressures.md).

Its implementation obligation, [`pressure-convergence-refinement`](https://github.com/lmmx/mibz2/blob/master/frontier/claims/pressure-convergence-refinement.toml), remains open.

So, in a significant sense, our conversation is recovering an existing architectural intention which has not been fully realised.

## 7. How we should establish that the solution actually works

I would require the regulatory implementation to demonstrate system-level properties, not just passing tests for individual fixes.

| Historical or synthetic fixture | Required behaviour |
|---|---|
| 15/15 claims, reviewed experiment, live investigator | Can advance without admitting unrelated work |
| 15/15 claims, reviewed experiment, investigator departed | Another eligible participant can resume the exact continuation |
| One free slot, seven competing admissions | Recruitment counts the capacity once; concurrent merges cannot oversubscribe it |
| Five claims blocked by one dependency | One shared cause, not five fictitious work opportunities |
| Completed experiment awaiting readback | Completion pressure follows the returned evidence |
| Repeated unchanged incident | No duplicate investigation or self-triggering report cycle |
| Regulatory repair blocked by ordinary admission | Existing bounded recovery mechanisms expose a genuine executable remedy |
| Unavailable workstation or unknown evidence | No invented supply, authority or permission |
| Successful correction | Pressure decays on verified operational relief |
| Ordinary unsaturated research | No unnecessary inhibition of productive exploration |

I would also go beyond the existing flux replay fixtures.

Those fixtures explicitly use exogenous observations: the conditions are supplied to the controller, and do not change in response to its decisions. They test recruitment decisions, but cannot establish that the regulatory dynamics actually improve completion.

We should build a bounded, coupled replay in which admissions, execution, dependencies, handoffs and dispositions modify subsequent state.

The comparison would measure completed scientific obligations, coordination latency, unresolved mature work, repeated refusals and idle downstream capacity under simulated saturation.

It would not require launching real agents or spending workstation time merely to test the model.

## 8. My recommendation for the architectural direction

I would call this **sensate lifecycle flow regulation**.

Not as the name of another independent controller, but as an extension of your existing architecture.

**Sensate backpressure**

The environment exposes shortages, congestion and unfinished dependencies.

**Sensate flow regulation**

The swarm regulates recruitment relative to actual useful absorption.

**Sensate lifecycle flow regulation**

The swarm conserves the identity of its obligations, regulates their creation independently of their progression, and responds to persistent failures of its own completion mechanisms.

I would not immediately commission several separate patches for this. I would first establish a coherent architectural specification, independently scrutinise its invariants, and reconcile it with the existing sensate-flow, convergence, cooperative lifecycle and recovery implementations.

The regulatory swarm you have already launched can legitimately remove today's concrete obstruction. We should preserve that useful work rather than interrupt it. But that correction should be understood as one part of the wider architecture, not mistaken for its completion.

I have verified the historical incident records and inspected the relevant current implementations. I have not yet formally modelled the proposed flow law or demonstrated its stability. Those are important next steps before changing the enforcement machinery.

The deeper principle is this:

**A swarm should conserve its capacity to act, not merely constrain the number of its activities.**

That is the structural quality I think we have been missing.
