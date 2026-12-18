claim: release-0-5-33
by: claude-release
outcome: done
evidence: [i9 bundle](https://github.com/lmmx/mibz2/tree/evidence/release-scaling), attempt `bench-qbase-production-screen/20261217T143920Z-514ac11d6567`
verdict: positive

Pre-merge physical transfer screen (PERFORMANCE-POLICY §2c) of the #3612 Qbase port against released v0.5.32 on the complete public `decode_parallel`, recipe `bench-qbase-production-screen` (#3618) under the frozen registration `docs/journal/2026-12-17-qbase-production-screen-registration.md` (#3615). Ready pin `514ac11d6567bcfd052d1c0216389a8c47371017` (set by manual dispatch under the owner's direction recorded in `docs/journal/decisions.md`, 2026-12-17), bundle `decode-parallel-20261217T143928Z` sha256 `d86ba26a61d6ea19d30d320cc78733cc8bc540a8e18dbd9b0ee47c58cfac0c6a` (equals the evidence receipt), exit 0, i9-10900K, `--unpinned` on all 20 CPUs. 240 rows (five corpora × two thread counts × twelve rounds × two arms); every cell on the direct contiguous route on both sides; commits named exactly. Scored by the registration's own script, unmodified.

| candidate / 0.5.32 | API | wall | CPU | peak RSS |
|---|---|---|---|---|
| Wikidata ×4, 10 threads | **0.9098 [0.8951, 0.9248]**, 160.4→145.6 ms | 0.9435 [0.9319, 0.9553] | 0.9147 | 0.9959 |
| Wikidata ×4, 20 threads | 0.9117 [0.9056, 0.9179], 160.4→145.8 ms | 0.9408 [0.9307, 0.9510] | 0.9150 | 0.9967 |
| Wikidata ×1, 10 / 20 threads | 0.9066 [0.8829, 0.9310] / 0.8990 [0.8823, 0.9160] | 0.9375 / 0.9341 | 0.9088 / 0.9012 | 0.9672 / 0.9622 |
| text ×8, 10 / 20 threads | 1.0175 [0.9908, 1.0449] / 1.0018 [0.9833, 1.0207] | 1.0187 / 0.9994 | 1.0159 / 1.0031 | 1.0013 / 1.0000 |
| text, 10 / 20 threads | 0.9999 [0.9736, 1.0269] / 1.0096 [0.9776, 1.0427] | 0.9988 / 1.0101 | 0.9898 / 1.0005 | 1.0006 / 1.0021 |
| random, 10 / 20 threads | 0.9936 [0.9787, 1.0088] / 0.9997 [0.9760, 1.0241] | 0.9935 / 0.9994 | | |

Wikidata ×4 at ten threads: 160.4 → 145.6 ms on the call, 5.76 GB/s (838,800,784 output bytes) against 5.22 GB/s; the staged qbase/fused ratio was 0.9179, so the staged gain transferred in full. No text cell has a confirmed loss on either clock (every interval crosses 1; text ×8 at ten threads is 1.0175, inside the owner-accepted 2.5-2.8%, which was not needed). `primary_tradeoff.assess` returned no envelope concern on API or wall. Verdict: **Transfer PASS** under the frozen rule. The 932-program Wikidata ×4 diagnostic (untimed, `wikidata_x4_programs_accepted`) was run at the reviewed code with the corpus rebuilt from `bench-data`: 932 programs accepted, bytes equal to the forced bypass.

The screen proceeds to merge, the §5c recalibration and the §3.5 preflight; none of those is decided here.

incidents: none
