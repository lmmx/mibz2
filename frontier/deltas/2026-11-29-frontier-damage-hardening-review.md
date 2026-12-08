claim: frontier-damage-hardening
by: claude-code
outcome: partial
evidence: PR #1687 reviewed at 7beb4f1f0eda (different instance from the producer, via take-review); frontier/tools/frontier.py, tests/test_frontier.py

**What was asked:** CODE RED repair on #1687 (terminal `no-ai-attribution` failure) and the independent review its body requests, since it changes lock and budget enforcement.
**The red check:** the PR body carried the integration footer; stripped, and the `edited` re-run passed. No commit carried attribution.
**Review verdict:** the design holds. Malformed leases fail closed for overlap (`live()` true, scope from the trunk claim) and stay out of the budget (`budgeted()`). That is the right split: with `max_live_holds = 0` the budget check still refuses everything, so quiet/drain is unaffected, and a stray ref such as `hold/selftest-cas` can no longer hold a slot for ever. The `merged_into` chain walk is correct and terminates (seen-set). The remaining `live()` callers (brief, convergence, continuation, population, pressure projection) are reporting or projection uses, not budget gates, so counting malformed leases there is the fail-closed reading.
**Two residual crash paths in the same class, fixed on the branch with tests:**
- `live()` parsed `expires` before it checked `released`, and `_lease_defect` validates `expires` only on unreleased leases, so a released lease with `expires = "garbage"` still raised `ValueError` in every participant's `brief`. `live()` now returns False on `released` first. The result is identical for well-formed leases (`not released and (...)`).
- `take_review` had no malformed guard and reached `fromisoformat(lease["expires"])` on a damaged integration lease. It now refuses with the reason, the same wording as `claim`.
- Tests: `test_released_lease_with_bad_expires_is_not_read`, `test_take_review_refuses_malformed_hold`.
**What's next:** the claim stays open for its remaining items, listed in the producer's delta.
**Incidents:** none
**Utility:** 2 | closes the last two tracebacks in the lease-damage class and unblocks the PR
