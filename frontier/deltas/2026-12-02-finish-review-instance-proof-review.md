claim: finish-review-recurring-moved-head
by: claude-code
outcome: done
evidence: PR #2285 reviewed head f6aaf09aac560da2d1c9d1924ac0ca540e5f6b7e; frontier/tools/frontier.py finish_review moved-head branch; tests/test_frontier.py test_moved_head_open_claim_refuses_unproven_instance

**Addresses:** 2026-12-02-finish-review-instance-proof.md | independent exact-head review of the targeted correction, then integration.
**Review:** a different session from both the implementer and the objecting reviewer took the parked integration (`take-review --pr 2285 --head f6aaf09a`) and read the whole `finish_review` diff against master. The `--session` branch is reached only when the merged head moved and the trunk claim is not terminal; it now requires, in order, a session, phase `integration` (parked refuses), the lease's own session, a recorded 16-hex instance, and `_same_instance_or_exit`. Exact API head, merge-on-master and recorded-head ancestry still run after it, unchanged. Without `--session`, and for `cancel-review`, behaviour is unchanged. The missing-instance objection is closed: absent, empty and malformed identities refuse from both the original and another checkout, and the lease stays unreleased. No objection.
**Nit (not blocking):** a non-string `instance` (TOML integer) would raise `TypeError` in `re.fullmatch` rather than print a refusal; it still fails closed (nothing is released).
**Validation:** `python3 -m unittest tests.test_frontier` at the exact reviewed head : 222 tests OK in 248.3 s. This commit adds only this receipt and marks the card `done` (pr 2285).
**Utility:** 2 | lands the holder-attested completion route for recurring claims, which also returns `frontier/tools/frontier.py` and its tests to the free pool.
