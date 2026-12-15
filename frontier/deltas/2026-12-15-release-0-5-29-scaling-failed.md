claim: release-0-5-29-history
by: claude-code
outcome: partial
evidence: receipts/bench-release-scaling/20261215T151807Z-13b237d20a70 (exit 1, 15:18:07Z to 15:19:32Z), receipts/bench-release-decode-parallel/20261215T151952Z-13b237d20a70 (exit 1, 15:19:52Z to 15:20:34Z), receipts/bench-release-in-memory/20261215T144317Z-13b237d20a70 (exit 0, 14:43:17Z to 15:08:31Z; bundle release-scaling/in-memory-20261215T144324Z, sha256 e21cf4d0f1fa…, evidence 1cff4a59), all on origin/evidence at pin 13b237d20a709695efcf6a3af989b752d162aa4a

**What was asked:** the three RELEASING §5 runs for 0.5.29 (scaling v0.5.29 against py-0.5.28, decode_parallel v0.5.29 against v0.5.28, in-memory v0.5.29).
**What I found:** the in-memory run passed. The release-scaling run (`args v0.5.29 py-0.5.28`) and the decode_parallel run (`args v0.5.29 v0.5.28`) both exited 1 within two minutes, with no evidence receipt. This is not the 0.5.28 race: the ready-ref gate (#3433) was satisfied, and `v0.5.29`, `py-0.5.29`, `v0.5.28` and `py-0.5.28` were all on origin at their pinned commits (13b237d2 and 233673b9). The two failures share one feature: both take a second, base release reference; the one-reference in-memory recipe ran. The cause is in the workstation logs only: `/home/louis/.local/state/mibz2/workstation/logs/await-submit-bench-release-scaling-20261215T151758Z.log` and the decode-parallel run's log beside it. No workstation was attached to the session that recorded this, so the cause is not known and no hypothesis is asserted.
**What changed:** nothing. Nothing was re-queued speculatively.
**What's next:** read the two logs on the workstation. A re-arm needs a new pin commit, because the waiter runs once per ready commit (as for 0.5.28's scaling run, re-armed at a later master commit): fix the cause, queue-only PR, then dispatch `ready` one recipe at a time (run-signal serialises). Then the readbacks of all three runs, the History views and the downstream bump as in `release-0-5-29-history`.
**Caveats:** `frontier.py workstation` shows the scaling row's readback with the in-memory bundle's name; that is the tool's pairing, not a scaling result.
**Incidents:** none filed.

## Integration readback

The exact 13b237d2 receipts still show exit 1 for the two
comparisons, with no evidence receipt for either. The decode_parallel
log is `await-submit-bench-release-decode-parallel-20261215T151944Z.log`.
The branch had no declared reservation. Recovered #3484 at f6ba8b96
with unattested provenance and linked the card. The owner step is to
read the workstation logs after this record lands.

The in-memory bundle matches both its receipt and sidecar SHA-256,
`e21cf4d0f1fa2aa86997381e58f183d8840bceb4aa066aa8acd8d78ef61125e2`.
All 640 rows succeeded with the expected sizes and hashes. The
64 medians recompute from individual rates. On Wikidata ×4, the
lent in-memory reader delivered 5.5565 GB/s at 10 threads pinned
to CPUs 0–9 and 6.2929 GB/s at 20 threads on all CPUs. Neither case
measures unpinned 10-thread whole-output return. The separate
History publication and downstream work remain open.
