claim: cost-map-reconciliation
by: claude-code
outcome: done
evidence: docs/journal/2026-12-23-cost-map-reconciliation.md; research/cost-map/{README.md,price-provenance.json,results/release-prices.json,test_release_profiles.py}

**What was asked:** reconcile the shared cost map with the shipped 0.5.35 decoder, from held evidence only.
**What I found:** the planner was a 0.5.33 price list. The `decode_parallel` anchor timed the output being freed (44 ms of 194), so its savings read a quarter too large in ms (percentages hardly moved); first touch was priced as per-row work; 0.294 ns/row for wiring is a paper estimate, not a measurement; the streaming reader has 6 workers, not 8. Fresh `decode_parallel` forecast error +40.4% to +6.5%, nothing fitted to it.
**What changed:** two release profiles in `plan.py` (`0.5.33` reproduces every record; `0.5.35` is the `predict` default), provenance with invalidation checks, `boundaries` and `provenance` commands. No `src/` change, no i9 run, no verdict edited.
**What's next:** new pricing scripts pass `release="0.5.35"`. The debt that retires most stale flags: one `stage-counters-i9` run at v0.5.35 with the output moved out of the timer (journal, debt 1).
**Caveats:** 0.5.35 stage prices are still mostly 0.5.33 measurements (`STALE PRICE` says which); the 10-thread long-visit and first-touch prices are derived from 1-thread ones; non-Open prices are unvalidated on 0.5.35.
**Incidents:** none
**Utility:** 2 | candidate screening stops crediting saved first touch, freed output and shipped kernels.
