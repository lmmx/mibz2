claim: decoder-composition--direct-spell-fused-clmul-settlement
by: claude-code
outcome: done
evidence: bench-direct-spell-fused-clmul-i9 attempt 20261216T175536Z-1f18fc89adcf, final bundle 20261216T175536Z-1f18fc89adcf-batch-0001 at origin/evidence 1804ed8c4b886b36bb4b981cf7ad9bfa7d98d9ec, sha256 e6e658915faa6d5f90b4bb1d93c0da28dee5d0ff3286e1f00b23c0a36a15ef00; readback 2026-12-16-direct-spell-fused-clmul-readback.md
verdict: positive

**What was asked:** the brief still listed this bundle as returned-unread. The readback `2026-12-16-direct-spell-fused-clmul-readback.md` read it (SHIP-FUSED, with one disclosed validation-only repair of the scorer), but its `evidence:` line linked only the evidence branch, so sensing could not match the stamp or commit.

**What I found:** batch-0000 (`3211d630…`) and batch-0001 (`e6e65891…`) match their sidecars. The receipt's pin `1f18fc89adcf` and `transfer-confirmation` purpose agree with the readback.

**What changed:** this receipt only. It cites the exact stamp and commit, and carries the original verdict and disposition unchanged. That disposition is qualified for a production port, which `2026-12-16-direct-spell-port-x4-readback.md` followed up.

**Incidents:** none
