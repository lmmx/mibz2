# Open problem: research flow, workstation occupancy and time to adoption

29 November 2026. Maintainer observation: despite the workstation starvation sensor and many parallel contributions, experiments do not appear to reach the machine at a reasonable pace, and promising results seem slow to become shipped improvements. Is this a visibility problem, a constraint on hardware availability, or a failure of the research system to move work through its full lifecycle?

This note records a preliminary retrospective from the 21:25 GMT checkpoint. It is an open problem, not a verdict against the swarm, a new admission rule, a request to launch more agents, or a new performance gate. No experiment or operational change is authorised by this note.

## Observations

Source: [workstation evidence noticeboard #145](https://github.com/lmmx/mibz2/pull/145), start announcements and corresponding returned bundles, timestamps in GMT. Occupancy here is the sum of observed start-to-bundle intervals divided by elapsed calendar time. It is not CPU utilisation, nor utilisation conditional on the machine being available. It includes unsuccessful attempts and excludes unreported work, other projects, sleep/unavailability, and the unfinished input-window experiment.

| Observation window | Completed attempts | Recorded benchmark time | Calendar occupancy |
|---|---:|---:|---:|
| 28 November, full day | 18 | 325.2 min | 22.6% |
| 29 November, midnight to 21:25 | 8 | 176.9 min | 13.8% |
| 29 November, 12:18:57 to 21:25:04 | 6 | 150.9 min | 27.6% |

29 November's observed intervals (noticeboard comment timestamps, rounded only in the duration column):

| Recipe | Start | Returned bundle | Duration (min) |
|---|---|---|---:|
| release-scaling (0.5.19) | 00:10:41 | 00:21:36 | 10.9 |
| crossover (0.5.19) | 00:21:41 | 00:36:46 | 15.1 |
| a6b-zero-rss | 12:18:57 | 12:40:15 | 21.3 |
| recalibrate-0520 | 12:46:45 | 13:40:04 | 53.3 |
| release-preflight | 13:40:09 | 14:07:30 | 27.4 |
| plan-schedule | 14:07:35 | 14:30:28 | 22.9 |
| release-scaling (0.5.20) | 17:35:01 | 17:45:56 | 10.9 |
| crossover (0.5.20) | 17:46:02 | 18:01:08 | 15.1 |
| input-window-rss-trim | 21:25:04 | not yet observed at checkpoint | — |

Successive ready runs sometimes transition in four to six seconds. The gaps between recorded bundles and later starts included 11 h 42 min overnight, 3 h 05 min after plan-schedule, and 3 h 24 min after crossover. This establishes a bursty recorded flow; it does not establish why each gap occurred. In particular, calendar inactivity must not be relabelled as starvation without observing hardware availability and runnable supply.

At 21:21:32 the [queue-only PR #1673](https://github.com/lmmx/mibz2/pull/1673) merged; at 21:25:03 the [start signal](https://github.com/lmmx/mibz2/pull/145#issuecomment-7262858617) reported the exact ready head of the input-window adoption experiment. Queue-to-start was 3 min 31 s. The registered runtime was approximately 24–27 min, not a live ETA or a result. The experiment was not yet dispositioned at this checkpoint.

## A concrete value-stream trace

The input-window RSS trim is a useful case because the code was already available and the claimed memory savings were substantial. Track the obligation through its successive identities, rather than count each delta or PR as a separate finished work item.

| Milestone | GMT | Evidence |
|---|---|---|
| Idea recorded after heap census | 28 Nov 20:05:54 | [#1401](https://github.com/lmmx/mibz2/pull/1401), e6850f15 |
| Preserved prototype commit | 28 Nov 22:47:18 | [d72a1b96](https://github.com/lmmx/mibz2/commit/d72a1b9635a583aaeab97ec08ba6d032bd34dd06) |
| Claim admitted | 29 Nov 11:44:12 | [#1556](https://github.com/lmmx/mibz2/pull/1556), cdc26f2c |
| Implementation cherry-picked | 29 Nov 18:42:17 | [7997b311](https://github.com/lmmx/mibz2/commit/7997b311) |
| Rebased implementation and local gates recorded; PR opened | 29 Nov 19:05:16 | [#1660](https://github.com/lmmx/mibz2/pull/1660) |
| Frozen C6 registration and recipe committed | 29 Nov 20:37:58 | [088ea65b](https://github.com/lmmx/mibz2/commit/088ea65b04a53308c3140a5a5e90b8c30845b478) |
| Independent registration review; gate clarified before data | 29 Nov 20:55:28 | [523525ab](https://github.com/lmmx/mibz2/commit/523525ab02e7ec451663ade8a2bbb7eedf2f0416) |
| Exact ready queue entry merged | 29 Nov 21:21:32 | [#1673](https://github.com/lmmx/mibz2/pull/1673), 40353d87 |
| Physical validation started | 29 Nov 21:25:03 | [noticeboard start](https://github.com/lmmx/mibz2/pull/145#issuecomment-7262858617) |
| Returned evidence, adoption decision, default integration and release | not observed at checkpoint | right-censored, not zero |

Idea-to-hardware start was 25 h 19 min; preserved-prototype-to-start was 22 h 38 min. About 13 h passed from preservation to admission and 7 h 21 min from admission to PR opening. The trace includes legitimate path-ownership constraints, release stabilisation, evidence and review work, CI and possible periods with no eligible participant. These elapsed intervals are not measured active effort or estimates of removable waste. The prototype's original authoring date is distinct from its preserved commit date; neither proves when implementation work began.

## Open question: what binds the research system?

The distinction is participant productivity versus system productivity. Many useful contributions can coexist with long residence times for the improvement that ultimately reaches a user. A starvation signal can arrive too late: when ready supply reaches zero, preparation, registration, independent review and CI can still require substantial lead time. Conversely, preparing more experiments than the workstation can service would create excess inventory, stale pins and wasted rework. The objective is useful, correct scientific and shipped outcomes, not maximum occupancy regardless of value.

The decoder's own [hybrid-system model](2026-11-24-algorithm-level/reading/hybrid-dynamical-systems/relevance/decoder-as-hybrid-system.md) suggests a useful analogy. Research work has continuous effort/service and discrete changes of state, admission, reservations, independent review, CI, queue dispatch, hardware execution, evidence readback, adoption and release. These are candidate stations and guards, not a validated model. Individual stages are coupled by shared paths, evidence dependencies, capacity, and custody. A blocked adoption may mask the value of faster local research, just as a decoder stage's improvement can be masked by another station.

The first pulse run is [20261129T204304Z-9fed41](https://github.com/lmmx/mibz2/blob/swarm/run/20261129T204304Z-9fed41/run.json). Its first generation had archived all six peers at the 21:24 checkpoint and waited at the workstation barrier. Hypothesis: a strict drain-before-next-generation policy might introduce preparation gaps, even when individual jobs transition quickly. This is not a measured verdict against pulse; test it against actual successive generation records, including availability and in-flight preparation, before drawing a conclusion.

The queue sensor's [#1669 repair](https://github.com/lmmx/mibz2/pull/1669) improves detection of outstanding exact-pin work, but queue membership, ready signal, running state, completion and evidence disposition are distinct. No conclusion about actual occupancy should be drawn solely from the number of historical entries in the queue.

## What remains to be measured

A retrospective, before any new control rule, should establish:

- Hardware availability, observed benchmark occupancy conditional on that availability, and exact-pin runnable supply; distinguish queued, running, returned, invalid, failed, and unobserved.
- Ready-to-start, start-to-return, return-to-verdict, verdict-to-integration and integration-to-release intervals. Use actual timestamps, not recipe estimates.
- Idea-to-prototype, prototype-to-validation, and end-to-end idea-to-shipped-change lead time. DORA's change lead time (commit to production) is a useful analogue, but does not cover the entire research lifecycle.
- Age and residence time of unresolved obligations, including owner decisions, conflicting holds, unsuccessful implementations, and superseded work. Do not omit censored or killed items from the accounting.
- Service versus waiting by stage, where there is actual evidence of active effort; flow efficiency is active advancing time divided by elapsed time, and is unknown when active effort is unknown.
- Number of genuinely distinct opportunities and outcomes rather than PR count; deduplicate related claims, successive pins, reviews, and rescue attempts. Attribute release preparation separately from novel decoder work.
- Delay distributions (not only averages), sources of long tails, and comparable windows before and after changes to the swarm protocol. Separate confirmed causes from plausible explanations.

Potential obstructions include stale or incorrect work selection, contention for ownership, excessive handoffs, CI or review delays, unsupplied hardware, and work that never reaches an admissible implementation. None is yet quantified as the dominant cause. The example is selected because it is conspicuous, not a representative sample. A broader cohort and direct observation of availability are needed to confirm whether its experience is typical. If the evidence supports a system-level bottleneck, investigate its marginal effect on end-to-end useful throughput before altering priorities, launching more peers, or relaxing safeguards.

**Disposition:** open question for future synthesis or exploration. Preserve this observation and its uncertainty; no new claim, schedule, metric gate, queue policy or automatic control mechanism is introduced here.


Follow-up: [illustrative anticipatory-flow model and simulation](2026-11-29-research-flow-model/README.md). This is a hypothesis test, not a live regulatory change.
