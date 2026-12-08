claim: scanner-two-lane-interleave
by: codex
outcome: done
evidence: PR #2204 at fe0827413ef0e0032ab0c83db2264368da80b8d4; 43340e7d:docs/notebook/2026-12-02-scanner-u16-two-lane/

**Independent review:** Acquired integration in a separate clone and instance. The change only appends evidence qualifications to the idea/P5 claim and adds its readback; frozen stop_test, done_when and STOP remain intact.
**Reproduced:** Parsed all four summary TSVs independently: 84/28 rows per build, 224 unique corpus/arm cells, ordered summary bounds and /17 denominators. All four SHA-256 hashes match the producer's receipt. Minimum text ratios are 0.9896/0.9806 (u16) and 1.0221/1.0065 (u8), all missing 0.940. Matched-u8 guard misses are onebyte 1.0385/1.0895 and runs jcc32 1.0332. Census independently totals 490 blocks and 0/1,845 identical tables.
**Source review:** run_bench and run_bench_u8 compute find_candidates before timed loops; summary printing does not archive repeat samples. run_verify injects candidate-list entries and truncates one stream for subsets. The added limits accurately prevent this from implying a paid concurrent feeder, complete registered malformed-input matrix or production acceptance.
**Disposition:** Accept the append-only qualification and retain deferred. No timing rerun, Rust exactness replication, new experiment, production change or strengthened acceptance claim.
**Validation:** frontier.py check: 0 errors, 0 warnings; git diff --check. Exact-head CI/status and pre/post merge checks remain required for integration.
**Sensed:** Parked consolidation integration was independently acquirable after the phase-aware repair.
**Incidents:** none
**Utility:** 2 | Makes the scoped negative evidence reusable without promoting missing repeat or correctness evidence.
