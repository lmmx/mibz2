claim: decoder-composition--walk-phase-admission
by: claude
outcome: done
evidence: research/composition-probes/walk-phase-admission/README.md, research/composition-probes/walk-phase-admission/results/bound.txt, origin/evidence a2850cc6 (distillate-i9/run-20261218T105848Z.tar.gz, SHA-256 b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e, m2 and m3)
verdict: STOP (bound from returned evidence; no build or spend)

**What was asked:** whether the projected-ideas survivor b1, admitting at most *k* of ten workers to Open's settled walk at once, has room to pay on the i9, judged before building it.

**What I found:** it does not. Today's `bench-distillate-i9` bundle already holds both inputs. Under synthetic load the L3 gets much dearer: with nine busy cores the 2 MiB chase is 2.23× its idle latency, while DRAM moves 1.12×. But the walk inside the real ten-worker pool costs only 1.13× its one-worker time: 94.2 against 83.4 core-ms over Wikidata's 233 Open blocks (minimum per block; medians 110.6 against 86.0).

That excess is all a walk gate could recover, even if it were perfect and free. On ×4 it comes to 43–98 core-ms, 2.8–6.5% of qbase's 1513 in-API core-ms, or 4.4–10.0 ms of the 146.76 ms call. The nearest phase gate already measured, `staggered-phase-pool` (dead end 145), cost 1.12× wall because parked state was evicted and reread. A walk gate parks a constructed block at the same kind of boundary.

The probe-to-walk gap is the finding worth keeping. The walk's eight lanes and prefetches keep enough loads in flight that a slower L3 barely lengthens it; read linearly, about a tenth of its solo time is exposed. The pool's real concurrency, not nine saturating chasers, sets its L3 load.

**What changed:** new research/composition-probes/walk-phase-admission/ (bound.py, a standard-library reader of the bundle, its output and a README); a dead-ends row. No src/, queue, i9 or release change. The bundle's readback and scoring remain cache-distillate's.

**What's next:** nothing for b1. The m2 curve makes per-byte L3 traffic dearer at ten workers, which favours the destination survivors already held (c1 `consume-in-worker-cache`, b6 `fill-free-construction`) over any scheduling of the walk.

**Caveats:** m3 times the OpenCells route's walk; transfer to the qbase deferred tour's chase (8% of work in the 17 December ledger) is assumed, which bounds a chase-only gate lower still. One run, Wikidata only; the core-ms total is from the #3604 samples, not this run.

**Incidents:** none

**Utility:** 2 | Closes a provisional survivor before any Rust or i9 time is spent, and records that the walk's in-pool L3 exposure is about a tenth of what the latency probe alone would suggest.
