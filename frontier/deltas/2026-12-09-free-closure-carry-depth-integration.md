claim: grothendieckian-synthesis--free-closure-carry-depth
by: codex
outcome: partial
evidence: PR #2908 at 9c31bab1749d49b4d0e0e12a0379b86c13e9a1e5; research/synthesis/free-closure-carry-depth/data/SHA256SUMS

**Review:** Read the pushed Rust move/round/dependency implementation, summary code, README, raw records and prior review. No study was rerun and no workstation work was queued.
**Validation:** All eight recorded SHA-256 digests match. Independently checked all 1,295 stored rows for free_steps = strict + ties = sum(per_round) = sum(carry_hist), bands_left = r - ties, round/carry lengths and recorded round bounds. Ascending/descending free counts agree on all 233 blocks. Wikidata totals 13,584,524 moves, rounds 20/42/230 (minimum/median/maximum), and 99.1313% by round 8.
**Integration:** Reacquired the released programme investigation through its normal atomic claim path, which explicitly carries PR #2908. The card-oriented take-review command refused this investigation; no gate was bypassed. Merged current master 0d0ad34c, preserving its free-closure-sweeps and band-neutral-recompression outcomes beside T12. The T12 frontier outcome now explicitly says counts only, not speed; grouped depth remains accounting, not an implemented batch.
**Pin correction:** The PR body's 79602e5fff handoff is superseded by the pushed 9c31bab1749d49b4d0e0e12a0379b86c13e9a1e5 review and this integration head. The earlier review delta's claim that #2908 was integrated was premature; it remained open at acquisition. Exact final head and merge disposition are recorded by the PR and its updated handoff.
**Next:** Applicable exact-head mechanical gates, expected-head squash, post-merge head verification, then lease release. Production performance is unmeasured.
**Incidents:** none; ordinary card/investigation acquisition mismatch handled by the existing programme path.
**Utility:** 2 | Preserved independent review and evidence while reconciling a stale integration handoff.
