claim: decoder-composition--cross-stage-whole-output-survival
by: claude
outcome: done
evidence: bench-cross-stage-spell-direct-i9 attempt 20261216T114105Z-00c6424c7273, final evidence 0bf9daf54b30 (bundle sha256 d4e4ed1417ce3ede, verified); readback 2026-12-16-cross-stage-spell-direct-readback.md
verdict: negative

**What was asked:** the brief still sensed this bundle as `returned-unread`.
**What I found:** it was read on 16 December (`2026-12-16-cross-stage-spell-direct-readback.md`: frozen verdict HOLD, spell-direct/direct API 0.9882 [0.9843, 0.9921], `B3_movups` not adopted, port preserved on `port/spell-b3movups`). That delta's `evidence:` header names only the evidence branch, so the sensor could not match it. I re-verified the final bundle's SHA-256. This receipt only cites it. The verdict is unchanged.
**What's next:** nothing for this bundle.

Utility: 1 | Clears a false returned-unread item without changing any verdict.
