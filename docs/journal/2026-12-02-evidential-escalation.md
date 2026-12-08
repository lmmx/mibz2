# Evidential escalation and the worker-only OpenCells rescue

2 December 2026 — conversation response. Prose preserved verbatim; the two interactive diagrams are represented as Mermaid, and the writing block as a quotation.

I've identified the precise rule responsible, and there is an important distinction: **the participant appears to have constructed an unnecessarily restrictive local continuation gate under your existing rules, rather than merely obeying a standing rule that you explicitly imposed.**

You already have standing instructions intended to rescue promising mechanisms and prioritise workstation validation over unnecessary cloud experimentation.

## 1. The exact rule that stopped the investigation

In [PR #2274](https://github.com/lmmx/mibz2/pull/2274), the participant wrote and froze the following experimental decision rule before collecting data:

> Decision: proceed to a fresh independently reviewed C6 target-machine registration only if bytes/errors and route controls pass, at least one Wikidata 2/3-thread wall or CPU interval is below unity with RSS ratio ≤ 0.90, no primary wall or CPU interval is above unity, secondary wall/CPU points ≤ 1.05 and every RSS point ≤ 1.10.

It also explicitly added:

> Ambiguous shared-host evidence preserves an exact handoff, not a PASS or a new i9 run.

That last sentence is particularly problematic. It is the direct source of the refusal to use your workstation.

The participant has effectively established its own eligibility barrier for access to a better experimental instrument.

| Locally registered condition | Result |
|---|---|
| Correctness and routing | Passed |
| Substantial primary gain | Passed |
| No significant primary regression | Passed |
| Memory guards | Passed |
| Every secondary timing point within 5% | Failed |

The participant was correct to preserve the failed verdict under the frozen rule. The problem is the formulation of that rule in the first place.

## 2. Your existing standing rules already address much of this

I found five relevant provisions.

**RULES.md — C1a and C2**

Requires a pre-data decision rule and prohibits moving it after observing the results. It does not require exploratory diagnostics to impose production-shaped performance thresholds.

[Source — RULES.md](https://github.com/lmmx/mibz2/blob/master/docs/team/RULES.md#L68-L73)

**RULES.md — C5**

Explicitly characterises local timing as indicative only. Workstation evidence has a separate, established evidential status.

[Source — C5](https://github.com/lmmx/mibz2/blob/master/docs/team/RULES.md#L72)

**PERFORMANCE-POLICY.md — §2a, 1 December**

Your recently introduced sensed performance trade-off pressure already distinguishes a frozen STOP from the value of the underlying mechanism. It provides for independent assessment, bounded rescue and separate production admission.

[Source — performance trade-off pressure](https://github.com/lmmx/mibz2/blob/master/docs/team/PERFORMANCE-POLICY.md#L74-L119)

**OPERATIONS.md — workstation supply**

Explicitly instructs participants to prioritise preparing promising prototypes for workstation validation over additional nonessential VM probes.

[Source — workstation supply](https://github.com/lmmx/mibz2/blob/master/frontier/OPERATIONS.md#L150)

**CAPABILITIES.md — research methodology**

Requires the cheapest discriminating measurement and distinguishes exploratory research from production confirmation. It does not establish a mandatory sequence of experimental stages.

[Source — capability research](https://github.com/lmmx/mibz2/blob/master/frontier/CAPABILITIES.md#L40-L53)

So you have already expressed substantially the right intentions in your standing instructions. What is missing is an explicit limitation on what participants can infer from an inconclusive diagnostic when they formulate their own continuation rules.

## 3. Where the structural problem occurs

Current experimental pathway in #2274

```mermaid
flowchart TD
 A["Promising computational mechanism<br/>Correct implementation"] --> B["Shared-host diagnostic<br/>Noisy timing evidence"]
 B --> C["Self-imposed timing gate<br/>Every secondary point ≤ 1.05"]
 C -->|PASS| D["Workstation validation<br/>Better evidence"]
 C -->|FAIL| E["Workstation refused<br/>Uncertainty persists"]
 E --> F["Owner rescue required"]
```

The epistemological problem is that access to a more reliable means of measurement has become conditional on measurements from a less reliable instrument.

That is circular. It creates a systematic selection pressure against mechanisms whose benefits are difficult to distinguish in the cloud environment, even when those mechanisms may be particularly valuable on your physical hardware.

## 4. How I would correct this permanently

I would introduce a small prospective clarification in `CAPABILITIES.md`, immediately following the paragraph on the cheapest discriminating measurement, and cross-reference it from the workstation provision in `OPERATIONS.md`.

I would call it **evidential escalation**.

> **Evidential escalation under inconclusive measurement.** A diagnostic must not make access to a more discriminating experimental instrument conditional upon timing evidence that the current instrument cannot reliably establish.
>
> Where a correct candidate exhibits substantial credible computational, memory or performance value, but shared-host timing is inconclusive or materially contaminated, retain the diagnostic's frozen verdict and seek the cheapest suitable means of resolving the remaining uncertainty.
>
> This may include preparing the same implementation for independently reviewed, exact-pin workstation validation under the existing standing authorisation. A materially different implementation is not required when the unresolved question concerns measurement rather than the computational mechanism.
>
> Distinguish repeating an experiment to obtain a preferred verdict from conducting a new experiment that resolves a documented evidential limitation.
>
> Participants must not introduce local timing prerequisites that defeat this principle. Independent assessment should weigh expected information value, credible gains, unresolved risks and workstation cost. Existing correctness, safety, production acceptance, C2, C6, ownership and spending constraints remain binding.
>
> No additional owner permission, regulatory queue or mandatory review stage is created.

This would apply prospectively to how participants formulate experiments and how they respond to inconclusive findings. It would not retrospectively turn a failed diagnostic into a passing one.

## 5. How the swarm would rescue things autonomously

```mermaid
flowchart TD
 A["Exploratory diagnostic"] --> B["Promising<br/>Reliable evidence"]
 A --> C["Inconclusive<br/>Instrument limited"]
 A --> D["Negative<br/>Reliable evidence"]
 B --> E["Better instrument where justified<br/>Existing workstation queue"]
 C --> E
 D --> F["Redesign or<br/>scoped STOP"]
 E --> G["Reliable adoption verdict<br/>Existing acceptance gates"]
```

The crucial distinction is that a failed experiment should lead to a diagnosis of **what failed**.

Sometimes it is the algorithm. Sometimes it is the implementation. Sometimes it is the experimental apparatus's ability to discriminate between alternatives.

Those three failures should attract different research responses.

## 6. Avoiding yet another layer of regulation

I would not introduce another rescue claim category, mandatory auditor, special queue, automatic retry mechanism or numerical CPU-steal threshold.

You already have the shared performance trade-off sensing machinery. I would extend its intended scope to recognise unresolved experimental discrimination alongside adverse performance trade-offs.

That allows the existing swarm to recognise the opportunity endogenously, without you having to discover a stranded prototype and manually intervene.

There is a broader principle worth retaining here: **a participant's autonomy to formulate experimental questions should not become an autonomy to impose arbitrary restrictions on subsequent inquiry.** Frozen verdicts protect the integrity of knowledge; they should not unnecessarily restrict the production of further knowledge.

I have verified the governing prose and the actual frozen diagnostic in the PR. I have not yet audited the implementation of the mechanical trade-off sensor to establish whether it would already surface this particular opportunity. No repository changes have been made.

I would combine the standing clarification with explicit authorisation to rescue #2274 using its existing implementation, so that you resolve both the immediate instance and the reason you keep encountering these instances.
