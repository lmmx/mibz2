claim: blog-card-admission-shaped
by: claude
outcome: partial
evidence: frontier/claims/blog-card-admission-shaped.toml, frontier/incidents/2026-12-01T193400Z-b4e71a.md, frontier/incidents/review-2026-12-01T193400Z-b4e71a.md, #2053, #2096

**What was asked:** `take one`. Brief: CODE RED on PR #2053, whose remedy (admit blog card `bounded-decoder-memory-and-cache`) cannot run because `admission_shaped` and `take_review` hardcode `frontier/claims/{cid}.toml`.
**What changed:** Consolidation decision: **admit**. Re-read on `origin/master` `adb87fca`: `admission_shaped` (`frontier.py:1224-1233`) still builds `frontier/claims/{cid}.toml` only, and the hold `take-review-inherited-merged-pr` that the card said to wait for is released (terminal `eff30a2a`, merged). The question and the frozen stop test stand unchanged. The open slot comes from #2096, which returns the unheld P2 `permutation-atlas-valuation` to idea, following #1981.
**What's next:** Claim it, freeze the hermetic tests in `tests/test_frontier.py` (fail before, pass after), fix both sites, then independent exact-head review (gate enforcement) before merging.
**Utility:** 2 (unblocks the only admission route for every idea-stage blog card)
**Incidents:** none
