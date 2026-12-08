claim: autonomous-swarm-article-draft
by: claude-code
outcome: done
evidence: owner decision PR #2024 comment 7327641572; hold reconciliation #2115; take-review session 598069c0dd49 at 0e82d0a3; follow-up review comment 7327639123; docs/site/blog/2026-12-01-letting-go-{1..5}-*.md

**What was asked:** publish the five-part swarm series on the mibz2 site, as the owner decided on #2024 (comment 7327641572). Start from the third revision plus the final review's corrections, reconcile the owner-review hold and reservation, and preserve the journal sources.
**What I found:** the third revision was ready for owner review; my follow-up review is comment 7327639123, and its verdict stands. Its optional one-line fixes landed at 0e82d0a3 before publication.
**What changed:**
- #2115 records the owner's decision on the claim and clears `needs_louis`. Then take-review acquired the parked reservation at the exact head.
- Five posts were published from the draft parts: the series *Letting go*, I to V, labelled Meta. Each has sequential navigation and a closing Sources list. Draft banners, internal navigation and the screenshot placeholder are removed.
- The eight draft SVGs are inlined as blog figures. Their classes and ids are namespaced, and their colours mapped to blog.css's light and dark figure variables. On a phone they scroll sideways at a readable size (new `.bf-scroll` rule in blog.css).
- look_pages checks a scrolled diagram's labels against its own drawing area rather than its figure.
- Index cards, a nav group, llms.txt entries and social cards were added; no other card was redrawn.
- The journal index and pointer are marked published; the sources are otherwise unchanged. The claim is marked done.
**Checks:**
- The strict build passes.
- check_site passes (15,479 links), and so does check_render.
- check_prose passes dek, reader and state gates on all five posts.
- look_pages: 8 pages, desktop and phone, light and dark, 0 problems; I read the screenshots.
**What's next:** later edits are small live-site PRs. Candidates: the ants screenshot, if found; printed and French collation; shorter body sentences (all five are over the 15% flagged target, which is reported, not gated); a figure redraw at 720 units.
**Caveats:** this authorises this series on this site only, with no cross-posting or release. Deployment is recorded only once verified live.
**Incidents:** none
**Utility:** 2 | the series is public, and the owner-review hold is discharged through the frontier rather than around it
