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
