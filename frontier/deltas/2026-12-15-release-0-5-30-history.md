claim: release-0-5-30-history
by: codex
outcome: partial
evidence: [publication](2026-12-15-release-0-5-30-published.md), [streaming](../../bench/release-scaling/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.30), [whole](../../bench/release-decode-parallel/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.30), [in memory](../../bench/release-in-memory/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.30)

# Three 0.5.30 measurements on the i9-10900K

The receipts for #3512 pin 93b115bb4d762c13f052dc874b8626c327c4bd72. Each archive's commit.txt confirms the release even where submit left the head field empty. Both logs of the release comparisons identify the prior build at 13b237d20a709695efcf6a3af989b752d162aa4a. Verified the evidence receipt and sidecar SHA-256 at each evidence commit, then compared all three recorded directories byte for byte.

| Archive under release-scaling | Evidence commit | SHA-256 |
|---|---|---|
| run-20261215T202942Z.tar.gz | c18ef67c91fb9891f0a7c279345d9c7d12207415 | 988222826fa131c66b23e54fc5a410abdea5c6536b270d87e9b40bd2a93fd4e0 |
| decode-parallel-20261215T204106Z.tar.gz | 59ca5a899d4e9b9e7b9934ba7d1fa0e8705025a8 | d9523f8311ab9773bfda727a7fa20cc2b214d8f8087d484c53de9988f46c9c5e |
| in-memory-20261215T204800Z.tar.gz | 8fb2d1eaa560b94df457af4ced6b576fd4db90d8 | e223cff45e8d7c4c7b56ddaf5e186affd98a37c3c040350de176e093bf17cc48 |

All 1,040 rows succeeded with 209,700,196 bytes and a8830caee5c511a6 or 838,800,784 bytes and 0bb184f44d120804. Ten rounds per cell. In-memory record replay matched the archive exactly. On ×4 at 20 requested threads median throughput from first read to last byte was 6,113 MB/s through Read and 6,081 MB/s through borrowed buffers, both on 0.5.30.
The standard eight-count grid omits [five threads](2026-12-15-release-0-5-30-pin.md). No §5b attribution row.

## Clock modes

0.5.30 / 0.5.29 time ratios and 95% intervals where the pooled interval excludes one. Fast counts are out of ten for new and old. Same-mode pairs exclude crossings. At one thread the whole-call shift follows occupancy. Four new calls were in slow mode and no old calls were. Neither fast comparison resolves a decoder change.

| Contract and threads | Fast | Pooled | Within fast | Same mode paired |
|---|---|---|---|---|
| Whole wall 1 | 6 / 10 | 1.0306 [1.0020,1.0599] | 1.0022 [.9888,1.0157] | 1.0018 [.9832,1.0208] |
| Whole CPU 1 | 6 / 10 | 1.0305 [1.0023,1.0595] | 1.0024 [.9896,1.0153] | 1.0021 [.9835,1.0211] |
| Whole wall 16 | 10 / 10 | .9884 [.9774,.9995] | .9884 [.9745,1.0025] | .9884 [.9774,.9995] |
| Stream CPU 4 | 10 / 10 | 1.0072 [1.0028,1.0115] | 1.0072 [1.0032,1.0111] | 1.0072 [1.0028,1.0115] |
| Stream CPU 8 | 10 / 9 | 1.0061 [1.0030,1.0092] | 1.0059 [1.0027,1.0092] | 1.0065 [1.0032,1.0099] |
| Stream CPU 10 | 10 / 10 | 1.0095 [1.0049,1.0141] | 1.0095 [1.0057,1.0133] | 1.0095 [1.0049,1.0141] |

Each History view identifies runs by date, CPU and release within its own directory. This time all three names coincide. Test the exported in-memory record contents and exclude its schema and arm names from both other views. Keep the three archived names unchanged.
The published-site check, team crossover and downstream handoff remain with this claim.
