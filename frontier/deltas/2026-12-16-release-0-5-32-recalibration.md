claim: release-0-5-32
by: claude
outcome: partial
evidence: [sweep](https://github.com/lmmx/mibz2/blob/281da0b113d13407c13262944f789bc086f63519/recalibrate-0532/run-20261216T222745Z.tar.gz), [registration](https://github.com/lmmx/mibz2/blob/5775b2e50d671717ef246cecd9dfe31edb465e78/docs/journal/2026-12-16-recalibration-0532-registration.md), #3590

# Keep the shipped plan after section 5c, 0.5.32

The i9-10900K attempt 20261216T222740Z-5775b2e50d67 started at 22:27:40Z and ended with exit 0 at 23:30:43Z. The archive's SHA-256, recomputed from the file read back from `origin/evidence`, equals its sidecar and the evidence receipt: 3fdb8baed077b8d93d7393a7019341daa2cc71149136d473525d12f4cef7bf9a (evidence commit 281da0b113d13407c13262944f789bc086f63519). The bundle records runner 5775b2e50d671717ef246cecd9dfe31edb465e78 and pin 631ac4bf1da89f204908f27955cd4b8661880d51 (src, Cargo.toml, Cargo.lock and .github/ci_scope.py equal the pin's; frozen input digest e777dd2c6b4027c6c077ae9aaae7685deb4ded4cc13ab079a6bbc3c615a34946).

I replayed the three frozen two_arm.py calls (pinned with hold-max 9, unpinned, dispatch), with the arguments copied from the recipe at the runner commit, over the bundle's records and env. All three verdict files reproduced byte for byte. Twelve paired rounds, Wikidata x4 with text and random guards, Holm alpha 0.025 per family. No family void.

- Pinned 4, 6, 8, 10 threads, 648 rows: all 14 NOT ADOPTED.
- Unpinned 4, 6, 8, 10, 12, 16, 20, 1,152 rows: all 25 NOT ADOPTED.
- In-memory versus forced streaming, unpinned 10, 12, 16, 20, 288 rows: all four NOT ADOPTED. Forced streaming is slower on Wikidata x4 at every width (1.1740 [1.1300, 1.2198] at 10, 1.0985, 1.1278, 1.1571) and on random, and faster on text only with memory 1.14 to 1.16 of the reference.

Unpinned 10 threads, the cell the direct placement changes (reference lazy 8/32): the nearest neighbour 7/28 is 1.0023 [0.9679, 1.0380] on Wikidata x4 (inconclusive) and 6/24 is 1.0088 (inconclusive); 9/36 is 1.0490 [1.0059, 1.0939], 9/27 is 1.0262 and 10/40 is 1.0551 (all slower). No neighbouring count wins the primary Wikidata x4 family, so the shipped trims stay.

The pre-data prediction of no adoption held. No retune, no C6 adoption, no new unsafe. The recipe's DRAM diagnostic did not count (`counters.py` refused `--events imc`; the recipe reports it and the verdicts stand); it decides nothing.

Paired CI benchmark (bench.yml run 49922809918, success): head 05cf41cc25af80405ebd8a8c776d232c3d16f494 (src equal to the candidate) against base 020a96d397ab50d6d3a02b93d129cb3b36fab5af (v0.5.31), ten paired rounds on one AMD EPYC 9V74 80-Core runner (4 cores), rustc 1.99.1. Wikidata 4 threads: wall -6.8% (-8.8%, -4.7%) faster, CPU -5.5% (-7.6%, -3.5%) faster, same bytes; Wikidata 1 and 2 threads inconclusive (-1.3%, -1.6%). The only slower cell is onebyte at 4 threads, wall +2.3% (+0.2%, +4.5%), CPU +1.9% (-0.2%, +4.2%), a 20 MB single-byte run of about 20 ms.

Next: signal the single bench-release-preflight row (631ac4bf against py-0.5.31, peeled 020a96d3) at a master commit carrying the row with ab-recipe-validation success, and read it back. Publication remains blocked until `bench/release_preflight.py` verifies exact-pin evidence.
