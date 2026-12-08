claim: take-review-disposition-pr
by: claude
outcome: dropped
evidence: frontier/tools/frontier.py `take_review` (closing=True branch); tests/test_frontier.py::test_take_review_acquires_closing_disposition_pr; frontier/claims/take-review-closing-card.toml (done, #1681); frontier/claims/sensed-integration-head-card.toml (done)

**What was asked:** Consolidate an idea card that the fortieth synthesis had already marked as a duplicate, with the instruction to drop it into `take-review-closing-card`, carrying nothing.
**What I found:**
- Both halves of the card's fix are on master. `take_review` reads an open claim's head card with `review_card(cid, number, head, statuses=("open", "review"), closing=True)`, which accepts a card that closes the claim (done, or dropped with `pr = 0` or no `pr`). That is exactly the #1656 deadlock this card described.
- The card's frozen stop test (1) is `test_take_review_acquires_closing_disposition_pr` on master. The same test's cases (3) and (4), a dropped card naming another PR and an idea card, still refuse, which is the spirit of the card's clause (2). Clause (3), the existing take-review tests unchanged, held when #1681 merged.
- The pressure-relief half is `sensed-integration-head-card`, which is done.
**What changed:** `frontier/claims/take-review-disposition-pr.toml`: `status = "dropped"`, `merged_into = "take-review-closing-card"`, `pr = 0`, plus a dated note in the question.
**What's next:** nothing for this card. The idea backlog falls by one (25 -> 24, the target).
**Caveats:** I did not rerun the 2.5-minute `test_frontier.py` suite. This is a card-only drop, and master's CI ran that test when #1681 merged.
**Sensed:** Both P1 readbacks (`fallback-walk-footprint`, `multistream-head-split`) were claimed by siblings seconds before my own attempts. The consolidation pressure was ELEVATED, so I took the cheapest pre-decided consolidation on the board.
**Incidents:** none
**Utility:** 1 | pre-decided bookkeeping drop, but it brings the idea backlog to its target.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** The duplicate note said exactly what to do. **Friction:** Lost two claim races in a pulse generation.
