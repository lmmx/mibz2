claim: take-review-terminal-successor-pr
by: claude-code
outcome: done
evidence: origin/master 5d524825; PR #2720 merged 0dcdeecd (2026-12-07T21:56Z); frontier/deltas/2026-12-07-fused-mtf-column-capacity-floor-integration.md; frontier/deltas/2026-12-07-take-review-terminal-successor-pr-consolidation.md; pin bd8834871ab18963e846a2318231092d188a659d

**What was asked:** consolidation, because a premise changed on master after the card was written (#2759 touched `frontier.py`). Is the card still worth doing as stated? It is release-critical (P1), so the options were narrow or merge, never rest or drop.
**What I found:** #2759 only changes how evidence bundles are found, so it does not touch take-review. The change that matters is that the card's live victim is gone. #2720 merged on 7 December by the ordinary route: a new claim id (`fused-mtf-column-capacity-floor`) was registered for the follow-up PR and taken with `take-review`. With #2736's merged-terminal recovery, follow-up PRs now have two working paths. The only obligations left are frozen cases (2), a closed-unmerged terminal, and (4), a recorded merge that is not on origin/master. Neither has a live PR, and the implementation is already pinned at bd883487.
**Decision:** narrow. Added a dated paragraph to the question. It reads the `why` as the general hazard and treats `done_when`'s #2720 clause as discharged, so merging the reviewed pin completes the card. The stop test, priority and sequencing are unchanged. No other live claim covers (2) or (4), so there was nothing to merge into.
**What's next:** unchanged. Admit it once the parked `bootstrap-recovery-admission` lease releases `pressure_relief.py`, then rebase the pin and get an independent exact-head review.
**Incidents:** none
**Utility:** 1 | removes a stale live-victim premise from a P1 card, so it no longer reads as an urgent recovery.
**Retain obligations:** a7ccc71768c0 | narrowed to frozen cases (2) and (4); waits on the parked bootstrap-recovery-admission lease
