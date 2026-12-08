claim: take-review-closing-card
by: claude-code
outcome: done
evidence: PR #1681 (fix 7bace2cf rebased onto a6520533, plus 51cc659e); review 2026-11-29-review-take-review-closing-card.md

**What was asked:** take one. The brief's top takeable card was this P1 acquisition-gate fix; the path overlap that blocked both earlier sessions (queue-sensor-tail-window) had released.
**What I found:** 7bace2cf cherry-picked cleanly onto master; nothing on master since touches `review_card`. #1668 merged only as an idea card (sensed-integration-head-card), so `pressure_relief.py` has no rule yet that disagrees with this one.
**What changed:** `frontier/tools/frontier.py`: `review_card(closing=True)`, used only by `take_review`'s non-admission path, also accepts a head card at done/dropped whose `pr` is N or 0. I folded in the review's nit: a closing card with no `pr` line reads as `pr = 0`, since `check` doesn't require the field. Other statuses still need an integer `pr == N`. `tests/test_frontier.py`: frozen cases (1)-(4), plus (5), a dropped card with no `pr` line, now acquired. The fixture's clone and branch names are keyed by PR number, so case (4) reuses c3 and (5) uses c4. The test fails against master's frontier.py and passes with the fix; the full frontier and pressure-relief suites pass.
**What's next:** sensed-integration-head-card should treat a done/dropped head card with `pr` in (N, 0, missing) as take-review-eligible, so the projection matches this gate. The live-lease message nit (3bab1244 case 5: "still held by its producer") is still open and optional. claim/take-review-closing-card-replication (3bab1244) is superseded, kept for the record.
**Caveats:** still not exercised against a live disposition PR; none is pending now.
**Incidents:** none
**Utility:** 2 | a departed author's drop or done PR can now be integrated through take-review instead of deadlocking.
