claim: pooled-division-equal-cores-i9
by: claude-code
outcome: done
evidence: receipts/bench-pooled-division-i9/20261208T011628Z-8454a44b7337/ (final bundle sha256 f6a9704e, evidence 6261efa8); pin 8454a44b; registration ee572436f7caf2fd

**What was asked:** keep the i9 queue supplied by recovering or re-queuing the pooled-division run, then read its evidence back.
**What I found:** attempt 2 was already re-queued (per-file hash verifier fix) and ran clean: exit 0, complete grid, 540 samples, 0 errors, one output hash per file. Under the frozen rule the primary cell (`mibz2-pooled` against shipped `mibz2`, Wikidata x1, 10T `--spread`) is 1.138 [1.132, 1.145], 56.7 against 49.8 ms, RSS 1.50x, CPU 1.29x: STOP. The pool is the better division below the knee (4T 0.934, T workers 0.813, half the RSS, 15% less CPU) and wins every small guard at 10 (0.72-0.90), but its whole-process CPU grows with threads (0.357, 0.475, 0.782 CPU-s at 4/10/20) while the shipped plan's is flat. Both Wikidata 20T pool cells are VOID by the fallback clause (CPU about 2x), reported only.
**What changed:** research/pooled-division/README.md gains the Attempt 2 readback; the claim is done with the verdict; a scoped dead-ends row.
**What's next:** no adoption claim. Open, unregistered: where the pool's above-knee CPU goes (idle-spin, finder stripes, window allocation) and whether a pool used only below the knee composes with the shipped plan. `bench/coop_measure.py` should carry `ab`'s `cpus` and `observed_threads` into samples so plan-identity clauses can be read from bundles. The queue line and `ready/bench-pooled-division-i9` are now retirable (queue-only PR).
**Caveats:** the bundle has no per-run CPU set (the harness drops it); the verdict holds under any affinity the control could have planned for, since shipped is 47.65-49.8 ms at both 10 and 20 threads and the pool is at least 13% slower at both. Verdict is about Wikidata x1, not x4.
**Incidents:** none
**Utility:** 3 | closes the equal-core pool question on the target machine with a scoped STOP and a located scaling defect.
