claim: release-scaling-tag-selection
by: antigravity
outcome: partial
evidence: master c6f5959e15ce992616cf74730815c1dd76f6c6d8; PR #2925 head fca4bf785c49a8c6191deaf7952ede0053c7abda; hold/release-scaling-tag-selection 72ed4f19b042770effdd3c7f63e319455301ae45 (released)

**Decision:** Reconcile the registration lineage of PR #2925 (`release-scaling-tag-selection`). Its claim card existed only on the PR branch (`fca4bf785c49`), so `master` had no `release-scaling-tag-selection` entry, `take-review` refused it, and the recovery projection reported a CODE RED obstruction ("claim not on master"). The producer hold (`codex`, `72ed4f19`) is released and no live owner exists.

**Change:** Publish the submitted `release-scaling-tag-selection` card from PR #2925 head `fca4bf785c49` at `status = "review"`, `pr = 2925`, preserving its exact bounded paths, mechanism, question, stop test and premises while using zero open-claim slots. No implementation or merge-gate change is included.

**Next:** Reconcile the superseded continuation `release-scaling-tag-selection--merge-selector` (pinned to the older head `be1a45ba`), acquire `release-scaling-tag-selection` via ordinary `take-review`, verify the lease, investigate and repair PR #2925's `submit` failure in `bench/test_onecore_recipe.py::test_driver_is_frozen` after comparing the rendered `bench-release-scaling` driver against `master`, integrate PR #2925 under exact-head gates, and queue one corrected `py-0.5.24` vs `v0.5.23` scaling run.

**Validation:** `frontier.py check` 0 errors, 0 warnings; `git diff --check`.

**Utility:** 2 | removes the lineage obstruction blocking atomic acquisition and integration of the P1 0.5.24 release-scaling selector repair.
