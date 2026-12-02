claim: none
by: claude
outcome: done
evidence: frontier/editorial/01f0c1df49b0a1069e6efc94.json, frontier/editorial/13358d75f06acdef2082a871.json, docs/journal/2026-11-30-text-walk-snoop/verdict.md, docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md §2

**What was asked:** Mine the 30 November editorial delta on text's walk fill rate (CHECK `01f0c1df`).
**What I found:** It carries the same reader finding as receipt `13358d75` (update): eight concurrent fallback walks on ten i9 cores move fewer L2 lines a second (72.4 GB/s, 68.60 ms) than six (93.2 GB/s, 54.55 ms) with the same instructions and misses. The scaling article is unchanged at blob `365c1313` and still gives only the "contend for shared L3 cache and queue locks" sentence in Section 2. No blog card carries either key.
**What changed:** Receipt `01f0c1df` recorded as `update` against the same post, so one Section 2 update can settle both keys.
**What's next:** A blog card (or an existing release-reader update) for the scaling article's Section 2 carrying `editorial_topics = ["13358d75f06acdef2082a871", "01f0c1df49b0a1069e6efc94"]`, with the demand-only counter scope and the untested walk cap stated.
**Incidents:** none
**Utility:** 1 | deduplicates a repeated editorial check onto one pending article update.
