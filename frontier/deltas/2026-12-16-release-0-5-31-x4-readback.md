claim: release-0-5-31
by: claude
outcome: partial
verdict: pinned run measured the pool on both sides at 10 threads; unrestricted rerun queued
evidence: bench-release-decode-parallel-x4 at c6819793deed, attempt 20261216T154338Z, bundle release-scaling/decode-parallel-20261216T154346Z sha256 b20dd5a7c136 at evidence 52ed42b2

First released-version Wikidata ×4 comparison of the tagged 0.5.31 against 0.5.30 (`mibz2-whole`, each release's own `ab`, the complete public `decode_parallel` returning one Vec, 12 paired rounds, 838,800,784 output bytes), run at 4, 10 and 20 threads. It was pinned to cores 0-9 with a held spinner, the plain release recipe's placement.

| ×4 | 0.5.31 / 0.5.30 API | wall | CPU | route (newer / older) |
|---|---|---|---|---|
| 4T | 1.0005 | 0.999 | 0.997 | pool / pool |
| 10T | 1.0151 [1.0018, 1.0286], 3.945 vs 4.004 GB/s | 0.997 [0.987, 1.007] | 0.991 | pool / pool |
| 20T | 0.9422 [0.9261, 0.9585], 0.1701 vs 0.1792 s | 0.964 | 0.870 | direct / pool |

The 10-thread pair is not the direct-placement comparison: 0.5.31 chooses direct contiguous placement only on the unrestricted i9 cell (`pool_workers_here`), and the pinned run showed the pool's `mibz2-N` workers on both sides. At 20 threads the affinity covers every CPU, 0.5.31 took the direct route (unnamed workers) and was 5.8% faster on API time at 4.93 GB/s with 13% less CPU than 0.5.30. The unrestricted 10-thread ×4 figure remains the transfer screen's 184.06 → 172.30 ms (4.557 → 4.868 GB/s). Route is inferred from observed thread names (`release_scaling.py route`).

Next: the x4 recipe runs `--unpinned` and records each cell's route (#3570); once it lands, queue `bench-release-decode-parallel-x4` again for v0.5.31 against v0.5.30 at 10 and 20 threads.

incidents: none
