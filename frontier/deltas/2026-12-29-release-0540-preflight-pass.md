claim: release-0-5-40
by: claude-code
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](34d8e93a5011108e26f35f58a57f89f1c3de73f4:release-preflight/20261229T154312Z.tar.gz)

# 0.5.40 passes its physical release gate

- `preflight_candidate`: `80350326291c860a5082c145cd789277a037312d`
- `preflight_base`: `5678c94bf682455c91e78ab06d4fd605a5ea2119`
- `preflight_evidence_commit`: `34d8e93a5011108e26f35f58a57f89f1c3de73f4`
- `preflight_bundle`: `release-preflight/20261229T154312Z.tar.gz`
- `preflight_sha256`: `3ad75042fc62ab0c53a955151325c44b0cbf80eba983b8b5b924f59487569267`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `be0590912946f3f1282463ed780822859dd8295a`
- `preflight_recalibration_evidence`: `c2ddffe9545ab4f052e880f43421bf83be6a5658 recalibrate-0537-r3/run-20261229T142227Z.tar.gz (sha256 1a9e93d60a6b247f5932b8c080ea24239a2bc98d8981f96cc2eda015caaf7f8a), no adoption in any family; the shipped plan is retained`

Attempt `bench-release-preflight/20261229T154307Z-be0590912946`, 15:43 to 16:11 UTC on the i9-10900K, exit 0, **VALID PASS** by the frozen rule. The digest is recomputed and equals the receipt's. The text is the pinned v0.5.22 tree. Every output of a corpus has one hash across both builds and all rounds. `BzReader::parallel`, candidate over 0.5.39, 12 paired rounds, one Wikidata copy:

| threads | wall time | CPU |
|---|---|---|
| 1 | 1.002 [0.997, 1.007] | 0.998 |
| 2 | 1.007 [0.985, 1.029] | 0.998 |
| 4 | 1.010 [0.981, 1.039] | 1.000 |
| 8 | 0.988 [0.970, 1.006] | 0.992 |
| 10 | 0.999 [0.992, 1.006] | 0.992 |
| 12 | 1.003 [0.945, 1.065] | 0.995 |
| 16 | 1.018 [0.961, 1.080] | 0.988 |
| 20 | 1.002 [0.956, 1.050] | 1.005 |

- **No Wikidata or `text` cell is slower beyond noise.** None is faster beyond noise either. The intervals at 2, 4, 12, 16 and 20 threads are wide, so those cells are unresolved, not shown level.
- **The one-thread loss in the paired CI Benchmark does not show here.** CI measured 1.0088 [1.0015, 1.0162] on an EPYC 9V74; this run's interval includes 1. They are different processors, so this does not cancel the CI result, which stays reported.
- **`random` is slower beyond noise in two cells:** 1.9% at 1 thread, 1.0185 [1.0132, 1.0238], and 1.4% at 10 threads, 1.0137 [1.0025, 1.0250]. Both are under the 5% that PERFORMANCE-POLICY §2 rule 3 accepts for a secondary corpus when listed. The release notes should list them. No other secondary cell is resolved.
- **Peak memory of the streaming reader** moves by at most 2.0 MB in any cell.
- **Whole-output decoding, which is what this release speeds up, is not in this gate.** Its evidence is the research build's run (archive `frame-demand-i9/run-20261229T102452Z.tar.gz`), 0.927 [0.925, 0.929] on Wikidata x4 at ten threads against its own base `b1ae85b5`. That is not a measurement of 0.5.40 against 0.5.39; the released-tag runs will supply one.

**Both memory limitations of the new `decode_parallel` scratch stand:** with one worker under an address-space limit of 11 MiB it aborts where its base succeeds (3 of 3), and repeated calls in one process raise peak memory by up to 19.4% (`text`, 4 threads, 10.1 MiB; 15.6% or 12.0 MiB on `text` at 10).

**The §3 measurement gates are read.** One decision remains before dispatch: Louis's sign-off on the one-thread Wikidata loss in the paired CI Benchmark, which PERFORMANCE-POLICY §2 rule 2 reserves to the owner. Louis's exception of 13:21 UTC named PR #4163 only and left the publication gates unchanged. **Next:** with that sign-off, Deploy Release at the candidate with a patch bump, then the publication checks and the History runs.

incidents: none
