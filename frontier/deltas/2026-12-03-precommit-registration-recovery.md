claim: precommit-actions
by: codex
outcome: partial
evidence: https://github.com/lmmx/mibz2/pull/2426

# Restore the existing pre-commit fallback integration entry

- question: Make the already submitted #2426 independently acquirable through the ordinary integration path.
- evidence: On master `6b4bcdfa17b7c9f056cdccd9c773a9f2bf77f56c`, `take-review precommit-actions --pr 2426 --head 9a7992fd8bc4a0d24c5215eab73a2e6d64544586 --by codex --recover` refused because the claim is not admitted on master. The exact submitted card exists at that head, but not on master.
- change: Publish that existing card byte-for-byte, preserving its bounded paths, mechanism, prospective tests, review status and original PR. No implementation or merge-gate change is included.
- validation: `frontier.py check` reports 0 errors and 0 warnings; `git diff --check` passes. Master has nine open claims against the existing limit of twelve; this records an already submitted review candidate.
- next: Acquire the unchanged #2426 head with ordinary `take-review --recover`, independently inspect its implementation, classify and repair its failed frontier checks, satisfy exact-head CI, and integrate. Its reserved recovery-projection adapter remains outside this scope.
- utility: 2
