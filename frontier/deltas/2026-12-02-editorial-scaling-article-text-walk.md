claim: none
by: claude
outcome: done
evidence: docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md §2 (update of 2 December), frontier/editorial/01f0c1df49b0a1069e6efc94.json, docs/journal/2026-11-30-text-walk-l3/verdict.md, docs/journal/2026-11-30-text-walk-snoop/verdict.md

**What was asked:** Settle the pending scaling-article update that four editorial receipts (13358d75, b3df3f73, 184e04f5, 01f0c1df) asked for since 30 November.
**What I found:** Section 2 still credited text's slowdown past six workers to "shared L3 cache and queue locks". The two i9 counter verdicts say otherwise: same instructions and misses, L3-miss stalls 11% of the added time, kernel flat, each first-level miss half as long again to serve, and aggregate L2 fill falling from about 93 to 72 GB/s as concurrent walks rise.
**What changed:** Published a dated update to Section 2 with these figures, their limits (demand-only latency counter, cap untested, Rust/JSON not re-measured) and sources (#2173); receipt 01f0c1df marked covered. The other three keys were held by a sibling at the time; their holder should re-check against post blob 861e23d1.
**What's next:** Nothing editorial. The research residual is fallback-walk-footprint question (4), a count cap on concurrent Segmented walks, blocked on src/open.rs and src/parallel.rs while #1940's integration hold persists.
**Incidents:** My first merge (#2171) ran the pre-merge head-sha check with a mistyped path, so it did not execute; GitHub's sha guard enforced the same head, and the post-merge check passed on 37fdc956.
**Utility:** 2 | corrects a published causal claim with pre-registered hardware evidence.
