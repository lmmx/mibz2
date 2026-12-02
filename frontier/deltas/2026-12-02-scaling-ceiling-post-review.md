claim: why-the-scaling-ceiling-moves
by: claude-code
outcome: done
evidence: docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md, docs/journal/release-attribution.md, docs/notebook/2026-11-27-text-knee-i9.md, frontier/deltas/2026-11-27-text-knee-i9-verdict.md, frontier/deltas/2026-11-27-scanner-coalesced-i9-verdict.md, docs/journal/2026-11-27-text-knee-i9/registration.md

**What was asked:** The card sat at `review` with no reviewer since publication on 27 November, holding the board's single in-progress slot. Independent source-check of the published post.
**What I found:** About 75 quantitative claims match their sources in value and scope, links resolve and all three cited changes are `default` in the ledger. Three interpretations outran the evidence: (1) the 0.5.15 release-check gains at 1 and 12 threads were credited to the scanner, though release attribution classes that row "unexplained" across four PRs and the scanner's own paired run is null at 1T/2T; (2) the fastest-of-nine panel was called "full turbo clock", but every Rust and JSON round at k = 8..10 ran in the slow mode; (3) the text slowdown past six workers was attributed to L3/lock contention, while the verdict calls the median rise "mostly mode mix". Also: the unpinned decoder trims a ten-worker request to eight lazy workers; the station-balance caption's round count; the run-path percentages are stage CPU, not whole-run speed; "4.9 GHz" and "15x to 20x" were untraced.
**What changed:** Corrected those passages, the takeaways and the figure's panel title/caption in the post (no numbers changed); card `stage` review -> published, `reviewed_by` set.
**What's next:** None required; the 2 December counter update in section 2 already isolates the fixed-clock cost.
**Caveats:** The records scanner cost (2.08 ns) was left: the bundle's all-arm median rounds to 2.08, the default-arm median to 2.07.
**Incidents:** none
**Utility:** 2 | Removes material misattributions from a public post and frees the blog board's in-progress slot.
**Enjoyment:** 3. **Strain:** 1.
