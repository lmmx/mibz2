claim: release-0-5-31
by: claude
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](https://github.com/lmmx/mibz2/blob/5adc943b8a9bcfe0cc556ce2f6be0dc9c6a7fca7/release-preflight/20261216T024530Z.tar.gz), [recalibration](2026-12-16-release-0-5-31-recalibration.md), [CI and bench](2026-12-16-release-0-5-31-ci-bench.md), [direct-placement screen](2026-12-15-release-0-5-31-direct-placement-screen.md)

# 0.5.31 physical release gate

- `preflight_candidate`: `6c86a9648a027c5ef7c033a6648f069cf6577511`
- `preflight_base`: `93b115bb4d762c13f052dc874b8626c327c4bd72`
- `preflight_evidence_commit`: `5adc943b8a9bcfe0cc556ce2f6be0dc9c6a7fca7`
- `preflight_bundle`: `release-preflight/20261216T024530Z.tar.gz`
- `preflight_sha256`: `f5d72eb1f83f864a6377b1cd3d3eb6a69f170a89174cd0bdb557eaecf688a099`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `a44c946032a794337b8b4367319d8243d545ed11`
- `preflight_recalibration_evidence`: `b3891c1f37c3da0a51fc68f7d6f6066f5ffb2dde recalibrate-0531/run-20261216T010208Z.tar.gz (sha256 d8ad99d54b9a332f5a9a27c7ca3f44ecba50142085a66524eb5037e53b807faf), no adoption in 43 decisions; the shipped plan is retained`

The i9-10900K ran the pinned candidate against py-0.5.30 from
02:45:24Z to 03:13:22Z. The archive matches its sidecar and the
receipt, and replaying the frozen judge returned VALID PASS.

Wikidata (regular corpus) wall, candidate over base with 95% interval:
8T 0.9858 [0.9745, 0.9972], 10T 0.9859 [0.9749, 0.9971] (CPU 0.9852,
RSS -0.8 MB). 1T, 2T, 4T, 12T, 16T and 20T intervals include one
(0.9985, 0.9952, 0.9953, 0.9719, 1.0077, 1.0047). Text, random,
records, pattern, runs and onebyte show no loss.

Scope of this measurement: the preflight grid is the regular
Wikidata corpus, not x4, and wall includes read and hash costs, so
its 1.4% gain at 8T and 10T is a different boundary from API time.
The x4 evidence for the direct placement is the
[physical screen](2026-12-15-release-0-5-31-direct-placement-screen.md):
API 184.06 -> 172.30 ms (ratio 0.9357, 16/16 pairs), wall 0.9673,
4.557 -> 4.868 GB/s, on ten unpinned threads. There is no
preflight-grid x4 measurement; the post-release scaling run is the
place to add one.
