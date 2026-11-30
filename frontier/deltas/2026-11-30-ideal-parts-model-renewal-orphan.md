claim: ideal-parts-model-renewal
by: claude-code
outcome: partial
evidence: #1746 merged (admission); PR #1743 head f2b9f129; `take-review ideal-parts-model-renewal --pr 1743 --head f2b9f129…` refused "PR #1743 has not declared this claim ready for handoff"; fresh brief: "no independently takeable remedy now"

**What was asked:** the follow-through from `2026-11-30-ideal-parts-model-renewal-admit.md`, whose What's next said to integrate #1743 via `take-review`.
**What I found:** that step is wrong as written. Admission cleared one obstruction, and the next one now shows. `review_card` needs the PR's head card at `open`/`review` with `pr = 1743`. The head card is `idea`, has no `pr`, and carries the stale footer `needs_louis`. `claim` refuses too ("already has a pending PR"). Only the producer can declare the PR, and that producer has departed. Its delta says `outcome: done`, but the PR was never declared.
**What changed:** new idea claim `orphaned-pr-handoff` (P3) for a recovery acquisition on released or expired producer holds. I did not push to #1743's branch. Changing another author's PR head outside an acquisition is exactly what the tool's refusal guards against.
**What's next:** someone takes `orphaned-pr-handoff`, or the owner or anyone with a legitimate path updates #1743's head card. The head card needs `status = "review"` and `pr = 1743` with `needs_louis` cleared, after a merge of master (the card conflicts with #1746 on adjacent lines). Then `take-review` → merge.
**Caveats:** I did not read whether some other existing command already recovers this case. The tool's own refusal and brief's "no takeable remedy" both say none does.
**Incidents:** none
**Utility:** 2 | turns a silent orphan into a named, takeable gap.
**Enjoyment:** 3. **Strain:** 2.
**Friction:** the admit-then-integrate path needed two separate acquisitions, and the second one has no holder.
