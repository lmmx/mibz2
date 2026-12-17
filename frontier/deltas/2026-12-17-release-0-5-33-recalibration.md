claim: release-0-5-33
by: claude
outcome: partial
evidence: [sweep](https://github.com/lmmx/mibz2/blob/2edd86fa6f5326e561a114ee3c03373a0d3db76c/recalibrate-0533/run-20261217T160118Z.tar.gz), [registration](../../docs/journal/2026-12-17-recalibration-0533-registration.md), [screen](2026-12-17-qbase-production-screen-readback.md), CI bench run 50092108536

# Keep the shipped plan after section 5c, 0.5.33

The i9-10900K attempt 20261217T160113Z-f49c30fab1ec started at 16:01:13Z and ended with exit 0 at 17:04:35Z. The archive's SHA-256, recomputed from the file read back from `origin/evidence`, equals the evidence receipt: cf73d78f3c8506f3af85cdbdd7a876fc00769c323aa937975826a62e611ddf82 (evidence commit 2edd86fa6f5326e561a114ee3c03373a0d3db76c). The bundle records runner f49c30fab1ecfbb9b30e69b96be99b070da2b29d and pin c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b (src, Cargo.toml, Cargo.lock and .github/ci_scope.py equal the pin's).

I replayed the three frozen two_arm.py calls (pinned with hold-max 9, unpinned, dispatch), with the arguments copied from the recipe at the runner commit, over the bundle's records and env. All three verdict files reproduced byte for byte. Twelve paired rounds, Wikidata x4 with text and random guards, Holm alpha 0.025 per family.

- Pinned 4, 6, 8, 10 threads, 648 rows: all 14 NOT ADOPTED.
- Unpinned 4, 6, 8, 10, 12, 16, 20, 1,152 rows: all 25 NOT ADOPTED.
- In-memory versus forced streaming, unpinned 10, 12, 16, 20, 288 rows: all four NOT ADOPTED.

All 43 decisions are NOT ADOPTED; the shipped plan stays. At unpinned 10 threads, the cell the deferred tour changes, the nearest neighbour 7/28 is 0.9903 [0.9691, 1.0120] on Wikidata x4 (inconclusive) against the shipped 8/32; 6/24, 9/36, 9/27 and 10/40 are slower (1.0238, 1.0492 inconclusive, 1.0336, 1.0477). No retune, no C6 adoption, no new unsafe. The recipe's DRAM diagnostic did not count (`counters.py` refused `--events imc`; the recipe reports it and the verdicts stand); it decides nothing.

Paired CI benchmark (bench.yml run 50092108536, success): head f49c30fab1ecfbb9b30e69b96be99b070da2b29d (src equal to the candidate c85b6d2c5c) against base 5d90372e61ac18445aeae3bed08ead16aebf898e (v0.5.32), ten paired rounds on one AMD EPYC 7763 runner (4 cores), rustc 1.99.1. Same bytes on every corpus. The report's assessment is no change detected at this precision: Wikidata wall 1 thread +1.3% (-2.3%, +5.0%), 2 threads -0.3% (-1.5%, +0.8%), 4 threads +0.1% (-1.8%, +2.0%). The 4-core runner cannot show the many-core effect; the physical screen is the performance evidence. Its single-CPU stage table, reported beside and not part of the judged figures, does show the new work: MTF + RLE2 +5.1% (+4.7%, +5.6%) and the stage total +1.8% (+1.5%, +2.1%) of the pinned single-CPU decode.

Next: the single bench-release-preflight row (c85b6d2c5c against v0.5.32, ready pin f49c30fab1ec).
