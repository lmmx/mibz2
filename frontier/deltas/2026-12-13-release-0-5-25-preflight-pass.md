claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence cf5f74f8 release-preflight/20261213T213259Z.tar.gz sha256 3906b91d94d60659aa39d3f1426f7ee758dc0ea6886818e4feb94d73371346b0 (verified locally; `release_preflight.py judge --candidate 628eb52d… --base 76f3a3ae… --sha256 3906b91d…`: valid, pass, parity ok, no regressions, secondary or memory failures)
verdict: valid-pass

**§3.5 preflight receipt for the packaging-only 0.5.25 candidate `628eb52d`.**

- `preflight_candidate`: `628eb52d564be004a290eeb3f18bcb03bbd6649f`
- `preflight_base`: `76f3a3ae8208501a0b73db6a90f485efc3deaea6`
- `preflight_evidence_commit`: `cf5f74f888eb96202dce723bea9a2bd88001dfb6`
- `preflight_bundle`: `release-preflight/20261213T213259Z.tar.gz`
- `preflight_sha256`: `3906b91d94d60659aa39d3f1426f7ee758dc0ea6886818e4feb94d73371346b0`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `628eb52d564be004a290eeb3f18bcb03bbd6649f`
- `preflight_recalibration_evidence`: `0dbe64bf recalibrate-0525/run-20261213T203939Z.tar.gz (sha256 39bac95c5b2e651618d8dd7c2562cdcbb01f5fe3315fdbfafc8a63afe13bafa2); no adoption in either family, trims unchanged`

Primary wall, candidate over v0.5.23 (i9-10900K, 12 paired rounds; bold where the interval excludes 1):

| corpus | 1T | 2T | 4T | 8T | 10T | 12T | 16T | 20T |
|---|---|---|---|---|---|---|---|---|
| Wikidata | 1.0067 | 1.0103 | 0.9951 | **0.9258** [0.9180, 0.9337] | **0.9441** [0.9354, 0.9529] | **0.9567** [0.9196, 0.9954] | 0.9616 | **0.9561** [0.9224, 0.9909] |
| text | 1.0056 | 1.0139 | 0.9978 | 1.0103 | 1.0127 [0.9988, 1.0267] | 0.9942 | 1.0105 | 1.0063 |

No primary cell is slower beyond noise. Peak RSS is within 0.972–1.022 on the primary corpora. This replicates `fad4dc5a`'s 7 December pass: the decoders are the same apart from feature-gated research.

**Status under the owner's 13 December scope decision.** This receipt is the packaging-only fallback's gate evidence. OSF's i9 adoption confirmation read back ADOPT (`2026-12-13-osf-adopt-readback.md`, pending its independent review). If #3253 merges, this pin and receipt are superseded for the combined candidate but kept as evidence: `release_preflight.py verify` will then find it stale, because `src/` and `Cargo.toml` change. If OSF does not merge, Deploy Release may proceed at a head where `verify` accepts this receipt.
