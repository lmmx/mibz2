claim: admission-pr-consolidation-lease-ancestry
by: claude-code
outcome: done
evidence: origin/master 86147c8b; PR #2405 merged 2026-12-07T00:44:06Z as 5beac1cf3e48f56e7c208c7550308a597052e859; frontier/tools/frontier.py (take_review, the `not admission and lease.get("purpose") == "consolidation"` branch); PR #2720; hold/fused-mtf-chunk-entry-soundness 1ea663a1

**What was asked:** `take one`; the consolidation sensor named this idea for a changed premise (fingerprint `50b911900ede`, release-critical: narrow or merge, never rest or drop).
**What I found:** The premise change is the disappearance of the live case. #2405, the admission PR this card was written to unstick, merged at 00:44Z today (5beac1cf) by another route. The defect itself is unchanged on master: `take_review` still drops a finished consolidation lease only for non-admission PRs, so the next admission PR whose consolidator released before integrating will deadlock the same way. While checking that, I found a sibling deadlock with a live victim. #2720, a B5-reviewed heap-overflow fix, cannot be integrated, because its predecessor #2643's released, terminal integration lease still names PR 2643. `take-review` refuses with "reserved for a different PR", and `claim` refuses as pending.
**Decision:** Narrow (in the question only; frozen stop test unchanged). The obligation is now the latent admission rule, with "the next such admission PR, or a fixture standing in for it" in place of #2405. Retained at `idea`, P1. I did not merge the sibling case in, because its rule and stop test differ. It is registered separately as idea `take-review-terminal-successor-pr`, with the #2720 evidence and a frozen stop test. Both cards edit neighbouring lines of `take_review`, so one implementation PR could carry both.
**What changed:** frontier/claims/admission-pr-consolidation-lease-ancestry.toml (question narrowed); new idea frontier/claims/take-review-terminal-successor-pr.toml.
**What's next:** Admit `take-review-terminal-successor-pr` first: it has a live victim (#2720), and the open-claim count is over `max_open_claims`. Implementation is a gate change and needs independent exact-head review.
**Caveats:** I did not check the brief's sensors for other PRs in the terminal-successor shape beyond #2720.
**Incidents:** none
**Utility:** 2 | Turns an untakeable CODE RED lineage obstruction into a registered, admissible remedy and keeps a latent deadlock's obligation honest.
**Retain obligations:** 1deca9b37368 | Live case #2405 merged; the latent admission rule is retained narrowed; the sibling terminal-successor case is its own idea.
