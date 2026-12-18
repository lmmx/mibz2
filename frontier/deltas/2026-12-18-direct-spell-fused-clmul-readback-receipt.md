claim: decoder-composition--direct-spell-fused-clmul-settlement
by: claude
outcome: done
evidence: bench-direct-spell-fused-clmul-i9 attempt 20261216T175536Z-1f18fc89adcf, final evidence 1804ed8c4b88 (bundle sha256 e6e658915faa6d5f, verified); readback 2026-12-16-direct-spell-fused-clmul-readback.md
verdict: positive

**What was asked:** the brief still sensed this bundle as `returned-unread`.
**What I found:** it was read on 16 December (`2026-12-16-direct-spell-fused-clmul-readback.md`: fused/stock API 0.9307 [0.9206, 0.9408], qualified for production transfer, carried into 0.5.32). That delta's `evidence:` header names only the evidence branch, not this attempt or commit, so the sensor could not match it. I re-verified the final bundle's SHA-256. This receipt only cites it. The verdict and its recorded scorer incident are unchanged.
**What's next:** nothing for this bundle.

Utility: 1 | Clears a false returned-unread item without changing any verdict.
