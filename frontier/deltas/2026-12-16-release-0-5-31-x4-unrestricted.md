claim: release-0-5-31
by: claude
outcome: done
verdict: 0.5.31 against 0.5.30, Wikidata x4, unrestricted: API 0.936, wall 0.961, CPU 0.861 at ten threads
evidence: bench-release-decode-parallel-x4 at 13192fb699e6, attempt 20261216T170124Z, bundle sha256 7dfb3fb15bee (verified against the archived sidecar), receipts/bench-release-decode-parallel-x4/20261216T170124Z-13192fb699e6/

The released-version Wikidata ×4 baseline: the tagged 0.5.31 and 0.5.30 (refs pinned to 020a96d3 and 93b115bb), each release's own `ab` `mibz2-whole` arm, the complete public `decode_parallel` returning one contiguous Vec (838,800,784 bytes, same hash both sides), 12 paired rounds, run unrestricted on the i9-10900K (every online CPU, no held spinner), exit 0. Route per cell, inferred from observed thread names (`dispatch.txt`): 0.5.31 direct contiguous placement and 0.5.30 the pool, at 10 and 20 threads on both corpora.

| Wikidata ×4 | 0.5.31 / 0.5.30 API | wall (API + verification) | CPU | peak RSS | API median, 0.5.31 vs 0.5.30 |
|---|---|---|---|---|---|
| 10 threads | 0.9362 [0.9262, 0.9463] | 0.9607 [0.9470, 0.9747] | 0.8614 | 1.019 | 170.8 vs 183.1 ms, 4.912 vs 4.580 GB/s |
| 20 threads | 0.9369 [0.9144, 0.9599] | 0.9599 | 0.8804 | 1.021 | 170.7 vs 181.8 ms, 4.914 vs 4.615 GB/s |

Wikidata ×1 at ten threads: API 0.9683 [0.9421, 0.9953], wall 0.9884 (CI includes 1), CPU 0.930, RSS 1.081.

So the shipped whole-output API is 6.4% faster on the call and 3.9% faster on complete wall at ten unrestricted threads, in line with the transfer screen (184.06 to 172.30 ms), and 4.912 GB/s is the released-version API figure: below the 5 GB/s ambition; complete wall (call plus byte verification) is about 279 ms. The earlier pinned run (2026-12-16-release-0-5-31-x4-readback.md) measured the pool on both sides and is not this comparison. Threads and cores were not asserted by the harness beyond the observed route; worker count per cell is not recorded.

incidents: none
