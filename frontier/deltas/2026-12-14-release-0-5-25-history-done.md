claim: release-0-5-25-history
by: claude-code
outcome: done
evidence: #3316 merged at e3ad9b521aebc29ea934e345b46d80811fd543ce; Documentation site run 49261889577 (build, pages, deploy-branch success; gh-pages 91d48cf0 "Deploy the documentation site from e3ad9b52"); Pages deployment run 49267197315 success; live https://lmmx.github.io/mibz2/assets/release-scaling.json serves 37 runs, runs[0] 2026-12-14-…-0.5.25 (ref 0.5.25, arms 0.5.25 / lbzip2 2.5 / 0.5.24) from 10:49:42Z
verdict: done

**Live History verified (RELEASING §5.2, headless Chromium, https://lmmx.github.io/mibz2/benchmarks/history/):**
- **Fresh reader:** choosing the hero's Release scaling view selects `0.5.25 against 0.5.24 · 2026-12-14 · Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz`, with the absolute chart "MB/s of output (median of the rounds)" drawn for 0.5.25, 0.5.24 and lbzip2 at all eight thread counts (1–20); lead: "0.5.25 4157 MB/s" at 20 threads, 0.5.24 +2.8% (−0.8% to +6.5%). "All releases" now reads 0.2.1 to 0.5.25.
- **Returning readers** (pre-seeded `localStorage["mibz2-bench"]` with `tView = ws`, `wsNewest` = the 0.5.24 run and `wsRun` either that run or `all`): both open directly on `0.5.25 against 0.5.24` with the same curves.
- **Page prose:** "Release scaling, past 4 threads" names the 0.5.25 run and links its readback.

**Process note:** the deploy waited behind a busy Actions queue; three leftover runs of the already-merged #3316 (site preview, Test, CI) were cancelled to free slots. One Pages deployment (for gh-pages 91d48cf0) was cancelled by the next gh-pages push, whose deployment carried the same build.

**Utility:** 3 | completes the 0.5.25 release-scaling History reporting end to end.
