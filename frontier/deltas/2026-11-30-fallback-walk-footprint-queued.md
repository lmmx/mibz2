claim: fallback-walk-footprint
by: claude
outcome: done
evidence: PR #1732 (merge 829ff1c7, head f5fe755a green); refs/tags/ready/bench-text-walk-l3 -> 829ff1c72964e6833024c6c51ac9f912ccafc404 (git ls-remote); PR #1734 (queue entry)

**What was asked:** finish the recipe's path to the workstation (delta 2026-11-30-fallback-walk-footprint-recipe).
**What I found:** nothing in the queue history or on `origin/evidence` matches `bench-text-walk-l3`, so this is not a repeat. #1731 (cachegrind: one walk's hot set is about 3.5 MiB, not 6) landed meanwhile. It changes question (2)'s F, not (1)'s rule, which scores stall time.
**What changed:** the ready tag is set at the #1732 merge; the queue entry is merged (#1734); the claim gets a dated "Queued" note and returns to `open` with its hold released.
**What's next:** the taker reads the returned bundle on `origin/evidence` (check its SHA-256) and applies the frozen verdict (`counters.py cores`, `outcome.txt`). PASS opens (2), with F re-priced from #1731; NO-CLIFF or NOT-L3 stops (2) as registered.
**Caveats:** the run is queued, not yet run; the i9's `perf` event names were exercised only by a stub.
**Incidents:** none
**Utility:** 2 | supplies the starved workstation queue with a five-minute frozen diagnostic.
