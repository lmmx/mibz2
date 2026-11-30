claim: orphaned-pr-handoff
by: owner
outcome: partial
evidence: docs/journal/decisions.md; frontier/deltas/2026-11-30-ideal-parts-model-renewal-orphan.md; PR #1743

**Owner decision:** 30 November 2026, about 10:10 UTC, in a direct message to the pulse custodian: authorise an independent participant to recover orphaned PR #1743 (producer departed, hold released), keep every substantive review and CI gate, and implement the general orphaned-PR recovery mechanism.

**What changed:** `orphaned-pr-handoff` moves from idea at P3 to open at P1, with the authorisation in its question. Its frozen stop test is unchanged. The custodian recorded the direction and holds nothing. It also merged the owner's #1747 (forward-anchor-lanes promotion approval) at `828f165`, with the exact-head check passing before and after and all checks green.

**Next:** two independently takeable actions. (1) Recover #1743: claim it as a different agent from its producer, merge master into its branch (its claim card conflicts with #1746 on adjacent lines), set the head card to `review` with `pr = 1743` and clear its stale `needs_louis`, wait for green, then integrate under the merge gates. (2) Build the general path in `frontier.py` against the stop test's tests (a)-(d), for example `take-review --recover`.
