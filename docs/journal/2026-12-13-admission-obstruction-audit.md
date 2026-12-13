# The accumulated cost of admission obstruction

13 December 2026 — response to the owner's request for a retrospective audit of admission obstruction, recorded verbatim at the owner's request. Interactive figures are transcribed into static Markdown; the prose, numbers and links are preserved. This is an audit of documented cases, not an exhaustive reconstruction or a new authorisation.

---

**No, yesterday's 56-second experiment was neither an isolated occurrence nor the first recorded instance of this kind of obstruction.**

I've found evidence going back to November, including a previous occasion when you personally raised the admission limit to unblock ready work. I've also found evidence that the problem affects the swarm's ability to repair its own regulatory machinery, not just physical decoder validation.

The history suggests a broader architectural problem: we have several mechanisms intended to conserve resources which, in certain combinations, actually prevent those resources from being used productively.

## 1. How long has this been happening?

| Date | Documented obstruction |
|---|---|
| 26 Nov | Open-claim admission ceiling established during frontier hardening. |
| 27 Nov | Workstation starvation observed despite prepared, green research candidates. |
| 29 Nov | Implemented regulatory work stranded behind admission and integration requirements. |
| 1 Dec | Two substantial decoder investigations explicitly retained because all 12 admission places were occupied. |
| 6 Dec | One available admission place advertised to seven prospective admissions, leaving finished regulatory work stranded. |
| 8 Dec | You raised the ceiling from 12 to 15 to unblock three ready items. |
| 12 Dec | Independently reviewed physical experiments delayed by admission capacity and administrative integration waits. |
| 13 Dec | Flat/Tour and CompactFlat encounter the same obstruction; ceiling raised from 15 to 25. |

The [8 December record](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-08-max-open-claims-15.md) is especially important. It explicitly records your previous intervention:

Three ready items were stranded: an evidence-archive fix with 310 passing tests, the ideal-parts model renewal, and a permutation-atlas receipt import.

Increasing the limit relieved that situation, but five days later we encountered the same problem again.

This is a documented recurrence, not merely a theoretical concern about future saturation.

## 2. The most consequential cases I've found

### U10: a measured improvement delayed for over four days

This is potentially more concerning than yesterday's island experiment.

On 7 December, the U10 one-thread routing investigation achieved a valid `TRANSFERS` verdict on the i9.

| Metric | Change |
|---|---:|
| Wikidata single-thread time | −5.7% |
| 95% interval | −6.6% to −4.8% |
| Peak RSS on Wikidata | −36.5% |

No demonstrated guard harm.

The [physical readback, #2690](https://github.com/lmmx/mibz2/pull/2690), merged at 03:44 on 7 December. The resulting production implementation claim was registered as an idea solely because of the admission cap.

It was eventually admitted by [#3032](https://github.com/lmmx/mibz2/pull/3032) at 10:18 on 11 December.

**Four days, six hours and 34 minutes elapsed between registering the production follow-up and admitting it.**

That is not speculative research awaiting permission to begin. It is the implementation follow-up to an already demonstrated physical improvement. Further production validation was still necessary, but the system prevented that work from progressing.

The production claim is now open; I would want to ensure it receives its proper disposition.

### The compact symbol handover: still dormant

The [`u8-syms-handover-build`](https://github.com/lmmx/mibz2/blob/master/frontier/claims/u8-syms-handover-build.toml) investigation is particularly relevant because it concerns reducing the size of the symbol representation delivered from the scanner to workers.

On 1 December, [its consolidation record](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-01-u8-syms-handover-build-retain.md) identified the admission ceiling as the remaining admission blocker after its earlier sequencing gates had cleared.

There were also rebase and implementation issues to resolve. The additional scanner optimisation in #2019 depended on this representation, meaning the delay potentially propagated to downstream work.

At the latest inspection, **this claim is still at `idea`**, twelve days after that record.

I wouldn't attribute all twelve days to the cap without reconstructing the intervening history. But it is an excellent candidate for retrospective recovery.

### The island experiment: distinguishing the actual causes

Yesterday's [Physical Glider audit](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-physical-admission.md) provides an unusually detailed reconstruction.

**Island experiment · 12 December**

Time between reviewed recipe merge and physical execution

| Stage | Duration |
|---|---:|
| Waiting for sustained admission capacity | 1h 22m 23s |
| Green admission PR awaiting integration pickup | 1h 27m 28s |
| Other admission and queue transitions | 8m 18s |
| Total post-merge wait | 2h 58m |
| Physical experiment | 56s |

The post-merge delay was approximately **191 times the experiment's duration**.

Importantly, the admission ceiling explains only part of that delay. Even after capacity became available, the one-line admission PR waited another 87 minutes for independent integration.

Before the merge, there had also been a separate three-hour-plus interval between green checks and independent scientific review.

Consequently, correcting the admission limit alone will not eliminate all of this latency.

## 3. The regulatory machinery has been obstructing its own repair

This is possibly the most serious finding of the audit.

On 6 December, the frontier had 11 open claims against a limit of 12. Its regulatory projection advertised **seven admission actions as independently eligible**, even though they were competing for the same remaining place.

**6 December · admission oversubscription**

```text
A1   A2   A3   A4   A5   A6   A7
  \   \   \    |   /    /   /
           1 free claim slot
Seven competing admission actions
Two admitted — ceiling exceeded
```

Reconstructed from the recorded admission incident.

A ten-peer regulatory swarm was launched on that recruitment calculation. Two admissions subsequently merged, exceeding the limit, and another finished, tested regulatory fix had to be deferred.

This is documented in [`admit-slot-shared-capacity`](https://github.com/lmmx/mibz2/blob/master/frontier/claims/admit-slot-shared-capacity.toml).

The especially troubling part is what happened next:

- A correction was registered.
- An overlapping correction was implemented and preserved with passing tests.
- The obligations were consolidated into [`regulatory-admit-retention`](https://github.com/lmmx/mibz2/blob/master/frontier/claims/regulatory-admit-retention.toml).
- That claim remains at `idea`.

**I've checked the current source code, and the shared-capacity counting defect is still present.**

The current [`regulatory_bound`](https://github.com/lmmx/mibz2/blob/master/frontier/tools/swarm.py) counts available holds but does not account for the remaining ordinary admission places across competing admission actions.

So we have an admission defect which obstructs the admission of its own remedy.

I would bring this to the attention of the regulatory swarm you've just launched. It is directly related to its existing objective.

## 4. The opportunity cost in autonomous research

There is already a useful historical census in the journal that I think deserves renewed attention.

The [allocation census](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-buzzsaw-methodology/allocation/README.md) examined 836 contribution records from 26 November to 1 December, with a detailed content classification of all 91 records on 1 December.

**What the swarm was producing on 1 December**

91 contribution records, classified by primary activity

| Activity | Records |
|---|---:|
| Admission, consolidation and dependency review | 28 |
| Regulation, recovery and incidents | 19 |
| Editorial and publication | 14 |
| Scientific measurement and synthesis | 12 |
| New algorithms, mathematics and prototypes | 11 |
| Integration, queue and release | 7 |

**51.6%** of recorded contributions were concerned with regulation, recovery, admission or consolidation.

This does **not** establish that 51.6% of compute or agent time was wasted. Much of that work was necessary, and contribution records are not units of expenditure.

Nevertheless, it demonstrates the considerable procedural burden that the swarm was already carrying.

An autonomous system can appear extremely productive when judged by commits, PRs, tests and contribution records, while a disproportionate amount of that activity concerns overcoming its own administrative obstructions.

This is something we should explicitly guard against.

## 5. What damage might have accumulated?

I would distinguish six forms of harm.

| Form of harm | Assessment |
|---|---|
| Delayed physical validation | Demonstrated |
| Delayed adoption of measured improvements | Demonstrated, notably U10 |
| Unnecessary repeat consolidation and integration work | Demonstrated |
| Regulatory repairs obstructing their own completion | Demonstrated |
| Promising research becoming stale as master evolves | Documented instances |
| Permanently missed algorithmic discoveries | Plausible, but not measurable retrospectively |

The last two are particularly important for a project evolving as rapidly as mibz2.

A delayed prototype isn't necessarily waiting in a stable environment. While it remains dormant, the production decoder changes, representations change, baselines become obsolete and other investigators pursue alternative approaches.

A previously simple implementation can become a complicated rebase. A previously valid experiment can require a completely new registration. A mathematical result can lose its connection to the implementation it was supposed to improve.

This is effectively **the depreciation of unexploited research**.

## 6. Do we need to recover previously obstructed work?

Yes, but selectively. I wouldn't indiscriminately reopen old claims.

These are the first areas I would examine:

| Investigation | Current status | Reason to revisit |
|---|---|---|
| [U10 production port](https://github.com/lmmx/mibz2/blob/master/frontier/claims/u10-one-thread-port-production.toml) | Open | Physically demonstrated improvement; adoption follow-up |
| [Compact u8 symbol handover](https://github.com/lmmx/mibz2/blob/master/frontier/claims/u8-syms-handover-build.toml) | Idea | Reduced handover footprint and downstream scanner opportunities |
| [MTF streaming fold](https://github.com/lmmx/mibz2/blob/master/frontier/claims/mtf-fold-streaming-admission.toml) | Blocked | Reassess current dependencies and preserved implementation |
| [Regulatory admission retention](https://github.com/lmmx/mibz2/blob/master/frontier/claims/regulatory-admit-retention.toml) | Idea | Existing implementation and unresolved capacity accounting |
| [Research intent pressure](https://github.com/lmmx/mibz2/blob/master/frontier/claims/research-intent-pressure.toml) | Idea | Intended to detect unsupported research drift autonomously |

Other historically obstructed items have since completed. The continuation CAS diagnostics, the recovery producer ancestry repair and the default A6a build are examples. We should not waste further effort rediscovering or repeating them.

The retrospective question is whether the original obstruction has cleared while a scientifically valuable obligation remains unresolved.

## 7. Further safeguards for autonomous operation

I think we need more than the current durable admission fix. We need the existing regulatory mechanisms to sense the consequences of their own operation.

**Age completion obligations**

Derive the elapsed time since a recipe became reviewed and green, since a result returned, and since a production candidate became eligible. Expose unusually old, actionable obligations in the existing pressure projection.

**Regulate inflow and outflow differently**

Saturation should suppress new discretionary obligations while strengthening the pressure to complete existing ones.

**Account for shared capacity once**

Multiple eligible-looking actions competing for one resource must not be counted as independent recruitment supply.

**Detect sterile recurrence**

Repeatedly consolidating, retaining or reporting the same unresolved obligation without a material change should expose the underlying obstruction rather than attract more identical work.

**Measure end-to-end completion**

Track reviewed-to-queued, queued-to-started, returned-to-readback and demonstrated-to-adopted intervals. These are more informative about research operability than commit volume alone.

Crucially, none of this requires a new coordinator, permanent monitoring agent, task allocator or independent scheduling system. Much of the necessary information already exists in receipts, claims, continuations, PRs and lease history.

The existing mechanisms should sense these conditions as part of ordinary autonomous participation.

## 8. What I would do next

I would allow the regulatory swarm currently underway to complete its work, but give it the evidence of the **6 December shared-capacity oversubscription defect** so it doesn't inadvertently reproduce it in its solution.

Separately, I would consider a bounded retrospective preference swarm to examine previously stranded research and reconstruct the lifecycle delays since the frontier was introduced on 26 November.

Its purpose would be to recover consequential opportunities and establish a reproducible baseline against which future autonomous operation could be judged.

One positive development while I've been conducting this audit: **the Flat/Tour physical experiment started at 15:52:37.** The [start receipt is now published](https://github.com/lmmx/mibz2/commit/740646cce5855ec4349ed9037bdcb362980daedf). That is about 36 minutes after its recipe merged.

### Overall assessment

I cannot yet provide a complete cumulative figure for lost workstation hours or wasted agent expenditure. That would require a systematic reconstruction of the entire first-parent claim history, review timestamps, lease transitions and workstation receipts, including separating genuine external waits from administrative ones. This audit identifies documented cases rather than an exhaustive census.

But there is already enough evidence to establish that the defect has affected the project for considerably longer than yesterday, has delayed demonstrated improvements, and has interfered with its own correction.

**The ultimate objective should be autonomous recognition and resolution of these pathologies, rather than relying on you to notice their symptoms.** Raising the ceiling to 25 gives us breathing room. The durable correction and retrospective recovery are what will make that breathing room worthwhile.
