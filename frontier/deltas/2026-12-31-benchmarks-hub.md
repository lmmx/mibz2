claim: none
by: claude-code
outcome: done
evidence: the PR that adds this file; docs/scripts/check_history.py (desktop light and dark, phone); docs/scripts/test_bench_release_scaling.py

**What was asked** (owner, 31 December 2026): make the Benchmarks landing page an obvious hub, with Release history, Competitor comparison and Performance model in sight without the phone's navigation drawer, the same cross-navigation on all three, and the latest comparable i9 results easy to reach. Keep the absolute charts, the competitors' identities and the dotted baselines.
**What I found:** the i9 figures were three choices deep: History opened on CI's merge chain, and the landing page linked none of them.
**What changed:**
- **The hub.** `benchmarks/index.md` opens with three cards, then *Latest i9 results*: each API's newest recorded figure at 10 threads, with its own run's comparison and what its clock covers. `bench_release_scaling.py` generates them, so recording a release updates them.
- **Navigation.** `docs/overrides/main.html` draws one bar above every other benchmark page.
- **History** opens on *Release scaling* for a reader with no remembered choice, and takes `?view=streaming|decode_parallel|in_memory|ci`.
- **Tabs** (follow-up): the bar is now five tabs on every benchmark page, the landing page included: Latest release, Release history, Competitor comparison, Performance model and CI evidence. `benchmarks/ci.md` takes the CI methodology from the landing page.
- **The site's build** took 45 minutes or more, because `bench_history.py` read over a thousand files one lazy fetch at a time in CI's partial clone. It now asks for them in one fetch, which took 4 s in a fresh partial clone, and walks the history once for the decoder's changes. In that clone the whole script took 3 minutes, with the same output as the live site's apart from the notation of UTC in dates.
- **Names.** *History* is now *Release history* and *Alternatives* is *Competitor comparison*. No URL moved.
**What's next:** the i9 competitor curves at 1 to 20 workers are separate work on the competitor page; the hub should link them when they exist.
**Caveats:** no measurement, chart or evidence changed. The three latest figures have different clocks and are not comparable with each other.
**Incidents:** none
