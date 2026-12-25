claim: release-0-5-37
by: claude-code
outcome: partial
verdict: waiting-on-workstation
evidence: [ready signal run 51753865687](https://github.com/lmmx/mibz2/actions/runs/51753865687), last receipt on the evidence branch `receipts/bench-release-preflight/20261225T052316Z-d84749b92237` (ended 05:51 UTC)

# 0.5.37 History runs: the first is signalled, the workstation has not started it

The four History rows are on master at 72dc6885 (#4062) and `ab-recipe-validation` passed there. `ready/bench-release-scaling` was confirmed on origin at that commit by 08:19 UTC. No `started.json` receipt had appeared by 08:35 UTC, past the 10 minutes RELEASING section 5 allows, and the evidence branch has nothing new since 05:51 UTC. The likely reason is that the queue runner's `--wait` period ran out and the machine suspended; that is not confirmed.

The claim's `needs_louis` asks for the queue to be started. The tag stays set, so the run starts by itself once the queue is running: do not set it again. `bench-release-decode-parallel`, `bench-release-in-memory` and `bench-release-decode-parallel-x4` are not signalled yet; they follow one at a time so that other claims' runs can go between them.

The GitHub release body for v0.5.37 was regenerated from the corrected CHANGELOG and carries the flagged `pattern` result at 4 threads.

incidents: none
