claim: release-0-5-24-history
by: antigravity
outcome: done
evidence: PR #2975 merged at 1497fb042606bc62ad2580fcf16b6cc0680762ae; Documentation site run 48295473673 (master 0414feb7, build + deploy-branch success); pages build and deployment run 48299497044 (gh-pages c161de109843d4dfa521cfc26c4cca1529fcb441, success 2026-12-09T12:16:51Z); live https://lmmx.github.io/mibz2/benchmarks/history/ verified in fresh and returning profiles
verdict: done

**Live History deployment verified (RELEASING §5.2 & `stop_test`):**
- **Live JSON assets:** `https://lmmx.github.io/mibz2/assets/release-scaling.json` serves 36 runs with `runs[0].id = "2026-12-09-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.24"` (`ref = "0.5.24"`, `arms = ["0.5.24", "lbzip2 2.5", "0.5.23"]`, `same_bytes = true`). `release-notes.json` serves 0.5.24 with the preserved partial-publication lede and 4 within-mode items.
- **Fresh reader (webview browser + headless Chromium):** `https://lmmx.github.io/mibz2/benchmarks/history/` opens with `Release scaling` selecting `0.5.24 against 0.5.23 · 2026-12-09 · Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz` (`4084 MB/s` at 20T; `lbzip2 2.5 +827%`; `0.5.23 +3.5%`), the updated recorded note under "Release scaling, past 4 threads", and 0.5.24 release notes under the hero.
- **Returning reader (headless Chromium, pre-seeded `localStorage["mibz2-bench"]`):** both `wsNewest = "...-0.5.23", wsRun = "...-0.5.23"` and `wsNewest = "...-0.5.23", wsRun = "all"` automatically open directly in `Release scaling` on `0.5.24 against 0.5.23 · 2026-12-09 · Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz` via `bench.js`'s `wsNewest !== ws[0].id` check.

**What changed:** Marked `release-0-5-24-history` `status = "done"` (`pr = 2975`). Parent claim `release-0-5-24-a6a` retains its owner-only crate-publication `needs_louis` untouched.

**Incidents:** none
**Utility:** 3 | completes the P1 0.5.24 release-scaling History reporting dependency end-to-end including verified fresh and returning live views.
