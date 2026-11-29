# Flux replay fixtures

Frozen inputs for claim `sensate-flow-regulation` (#1429), written before the controller was
implemented. Each trace is a list of five-minute windows of *observed conditions* (exogenous to the
policy): eligible independent work (`spare`), live unarchived siblings (`live`), useful dispositions
since the last window (`useful`: merged contributions and dispositioned results, not archives),
integrations awaiting review or merge (`pending`), unreviewed duplicated-work incidents
(`duplicates`), eligible items blocked on a missing capability (`capability_blocked`), and whether
the observation is reliable (`reliable`: fresh fetch, complete history). `admitted` is what actually
happened, where known.

`replay-03c7dc.json` reconstructs run 20261128T212556Z-03c7dc from the custodian's checkpoint
records of 28 November; its observations are from those records and the PR history, so `useful`
and `pending` are approximate to within one PR. The synthetic traces are invented to contrast:
abundant absorbing work, congestion that builds and clears, and depleting supply. Replays compare
decisions, not throughput: the conditions do not respond to the policy, so no result here shows a
gain in useful work.

## The rule over these traces (`swarm.py flux replay frontier/flux/*.json --fixed 4`)

Expected admissions per window were worked by hand from the rule before the first replay ran, but
not committed before it. The replay matched them, and `tests/test_swarm.py` (`FlowRuleTests`) now
pins them. Ceiling `flux_max_rate = 4`; the
fixed baseline admits 4 a window, gated only by capacity, supply and attempts.

| trace | rule | fixed 4 | actual |
|---|---|---|---|
| replay-03c7dc | 2, 0 (congestion: 4 pending, 2 resolved), 0 (duplicate unreviewed), stop (unreliable) = 2 | 4, 4, 4, stop = 12 | 6, 2, 2, 0 = 10 |
| abundant | 2, 3, 4, 4, 4, 4 = 21 | 24 | - |
| congestion | 2, 3, 0, 0, 1, 2, 3 = 11 | 28 | - |
| depleting | 2, 2, 0, 1 = 5 | 7 | - |
| congestion-recovery | 2, 3, 1 (recovery lane), 1 (recovery lane), 0 (no remedy sensed), 1, 2 = 10 | 28 | - |

Read with the caveat above: the conditions do not respond to the policy, so fewer admissions into
the 03c7dc congestion is a decision difference, not a measured gain. In the real run the two
admissions at 21:34 and 21:42 entered while #1411 was being duplicated. The rule would have held
them and pointed at the pending reviews and the duplicate incident instead.

`synthetic-congestion-recovery.json` (29 November, with the recovery lane) adds `recovery`: the
number of distinct takeable remedies the shared recovery projection senses, less pending arrivals.
Its row above was worked by hand before its first replay. While congestion pauses ordinary inflow,
one peer a window still enters against a sensed remedy (w2, w3); with none sensed (w4) nobody
enters, though congestion persists; the ordinary rate restarts at 1 only once congestion itself
clears (w5), not when a remedy was admitted. In a live run `swarm.py run charge` computes this
number itself from `pressure_relief.sensed_frontier`, never from a custodian's count.
