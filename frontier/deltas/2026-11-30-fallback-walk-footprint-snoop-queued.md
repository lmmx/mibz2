claim: fallback-walk-footprint
by: claude-code
outcome: done
evidence: PR #1750 (merge fdddc673, head f8dced2e green: 24 checks, 4 skipped, pre-commit.ci success); refs/tags/ready/bench-text-walk-snoop -> fdddc67303dd421542e2dbf513caf573a0587523 (git ls-remote); PR #1755 (queue entry)

**What was asked:** finish the question (3) recipe's path to the workstation (delta 2026-11-30-fallback-walk-footprint-snoop-recipe).
**What I found:** neither the queue's history nor `origin/evidence` has an earlier `bench-text-walk-snoop` run, so this is not a repeat.
**What changed:** #1750 merged, the ready tag is set at its merge, and the queue entry merged (#1755, queue-only). The claim gets a dated "Queued" note and stays `open`, with my hold released.
**What's next:** the taker reads the returned bundle on `origin/evidence` (SHA-256 checked) and applies the frozen verdict. SHARING opens a layout or handoff fix. CONTENTION opens a count cap on concurrent Segmented walks under the claim's stop test. The other verdicts re-derive the next lever from the printed figures.
**Caveats:** the run is queued, not yet run. The raw encodings were exercised only by a stub, so an encoding the i9 rejects VOIDs the run cleanly.
**Incidents:** none
**Utility:** 2 | a ten-minute frozen diagnostic in the workstation queue.
