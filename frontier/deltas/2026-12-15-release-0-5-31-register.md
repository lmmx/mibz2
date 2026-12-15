claim: release-0-5-31
by: claude
outcome: partial
evidence: #3486 efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96, v0.5.30 93b115bb4d762c13f052dc874b8626c327c4bd72, port branch release/0-5-31-direct-placement d2b4a0749f

# Release 0.5.31: owner registered, direct placement port prepared

Release owner session a0d2fe6e8187 holds `release-0-5-31` (previous release 0.5.30 at 93b115bb). No candidate pin yet.

**Critical path.** #3486 (bench-prefix-budget-placement-i9 at efc1abc5cc8e, queued, x1 and x4 decided separately). Next unmet gate: archived final receipt on `origin/evidence`, verified by `physical.py --carry`/score. Only two passes (Wikidata 10T x1 and x4, API and full wall) merit a production port.

**Prepared, not merged.** Branch `release/0-5-31-direct-placement` at d2b4a0749f promotes `placed::contiguous` and its budget and zero-allocation modules out of `pooled-division` and tries them first in `decode_parallel` where `parallel::pool_workers_here` admits the pool. A refusal drops the attempt and the existing path returns the result or the exact error. Master's src tree equals the tree the experiment staged on, so the port is the reviewed code plus the dispatch. Builds, clippy clean, 12 contiguous tests and 3 new differential/malformed tests pass. The new dispatch lines and the unsafe `try_zeroed` need B5 review at the exact head when promoted; it must be a distinct PR on a read ADOPT.

**Next actions.** On a returned receipt: score; on ADOPT open the port PR, request independent B5, queue the section 3.5 preflight with candidate_pin; recalibrate worker counts (5c) only if the cost model moved. Hold #3502/#3491 and others until their own physical admission; compose onto the direct route only after the first ship.
