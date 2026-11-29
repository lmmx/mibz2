claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-29T003300Z-38d730.md, review-2026-11-29T003500Z-7f0650.md, review-2026-11-29T004500Z-b7d2a9.md, review-2026-11-29T004500Z-2cefce.md; hold/release-0-5-19 at 0da68b4; frontier/tools/frontier.py `release` command

**What was asked:** `take one`. Every takeable build claim was blocked or held; `brief` listed four unreviewed incidents.
**What I found:** three reports (38d730, b7d2a9, 7f0650) are recurrences already owned: the review race by #1515's fixed mutex name plus `lease-and-consolidation-freshness`, the refusal misread by `producer-identity-kind` (c). The fourth, 2cefce (a live hold flipped to released by an unknown writer), narrows: the commit's diff (`released` only, no `terminal` key) matches only the plain `release` command, which trusts any session string read off origin. The likeliest writer is a same-kind sibling that misread the claim refusal as acquisition and released "its" hold on leaving.
**What changed:** four receipts (all tracked); one sentence in `producer-identity-kind`'s body extending point (d) from `verify` to `release`.
**What's next:** `producer-identity-kind`'s implementer should bind `verify`, `release` and `renew` to a tool-derived instance, not the lease's session string. This review was the first under the fixed mutex name `incidents/review-<earliest stem>`; a duplicate review after this one would be evidence the convention is not read.
**Caveats:** the 2cefce writer is inferred from diff shape and timing, not observed; a hand-edited lease could produce the same diff.
**Incidents:** none
**Utility:** 2 | turns an unexplained hold release into a concrete authentication gap on `release` with a named owner.
**Friction:** none.
