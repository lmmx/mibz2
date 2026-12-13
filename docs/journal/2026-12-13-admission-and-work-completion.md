# Admission control and work completion

13 December 2026 — response to the owner's question about the recurring physical workstation admission obstruction, recorded verbatim at the owner's request. The prose is preserved, with the interactive diagram and proposed owner decision transcribed into static Markdown. The proposed decision is part of the recorded response, not an enacted change to the protocol or limits.

---

Yes. **This is a pathological interaction between admission control and work completion.** The system is applying backpressure at the wrong stage.

The purpose of limiting open claims is to prevent the accumulation of unfinished work. But admitting a physical experiment that completes an existing investigation is not equivalent to opening an entirely new investigation.

We're throttling the very process that would allow the accumulated work to be resolved.

Yesterday's [physical admission journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-physical-admission.md) identified exactly this phenomenon. A 56-second experiment waited almost three hours after its recipe had been independently reviewed and merged.

This is no longer an isolated inconvenience. It is a recurring structural defect.

## 1. Fix today's obstruction

The immediate owner-level remedy, if the cap remains the blocker, would be to temporarily increase `max_open_claims` from 15 to 16 in [`frontier/config.toml`](https://github.com/lmmx/mibz2/blob/master/frontier/config.toml).

That would permit another admission through the normal machinery, without bypassing scientific review, ownership or execution safeguards. It would not guarantee that Flat/Tour gets the additional place.

I regard that as temporary relief, not a satisfactory permanent solution.

Incidentally, **CompactFlat has just merged at 15:41:59**. We now have two promising, reviewed physical experiments whose recipes have landed.

## 2. Fix the underlying design

I would distinguish new research obligations from the completion of existing obligations.

**Current architecture**

```text
Shared admission capacity

■ ■ ■ ■ ■
■ ■ ■ ■ ■
■ ■ ■ ■ ■

15 / 15 occupied
        ↓
Physical validation blocked
```

Existing investigations cannot progress towards completion.

**Proposed architecture**

```text
Ordinary admission
Bounded admission of new investigations
        ↓
Existing investigation lifecycle
Implementation → Review → Physical validation → Readback → Disposition
```

Advancing an admitted investigation should not require admitting another independent research obligation.

There is already a precedent for this in the [cooperative experimental lifecycle](https://github.com/lmmx/mibz2/blob/master/bench/cooperative/LIFECYCLE.md#3-execution-authority). An investigation lease can request its own reviewed cooperative recipe without a separate run claim for the signal.

Unfortunately, queue-file ownership still retains the ordinary admission requirement.

I would extend the existing mechanism narrowly to solve that remaining problem, rather than invent another scheduler.

## 3. Proposed owner decision

I would record the following as a durable architectural direction, for subsequent independent consideration through the swarm:

> Admission control must regulate the creation of new obligations, not obstruct the completion of existing ones.
>
> An already authorised investigation progressing towards bounded, independently reviewed physical validation should not require additional ordinary open-claim capacity merely to execute its experiment.
>
> Remove this source of admission deadlock through the existing investigation, workstation and recovery mechanisms. Preserve exclusive queue ownership, exact-head verification, frozen experimental rules, finite budgets, evidence readback and all production adoption safeguards.
>
> Do not introduce another scheduler, coordinator, permanent role or unbounded exemption. Demonstrate that useful, reviewed physical experiments can progress when ordinary claim capacity is saturated.

This is a proposed change to the protocol, not something the current custodian should implement itself. It requires independent scrutiny under the existing rules.

**The governing principle should be that saturation suppresses new work while accelerating completion.** At present, we are suppressing both.
