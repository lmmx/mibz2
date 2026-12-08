claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence 49bee7f0 release-preflight/20261207T063729Z.tar.gz sha256 48dc828afb082beddd76c9d81b2396d9bc480cc0bed4cdb33f44d6309079cd5d (verified locally; `release_preflight.py judge`: valid, pass, parity ok)
verdict: valid-pass

**§3.5 preflight receipt for the 0.5.24 candidate.** #2709 reverts the pinned 4-thread retune, whose candidate `3c008980` failed the gate (delta `2026-12-07-release-0-5-24-a6a-preflight-fail.md`). The final candidate's `src/`, `Cargo.toml`, `Cargo.lock`, tests and examples are therefore byte-identical to `fad4dc5a`, whose i9 preflight against v0.5.23 is a VALID PASS. `release_preflight.py verify` accepts this receipt only while nothing performance-relevant has changed between `fad4dc5a` and the head.

- `preflight_candidate`: `fad4dc5a502772f5b7769812e6dcb4f7a0436919`
- `preflight_base`: `76f3a3ae8208501a0b73db6a90f485efc3deaea6`
- `preflight_evidence_commit`: `49bee7f0c676e77690ac88db7d2dea898a07899f`
- `preflight_bundle`: `release-preflight/20261207T063729Z.tar.gz`
- `preflight_sha256`: `48dc828afb082beddd76c9d81b2396d9bc480cc0bed4cdb33f44d6309079cd5d`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `fad4dc5a502772f5b7769812e6dcb4f7a0436919`
- `preflight_recalibration_evidence`: `9d2988b5 recalibrate-0524-a6a/run-20261207T054112Z.tar.gz (sha256 b871905f8121ded8e39719cc6d40d4d66fdf99f842bc26530e4f81dddf58d16d); pinned 4T retune adopted, then withdrawn after the 3c008980 gate failure; trims as measured references`

Primary wall, candidate over v0.5.23 (i9-10900K, 12 paired rounds):

| corpus | 1T | 2T | 4T | 8T | 10T | 12T | 16T | 20T |
|---|---|---|---|---|---|---|---|---|
| Wikidata | 1.0207 | 0.9982 | 0.9914 | **0.9222** [0.9113, 0.9332] | **0.9267** [0.9206, 0.9329] | 0.9663 | 0.9606 | **0.9607** [0.9324, 0.9899] |
| text | 0.9976 | 1.0148 | 1.0058 [0.9860, 1.0261] | 1.0114 | 0.9913 | 0.9818 | 0.9994 | 0.9763 |

No primary cell is slower beyond noise. Wikidata is 7–8% faster at 8 and 10 threads and 4% faster at 20.
**Incidents:** none
**Utility:** 2 | the gate receipt for the source-identical final candidate.
