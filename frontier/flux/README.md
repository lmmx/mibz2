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

## The controller against these traces

`swarm.py flow replay FILE [--rate-max N]` replays a trace under the fixed gate (admit while live
is below the cap, spare is positive and attempts remain) and under the flow controller (SWARM.md,
"Flow"). Admissions with `flux_rate_max = 3`, per window:

| trace | fixed | flow | what limits the controller |
|---|---|---|---|
| replay-03c7dc | 10, 6, 4, 0 (20) | 2, 0, 0, 0 (2) | rate 2; then congestion (4 pending), the duplicate incident, the unreliable shallow observation |
| synthetic-abundant | 10, 8, 7, 5, 0, 0 (30) | 2, 3, 3, 3, 3, 3 (17) | the ceiling, after two absorbed windows |
| synthetic-congestion | 10, 8, 6, 6, 0, 0, 0 (30) | 2, 3, 0, 0, 1, 2, 3 (11) | pause at 4 and 5 pending; resume at one |
| synthetic-depleting | 4, 2, 0, 1 (7) | 2, 2, 0, 0 (4) | spare; then the capability-blocked item |

The real run's custodian admitted 6, 2, 2, 0: the fixed gate's ceiling was not what it did. These
are decisions on exogenous conditions; they show the controller admits less into congestion and
names the action that would clear it, not that useful throughput would have risen. The test
`FlowTests.test_frozen_replays_and_selective_redistribution` pins them at `--rate-max 4`, and adds a
prospective variant (not frozen) of the congestion trace with one unheld repair in each paused window:
one repair peer is admitted per paused window, ordinary inflow still waits for the signal to clear.
