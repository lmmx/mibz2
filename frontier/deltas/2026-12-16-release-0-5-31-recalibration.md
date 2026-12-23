claim: release-0-5-31
by: claude
outcome: partial
evidence: [sweep](https://github.com/lmmx/mibz2/blob/b3891c1f37c3da0a51fc68f7d6f6066f5ffb2dde/recalibrate-0531/run-20261216T010208Z.tar.gz), [registration](https://github.com/lmmx/mibz2/blob/a44c946032a794337b8b4367319d8243d545ed11/docs/journal/2026-12-16-recalibration-0531-registration.md), #3539 #3542

# Keep the shipped plan after section 5c

The i9-10900K attempt 20261216T010203Z-a44c946032a7 ended with exit 0 at 02:05:08Z. The archive's SHA-256, recomputed from the downloaded file, equals its sidecar and the evidence receipt: d8ad99d54b9a332f5a9a27c7ca3f44ecba50142085a66524eb5037e53b807faf (evidence commit b3891c1f37c3da0a51fc68f7d6f6066f5ffb2dde). The bundle records runner a44c946032a794337b8b4367319d8243d545ed11 and the pin 6c86a9648a027c5ef7c033a6648f069cf6577511 (src, Cargo.toml, Cargo.lock and .github/ci_scope.py equal the pin's). Rust and Cargo 1.99.1.

I replayed the three frozen two_arm.py calls (pinned with hold-max 9, unpinned, dispatch) at the runner commit over the bundle's records and env. All three verdict files reproduced byte for byte. Twelve paired rounds, Wikidata x4 with text and random guards, Holm alpha 0.025 per family. No family void.

- Pinned 4, 6, 8, 10 threads, 648 rows: all 14 NOT ADOPTED.
- Unpinned 4, 6, 8, 10, 12, 16, 20, 1,152 rows: all 25 NOT ADOPTED.
- In-memory versus forced streaming, unpinned 10, 12, 16, 20, 288 rows: all four NOT ADOPTED. Forced streaming is slower on Wikidata x4 at every width (1.0867 [1.0449, 1.1303] at 10, 1.0755, 1.1035, 1.1024) and on random, and faster on text at 10, 16 and 20 only with memory 1.14 to 1.16 of the reference.

Unpinned 10 threads, the cell the direct placement changes (reference lazy 8/32): the nearest neighbour 7/28 is 1.0012 [0.9548, 1.0498] on Wikidata x4 (inconclusive) and 0.9033 on text (faster, memory 0.899); 9/36 is 1.0342 and 10/40 is 1.0540 on Wikidata. No neighbouring count wins the primary Wikidata x4 family, so the shipped trims stay. The text gain at lower counts is a reported trade-off, not an adoption (the frozen rule requires the Wikidata gain family to reject).

The pre-data prediction of no adoption held. No MONODROMY prediction was made. This sweep varies worker counts of the streaming decoder arms against the shipped trims; the direct placement itself was measured by the #3486 screen (Wikidata x4 10 threads 184.06 to 172.30 ms), whose guarded choice is revisited if either route's cost changes. No retune, no C6 adoption, no new unsafe.

Next: edit the single bench-release-preflight row for the candidate against py-0.5.30 (peeled 93b115bb4d762c13f052dc874b8626c327c4bd72), signal it once, and read it back. Publication remains blocked until `bench/release_preflight.py` verifies exact-pin evidence.
