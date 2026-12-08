claim: workstation-duration-pressure
by: claude-code
outcome: partial
evidence: master bc2a864242f5897e71c47de5adda3749952fd7b9; PR #2253 at ffa695a5423e9d5966faab9cd71fb7bee493beca; frontier/claims/workstation-duration-pressure.toml; docs/journal/2026-12-02-workstation-overrun.md

**Decision:** Reconcile the registration lineage of PR #2253. Its claim card and registration journal existed only on the PR branch (commit c754252e), so master had no `workstation-duration-pressure` claim, `take-review` refused it, and the recovery projection reported a CODE RED blocked on "claim not on master". The producer holds no lease and the PR has been idle since 11:58Z. This lands the card and journal byte-identical to #2253's exact head, at its declared handoff (`status = "review"`, `pr = 2253`), so no open slot is used (9 of 12 open).
**Authority:** the card records the owner's 2 December direction to implement directly in #2253; this changes no field. Protected-file implementation review, CI and exact-head merge gates for #2253 remain as they were.
**Integration boundary:** once this merges, #2253 becomes recoverable through the ordinary `take-review workstation-duration-pressure --pr 2253 --head <exact head>` path. Its branch also conflicts with master (`bench/workstation-queue.txt`, where #2262 already retired `bench-low-thread-open-i9`, and an import line in `frontier/tools/frontier.py`); that resolution belongs to the integrator.
**Validation:** `frontier.py check` 0 errors, 0 warnings; `git diff --check`; byte equality with the PR head for both files.
**Utility:** 2 | removes the lineage obstruction to an owner-authorised P1 workstation repair without changing its scope or gates.
