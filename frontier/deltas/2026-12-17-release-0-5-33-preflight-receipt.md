claim: release-0-5-33
by: claude
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](https://github.com/lmmx/mibz2/blob/0803dd6862d714917c8b9f061df8b3037768599c/release-preflight/20261217T170931Z.tar.gz), [recalibration and CI bench](2026-12-17-release-0-5-33-recalibration.md), [production screen](2026-12-17-qbase-production-screen-readback.md)

# 0.5.33 physical release gate

- `preflight_candidate`: `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b`
- `preflight_base`: `5d90372e61ac18445aeae3bed08ead16aebf898e`
- `preflight_evidence_commit`: `0803dd6862d714917c8b9f061df8b3037768599c`
- `preflight_bundle`: `release-preflight/20261217T170931Z.tar.gz`
- `preflight_sha256`: `30486ef20a24ae421eb415c78d2f9cf7fd28ff34a89fdac57e5724108c6e9992`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `f49c30fab1ecfbb9b30e69b96be99b070da2b29d`
- `preflight_recalibration_evidence`: `2edd86fa6f5326e561a114ee3c03373a0d3db76c recalibrate-0533/run-20261217T160118Z.tar.gz (sha256 cf73d78f3c8506f3af85cdbdd7a876fc00769c323aa937975826a62e611ddf82), no adoption in 43 decisions; the shipped plan is retained`

The i9-10900K ran the pinned candidate against v0.5.32 (attempt 20261217T170925Z-f49c30fab1ec, ready pin f49c30fa, 17:09:25Z to 17:37:34Z, exit 0). The archive's SHA-256, recomputed from the file read back from origin/evidence, equals its sidecar and the evidence receipt, and replaying the frozen judge (`release_preflight.py judge --candidate c85b6d2c5c5f --base 5d90372e61ac`) returned VALID PASS: no problems, regressions, recovery, secondary or memory failures, and byte parity holds.

Wikidata (regular corpus, not x4) wall, candidate over base with 95% interval: 1T 1.0008 [0.9853, 1.0165], 2T 0.9959 [0.9752, 1.0171], 4T 1.0159 [0.9940, 1.0383], 8T 1.0094 [0.9956, 1.0235], 10T 0.9969 [0.9884, 1.0055], 12T 0.9861 [0.9521, 1.0212], 16T 1.0037 [0.9656, 1.0432], 20T 0.9714 [0.9297, 1.0150]. Every interval includes one, so there is no loss and no confirmed gain on this grid. Text wall at 8T 0.9944 [0.9725, 1.0167] and 20T 1.0162 [0.9794, 1.0542]; no corpus has an interval wholly above one at any judged thread count. RSS ratios stay within 1.0206.

Scope of this measurement: the preflight grid is the regular Wikidata corpus, not x4, and its wall time includes read and hash costs of the whole process, so the whole-output API gain on the 4x corpus is not visible in it. That gain is the production screen's (bundle d86ba26a61d6: Wikidata x4 API 0.9098 [0.8951, 0.9248] at ten unpinned threads, 0.9117 at twenty; text x8 1.0175 [0.9908, 1.0449], not a confirmed loss), and the released-tag x4 run is the place for the final measurement.
