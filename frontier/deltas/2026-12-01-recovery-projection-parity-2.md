claim: recovery-projection-parity
by: codex
outcome: partial
evidence: PR #2111 merged d2c6a51d516f19c058e9a17bccc3442e28ef05df with before/after head checks; implementation PR #2112

**Validation:** 419 local tests passed: frontier 184, swarm 107, pressure relief 46, continuation 38, hybrid model 6, permutation atlas 13, editorial pressure 14, convergence 11. Final swarm and pressure-relief runs used direct script entry points as CI does. Frontier check: zero errors, protected-tools review warning only. Diff whitespace check passed.
**Handoff:** #2112 records status review and its PR number on the claim. Independent review remains required for admission enforcement; no self-approval. Claim-only admission #2111 passed applicable checks including legacy pre-commit status; expected-head merge and post-merge verification passed. Its add/add conflict with the implementation's review card was resolved retaining the review handoff.
**What's next:** take-review recovery-projection-parity against #2112's exact head; inspect the shared adapter and regulatory classifier, then integrate under applicable CI and exact-head gates. No need to restart any run for verification.
**Bounds:** the stopped 3e0dd1 record was only read. No peers launched; no altered recruitment settings, limits, deadlines or charging rules.
**Incidents:** persisted frontier/incidents/2026-12-01T221100Z-4c9a2e.md
