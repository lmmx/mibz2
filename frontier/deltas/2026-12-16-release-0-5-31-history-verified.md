claim: release-0-5-31
by: claude
outcome: done
verdict: history-verified
evidence: Documentation site run 49777696170 at 682f189a, [runs recorded](2026-12-16-release-0-5-31-history-runs.md), #3555, #3556

# 0.5.31 History views verified

After the site deployed master 682f189a (which includes the recorded runs of #3556), the live History page at /mibz2/benchmarks/history/ was read in headless Chromium in a fresh context and again as a returning visitor. The hero's **Release scaling** view lists "0.5.31 against 0.5.30 · 2026-12-16 · i9-10900K" first, the **Whole-output decode_parallel** view does the same ("All releases (0.5.25 to 0.5.31, chained)"), and the **In-memory reader** view lists the 0.5.31 release run first. The page's release-scaling table for 0.5.31 against 0.5.30 is present. Switching between the three views kept each view's own list. The browser stores only the palette key here, so a returning context had no older view to restore: the returning-visitor case is checked only to that extent.

This closes the post-release reporting: runs recorded, CHANGELOG sentence added, `needs_louis` cleared, the signal-pin defect fixed in #3555 and RELEASING section 5 corrected. Open for the next owner: a release-level Wikidata x4 comparison (the x4 evidence for 0.5.31 is the physical screen of the same placement code), the wikidata-pq bump behind that repository's i9 submit, and the candidates #3502, #3491, #3478 and #3497 to #3503, each needing its own x4 physical admission.
