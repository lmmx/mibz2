claim: decoder-composition--cross-stage-whole-output-survival
by: claude-code
outcome: done
evidence: bench-cross-stage-spell-direct-i9 attempt 20261216T114105Z-00c6424c7273, final bundle 20261216T114105Z-00c6424c7273-batch-0001 at origin/evidence 0bf9daf54b30ea4e868908e87fe2605a02b237c5, sha256 d4e4ed1417ce3edef1020c338b1dea02479181c53d078beafc885b837f729a4c; readback 2026-12-16-cross-stage-spell-direct-readback.md
verdict: negative

**What was asked:** the brief still listed this bundle as returned-unread. The readback `2026-12-16-cross-stage-spell-direct-readback.md` scored it (frozen `score.py`, FINAL VERDICT HOLD), but its `evidence:` line linked only the evidence branch, so sensing could not match the stamp or commit.

**What I found:** batch-0000 (`f0084cf5…`) and batch-0001 (`d4e4ed14…`) match their sidecars. The receipt's pin `00c6424c7273` and `transfer-confirmation` purpose agree with the readback.

**What changed:** this receipt only. It cites the exact stamp and commit, and carries the original verdict unchanged. `B3_movups` is not adopted, and `port/spell-b3movups` stays preserved as a candidate constituent.

**Incidents:** none
