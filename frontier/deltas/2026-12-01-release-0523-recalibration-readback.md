claim: release-0-5-23
by: codex
outcome: partial
evidence: origin/evidence 9b1d9dc2d2042e2f6c4fe0015edbe8ba536cffc8, recalibrate-0523-r3/run-20261130T232347Z.tar.gz, sha256 9aab8b80838849043c43bddd4fbcc9fab746b1efacd6940575d0a6bab975b5f1; queue PR #1977 at be28d4d9b95c3a3cdbf66fd5a4a85b8daca60314

The §5c sweep for candidate `58a0dd2d7feee721b19decff44f4606cdb152ecb` kept every shipped worker setting. The archive digest matched both the sidecar and evidence commit. `commit.txt` identifies recipe `7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765`. `pin.txt` records the candidate's decoder, Cargo inputs and CI scope. Replaying both registered `two_arm.py` commands on the archived rows reproduced their verdict files byte for byte. All 1,800 children succeeded, with one output length and hash per corpus across both placements.

- Pinned, 648 observations. At Holm family α = 0.025, two of 14 Wikidata cells gained. Three lazy workers at four threads (p = 1.99e-10) and eight lazy workers at ten threads (p = 1.25e-09) both slowed text. The four, six, eight and ten thread choices each retained their reference.
- Unpinned, 1,152 observations. No Wikidata cell cleared Holm across 25 comparisons. All seven thread counts retained their reference. The optional DRAM counters were unavailable for four diagnostics. Neither family uses those counters for adoption.

Queue PR #1977 retired `bench-recalibrate-0523-r3` and put `bench-release-preflight` first. Signal run 46545160523 succeeded. The preflight branch and ready tag resolve to `58a0dd2d7feee721b19decff44f4606cdb152ecb`, with no hold tag. The queue passes `88178376434fea67bcdb08db1eecc4f73f2ed1f6` (v0.5.22) explicitly as baseline. The old sweep's bare ready tag remains a reported retirement candidate under the existing report-only mechanism (`2026-11-29-workstation-prototype-supply.md`).

**Next** — `release-0-5-23--read-r3-preflight` waits on `evidence:bench-release-preflight@58a0dd2d7feee721b19decff44f4606cdb152ecb`. Verify and judge the exact new bundle, using the §5c decoder pin and archive above for its receipt. Publication depends on the current §3.5 result and release verification.

**Incidents:** none
**Utility:** 3 | Completes the candidate's worker-count gate and puts its physical regression comparison on the workstation queue.
