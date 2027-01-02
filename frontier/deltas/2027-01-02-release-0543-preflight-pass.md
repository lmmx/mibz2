claim: release-0-5-43
by: claude-code
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](98bd8b4b408617b433987ffd8946755c25c07572:release-preflight/20270102T003631Z.tar.gz)

# 0.5.43 passes its physical release gate

- `preflight_candidate`: `c83763d5afe365fd4de2025862cad387a7c0258f`
- `preflight_base`: `139e39d32f452fc86df4fcc0b93f2b9b2301da32`
- `preflight_evidence_commit`: `98bd8b4b408617b433987ffd8946755c25c07572`
- `preflight_bundle`: `release-preflight/20270102T003631Z.tar.gz`
- `preflight_sha256`: `6bde52b4e032da0cdda7cc0b3b12b0213fee5e551fe41131c4e02b754882a398`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `0f327077b0f2930c1800aa18555262743ad95969`
- `preflight_recalibration_evidence`: `16017cad94e1bd90a646bfb3d52f7cd43fed96f8 recalibrate-0537-r3/run-20270101T223719Z.tar.gz (sha256 a6e2680d47cf4860a487da7fb7ca287600034393695d58d62dad3550af5fae61), no adoption in any family; the shipped plan is retained`

Attempt `bench-release-preflight/20270102T003626Z-0f327077b0f2`, 00:36 to 01:04 UTC on the i9-10900K, exit 0, **VALID PASS** by the frozen rule. The digest is recomputed and equals the receipt's, and the archive judged again offline passes. Every output of a corpus has one hash across both builds and all rounds. `BzReader::parallel`, candidate over 0.5.42, 12 paired rounds, one copy:

| threads | Wikidata wall time | text wall time |
|---|---|---|
| 1 | 0.988 [0.966, 1.010] | 0.994 [0.983, 1.004] |
| 2 | 0.997 [0.979, 1.015] | 0.979 [0.895, 1.070] |
| 4 | 0.977 [0.944, 1.011] | 0.999 [0.980, 1.018] |
| 8 | 0.993 [0.977, 1.009] | 1.001 [0.979, 1.024] |
| 10 | 1.000 [0.992, 1.007] | 1.011 [0.992, 1.031] |
| 12 | 1.029 [0.973, 1.088] | 1.002 [0.976, 1.030] |
| 16 | 0.999 [0.994, 1.005] | 0.993 [0.979, 1.007] |
| 20 | 0.963 [0.915, 1.013] | 1.007 [0.988, 1.027] |

- **No Wikidata or text cell is slower beyond noise.** Many intervals are wide, so those cells are unresolved, not shown level.
- **One other cell is slower beyond noise:** `runs` at ten threads, 1.028 [1.005, 1.050], inside the 5% secondary allowance. This release does not change the streaming reader's source.
- Peak memory rises by at most 0.9 MB.

The in-memory reader at ten threads, which this gate does not time, passes its own comparison: `2027-01-02-release-0543-inmem-pass.md`.

**Every section 3 gate is read.** Next: Deploy Release at the candidate with a patch bump, then the publication checks and the History runs.

incidents: none
