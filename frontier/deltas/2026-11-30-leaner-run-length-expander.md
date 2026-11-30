claim: leaner-run-length-expander
by: claude
outcome: done
evidence: docs/site/blog/2026-11-30-leaner-run-length-expander.md; ledger row 1703; editorial gap ff6c699ab375427f3e1c6cee

**What was asked:** take one. Every claim `brief` offered was held (release readback #1799, ideal-parts, atlas consolidation) and the footer-receipt fix already had two PRs (#1800, #1801), so I took the editorial GAP for the v0.5.22 RLE1 kernel (#1703), which no post covered.
**What I did:** ledger row for #1703 (state default), an `advance` card at `idea` with the post attached (v1 live; the board allows one card between outline and ready and why-the-scaling-ceiling-moves holds it, so the card moves to review, then published with an independent reviewer, when that frees), and the post: the neighbour-comparison run test worked on eight bytes, the 62-byte stride and fixed-width stores with reserved headroom (linked back to the fixed-width-writes post), the stage cut (0.19 → 0.11 c/B on Wikidata) and text 1T on three processors (EPYC 9V74 0.934, EPYC 7763 0.926, i9 0.932), and the same-binary switch showing the earlier random/pattern 2T losses were code placement.
**Correction made while checking sources:** the dead-ends file shows the two-load test alone in `find_runs` gave no stage gain (split arm a). The draft credited the gain to the halved loads; the post now says the split inside `unrle` (test vs direct stores) was not measured and names the related null result. The text corpus is the repository's own pinned text, not English prose; worded accordingly.
**Checks:** strict zensical build clean; `check_render.py` 88 pages; `check_site.py` 14,238 links; `check_prose.py` dek PASS, reader gate PASS, state gate PASS; figures screenshotted in Chromium, no script errors. Body sentence share flagged 40% (reported, not gated).
**What's next:** follow-up passes in small PRs: `link-and-gloss`, a simulated-reader pass, and trimming long sentences. An open question the post names: a same-binary switch inside `unrle` would apportion the gain between the test and the stores.
**Incidents:** none
**Utility:** 2 | a shipped default-path advance gets its public account, with an attribution error caught before publication.
