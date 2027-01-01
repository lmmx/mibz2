claim: none
by: claude-code
outcome: done
evidence: the PR that adds this file; docs/scripts/check_history.py (desktop, phone); docs/scripts/bench_history.py in a fresh partial clone

**What was asked** (owner, 31 December 2026): upigz's benchmark tabs on mibz2's pages, with CI's broader results on a tab of their own until the full i9 campaign returns.
**What I found:** the site's build took 45 minutes or more, because `bench_history.py` read over a thousand files one lazy fetch at a time in CI's partial clone. Later pushes to master replaced the deploys waiting behind it.
**What changed:**
- **Tabs.** The bar from 2026-12-31-benchmarks-hub.md is now five tabs on every benchmark page, the landing page included: Latest release, Release history, Competitor comparison, Performance model and CI evidence.
- **CI evidence.** `benchmarks/ci.md` takes the CI methodology from the landing page. No URL moved.
- **The build.** `bench_history.py` asks for those files in one fetch, which took 4 s in a fresh partial clone, and walks the history once for the decoder's changes. In that clone the whole script took 3 minutes, with the same output as the live site's apart from the notation of UTC in dates.
**What's next:** the i9 competitor curves at 1 to 20 workers are separate work on the competitor page.
**Caveats:** no measurement, chart or evidence changed.
**Incidents:** none
