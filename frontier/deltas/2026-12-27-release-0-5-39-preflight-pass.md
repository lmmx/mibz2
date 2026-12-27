claim: release-0-5-39
by: claude-code
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](78652782977a5adc8d95d736baf2fc5db2d49ea0:release-preflight/20261227T193949Z.tar.gz)

# 0.5.39 passes its physical release gate

- `preflight_candidate`: `2f3ac8b45dab3e743fa06650f25617b37aac66a8`
- `preflight_base`: `d89d109f5d5f2458df3f8b4fb45db764ed0a9d83`
- `preflight_evidence_commit`: `78652782977a5adc8d95d736baf2fc5db2d49ea0`
- `preflight_bundle`: `release-preflight/20261227T193949Z.tar.gz`
- `preflight_sha256`: `e18a92c8fa9f333e622d2ca1bafce7f3cf9d5669463b39882b55454a3bb336eb`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `f99083469699d6a27f58e9c2e458e846f1efad4b`
- `preflight_recalibration_evidence`: `b13f833e698f4f89e1dbaaa805edbdd7beccb007 recalibrate-0537-r3/run-20261227T181106Z.tar.gz (sha256 ca7872fe7f217de8093cf5b5736c3d5fb05f4974f917e628021394ba91ba4148), no adoption in any family; the shipped plan is retained`

Attempt `bench-release-preflight/20261227T193944Z-f99083469699`, 19:39 to 20:07 UTC on the i9-10900K, exit 0, **VALID PASS** by the frozen rule. The digest is recomputed and equals the receipt's. The text is the pinned v0.5.22 tree. Every output of a corpus has one hash across both builds and all rounds.

`BzReader::parallel`, candidate over 0.5.38, 12 paired rounds, one Wikidata copy:

| threads | wall time | CPU |
|---|---|---|
| 1 | **0.936 [0.930, 0.943]** | 0.939 |
| 2 | **0.949 [0.926, 0.971]** | 0.931 |
| 4 | **0.935 [0.909, 0.962]** | 0.934 |
| 8 | 0.992 [0.982, 1.001] | 0.949 |
| 10 | **0.989 [0.982, 0.996]** | 0.939 |
| 12 | 1.041 [0.976, 1.110] | 0.996 |
| 16 | 1.005 [0.951, 1.061] | 0.993 |
| 20 | 1.029 [0.982, 1.078] | 0.955 |

- **No corpus is slower beyond noise at any count.** `text` lies between 0.977 and 1.010, all unresolved.
- **12 and 20 threads are not resolved.** Their estimates are above 1 and their intervals include 1, so the rule does not call a loss. The notes should say they are unresolved, not level.
- **The CI bench's losses do not show here.** `random` at 1 thread is 0.985 [0.973, 0.997] and `records` 0.985 [0.974, 0.997].
- **Peak memory on Wikidata is 2.9% to 6.3% higher,** 0.8 to 2.2 MB.

**Whole-output decoding is not in this gate.** For #4111 the evidence is its own run, 0.9918 [0.9884, 0.9951] on Wikidata x4 at ten threads against 0.5.38 with #4027. That base was level with 0.5.38 itself in #4104's run, 0.9996 [0.9959, 1.0033] over 24 pairs, recomputed from its rows. They are separate runs, so no figure against 0.5.38 is claimed until the released versions are timed.

**Every section 3 gate is met:** checks and paired Benchmark (`2026-12-27-release-0539-ci-clear.md`), feature review (`2026-12-27-release-0539-opened.md`), sweep (`2026-12-27-release-0539-sweep-no-adoption.md`), and this. Louis, 27 December 2026, 20:50 UTC: "Finish readback and publish once all remaining gates clear, as agreed."

**Next:** Deploy Release at the candidate with a patch bump, then the publication checks and the History runs.

incidents: none
