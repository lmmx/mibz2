claim: release-0-5-42
by: claude-code
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](ddb7e663bf07ed67b4eeb0dcfba25b548ec91c38:release-preflight/20261231T104107Z.tar.gz)

# 0.5.42 passes its physical release gate

- `preflight_candidate`: `970c8c7c5d572916c24299b230d36b170ace6c0e`
- `preflight_base`: `e29814536da3d462767b2eb2032c88b2379842aa`
- `preflight_evidence_commit`: `ddb7e663bf07ed67b4eeb0dcfba25b548ec91c38`
- `preflight_bundle`: `release-preflight/20261231T104107Z.tar.gz`
- `preflight_sha256`: `5042f8d4ede4aa2d8285b0a64996f82e52cf07e5785a7e7a5a19696d1bfe5abf`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `159cae38f2df90776ac2f1ba26f7fc1c6f0482e5`
- `preflight_recalibration_evidence`: `09879ee3b8c7491d6e4d8bdd814940491ab221d7 recalibrate-0537-r3/run-20261231T091130Z.tar.gz (sha256 612c6c9316ca808b500f32d9e4dc879e2437fb7400741cee5a313aa8d808df84), no adoption in any family; the shipped plan is retained`

Attempt `bench-release-preflight/20261231T104102Z-15d3d5821b89`, 10:41 to 11:09 UTC on the i9-10900K, exit 0, **VALID PASS** by the frozen rule. The digest is recomputed and equals the receipt's, and the archive judged again offline passes. Every output of a corpus has one hash across both builds and all rounds. `BzReader::parallel`, candidate over 0.5.41, 12 paired rounds, one copy:

| threads | Wikidata wall time | text wall time |
|---|---|---|
| 1 | 0.996 [0.989, 1.003] | 0.988 [0.953, 1.024] |
| 2 | 0.977 [0.950, 1.004] | 0.962 [0.882, 1.050] |
| 4 | 0.987 [0.953, 1.021] | 1.014 [0.993, 1.036] |
| 8 | 1.007 [0.994, 1.021] | 1.005 [0.974, 1.037] |
| 10 | 1.001 [0.996, 1.006] | 0.989 [0.954, 1.024] |
| 12 | 1.025 [0.956, 1.098] | 1.004 [0.987, 1.021] |
| 16 | 0.964 [0.912, 1.018] | 0.993 [0.973, 1.013] |
| 20 | 0.971 [0.933, 1.011] | 1.004 [0.981, 1.027] |

- **No cell of any corpus is slower beyond noise.** One is faster: `random` at one thread, 0.989 [0.982, 0.996]. Many intervals are wide, so those cells are unresolved, not shown level.
- **The one-thread `text` loss of the paired CI Benchmark is not seen here, and is not ruled out.** CI measured 2.4% [1.3, 3.5] on a Xeon 8573C. This interval runs from 4.7% faster to 2.4% slower. The CI result stays reported, under Louis's exception of 31 December 2026.
- Peak memory rises by at most 2.0 MB, on Wikidata at 8 threads (5.4%).
- **Whole-output decoding, which is what this release speeds up, is not in this gate.** Its evidence is #4187's i9 run, 0.975 [0.972, 0.977] on Wikidata x4 at ten threads. That is not a measurement of the released 0.5.42 against 0.5.41; the released-tag runs will supply one.

**Every section 3 gate is read.** Next: Deploy Release at the candidate with a patch bump, then the publication checks and the History runs.

incidents: none
