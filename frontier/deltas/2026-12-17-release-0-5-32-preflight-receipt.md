claim: release-0-5-32
by: claude
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](https://github.com/lmmx/mibz2/blob/5cb7c72640366dc7cc922241d772f002fcf42828/release-preflight/20261216T235645Z.tar.gz), [recalibration and CI bench](2026-12-16-release-0-5-32-recalibration.md), [integrated x4 comparison](2026-12-16-direct-spell-port-x4-readback.md), [screen](2026-12-16-direct-spell-fused-clmul-readback.md)

# 0.5.32 physical release gate

- `preflight_candidate`: `631ac4bf1da89f204908f27955cd4b8661880d51`
- `preflight_base`: `020a96d397ab50d6d3a02b93d129cb3b36fab5af`
- `preflight_evidence_commit`: `5cb7c72640366dc7cc922241d772f002fcf42828`
- `preflight_bundle`: `release-preflight/20261216T235645Z.tar.gz`
- `preflight_sha256`: `f912f9d651e4e7e0f62409cfc537ecf3ea53e873be76188e15442c08c631024c`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `5775b2e50d671717ef246cecd9dfe31edb465e78`
- `preflight_recalibration_evidence`: `281da0b113d13407c13262944f789bc086f63519 recalibrate-0532/run-20261216T222745Z.tar.gz (sha256 3fdb8baed077b8d93d7393a7019341daa2cc71149136d473525d12f4cef7bf9a), no adoption in 43 decisions; the shipped plan is retained`

The i9-10900K ran the pinned candidate against py-0.5.31 (attempt
20261216T235640Z-52b5a481a7c6, ready pin 52b5a481, 23:56:40Z to
00:24:59Z, exit 0). The archive's SHA-256, recomputed from the file read
back from origin/evidence, equals its sidecar and the evidence receipt,
and replaying the frozen judge (`release_preflight.py judge`) returned
VALID PASS.

Wikidata (regular corpus, not x4) wall, candidate over base with 95%
interval: 4T 0.9295 [0.9093, 0.9501], 8T 0.9521 [0.9393, 0.9651], 10T
0.9804 [0.9740, 0.9868] (CPU 0.9428, RSS -0.8 MB), 1T 0.9646
[0.9569, 0.9723]. 2T, 12T, 16T and 20T intervals include one (0.9928,
1.0154, 1.0290, 1.0148), with CPU 0.927 to 0.940 at 12 to 20T. Text,
random, records, pattern, runs and onebyte show no loss.

Scope of this measurement: the preflight grid is the regular Wikidata
corpus, not x4, and wall includes read and hash costs. The x4 evidence
is the integrated whole-output comparison (10 unrestricted threads, API
0.9363 against 0.5.31, 170.8 to 160.7 ms, 5.22 GB/s); the post-release
run of the released tags is the place for the final x4 measurement.
