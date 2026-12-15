claim: release-envelope-queue
by: codex
outcome: done
evidence: origin/evidence:release-envelope/run-20261212T172614Z.tar.gz (77a037e2f31c48a332219e878249d74db1e8d456, SHA-256 ad184b5bc363ae627a384d3855dbcf61efd41f1500c3c3819a0065d2f79dc560), receipts/bench-release-envelope/20261212T172609Z-5e3463ed3c05/
verdict: VALID. Exposure supported, transport true, credit mediation true. The much slower narrow window magnifies the effect. No adoption. Original sentinel STOP unchanged.

Paid i9-10900K, eight lazy workers. Pinned Wikidata ×4, 838,800,784 bytes. #3084 exact glider-physical head 5e3463ed3c05f139a480bd7fcece23754974214d, positive independent review 6313895467. #3099 green to independent acquisition 64m06s. Released integration 17:22:35 UTC, fresh ordinary hold 17:22:54. Signal 49003475095, queue #3105 merged 17:25:47. One attempt 17:26:09–17:27:55 UTC. Started 22s after queue, ran 106s. Remove row, retire exact tag, no retry.

Verified receipts, successful exit, archive, size 2,816,577, SHA-256 and sidecar, commit, clean host, toolchain, input, reference, distinct builds, 72 rows including 8 initial parity checks. All timed cells engaged correctly. 1,724 blocks, exact fold 2207528678264994632, T toured 932 blocks with 106,270,324 visits. Package medians 45–48.5 °C. Frozen [rule](../../research/composition-probes/release-envelope/PHYSICAL.md) and offline score reproduced byte for byte with `python3 -B research/composition-probes/release-envelope/physical.py score EXTRACTED`.

Twelve paid rounds. Medians [sorted 3rd,10th]. Time in ms, CPU in core-ms, process VmHWM in KiB, peak single tape capacity in bytes. Gaps to 83.8801 ms.

| Cell | Elapsed | CPU | VmHWM | Tape | Gap |
|---|---:|---:|---:|---:|---:|
| C32 | 157.243 [156.491,165.192] | 1340 | 116758 | 0 | 73.363 |
| T32 | 156.433 [154.919,161.014] | 1215 | 127668 | 1990144 | 72.552 |
| C8 | 328.657 [312.720,348.611] | 1340 | 105320 | 0 | 244.776 |
| T8 | 294.561 [288.905,312.136] | 1180 | 116908 | 1982720 | 210.681 |

| Paired contrast | Elapsed saved | CPU saved |
|---|---:|---:|
| C32 − T32 | 0.834 [−3.393,2.907] | 130 [80,150] |
| C8 − T8 | 26.125 [10.516,42.888] | 150 [80,190] |
| Narrow minus wide saving | 24.202 [10.990,39.980] | |

[Separate traces and new questions](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1730-physical-credits.md). The paired forced-wait reduction at eight places is 27.357 ms against a traced saving of 27.843 ms. Trace ratios 0.974–1.004. No DRAM measurements in this experiment.

Utility: 3 | A real change in the elapsed value of the same worker algorithm, under a change in which scan can start next.
