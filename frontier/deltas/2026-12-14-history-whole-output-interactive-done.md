claim: history-whole-output-interactive
by: claude-code
outcome: done
evidence: #3351 (e7429e64, card) and #3360 (1dbc92ba) merged; Documentation site deploy for 1dbc92ba success; live https://lmmx.github.io/mibz2/benchmarks/history/ (bench.js?v=1dbc92ba4d09) checked at about 18:50Z with Playwright in a fresh and a returning (persistent) profile

**What was asked** (owner, 14 December 2026, #3350, strand 3): make whole-output `decode_parallel` a selectable mode of the existing interactive History chart, beside streaming release scaling. It should have independent, comparable histories (absolute MB/s, thread scaling, release comparison) and become a permanent part of release benchmarking. Verify it live in fresh and returning profiles, including switching views. Static tables are not completion.
**What was done (#3360):**
- **The view.** The hero's View control gains *Whole-output decode_parallel* beside *CI, merge by merge* and *Release scaling*, which is now titled as the streaming reader. It reads its own `decode_parallel` section of the hero's asset, generated only from `bench/release-decode-parallel/`, and is never chained with the streaming runs.
- **A record.** Both releases' MB/s by thread count, with the new release's paired wall change and 95% whiskers below. The readout gives CPU time and peak memory.
- **All releases** chains consecutive records on one machine, in absolute MB/s or relative to the oldest. It is offered once two records exist.
- **A timing switch** shows `decode_parallel`'s call alone, offered only where both arms carry `ab`'s spans (#3357).
- **Permanence.** `just bench-release-decode-parallel` runs each release's own `mibz2-whole` (0.5.26 and later) at release scaling's threads, rounds and options. RELEASING §5.2 queues it beside release scaling and requires the view verified live. The first such run is 0.5.27 against 0.5.26.
**Verification.**
- Generator tests: 9 pass, 4 new. The static section is byte-identical to before.
- The recipe ran end to end in a cloud container: v0.5.26 against itself, 2 rounds, 2 and 4 threads. Its record went through the generator and the chart.
- **Live, fresh profile:** opens on CI. Whole-output shows "0.5.26 2440 MB/s at 12 threads, against 1875 MB/s for 0.5.25; wall −23% (−25% to −21%)". The corpus switches. Release scaling still opens on 0.5.26 against 0.5.25.
- **Live, returning profile:** the remembered Whole-output and text view is restored. Switching to Release scaling and CI works. No page errors in either profile.
**Not in scope, observed:**
- The notes panel names 0.5.25 until 0.5.26's CHANGELOG section lands (#3358, release-0-5-26-housekeeping).
- The recipe's `git archive | tar -x` of the Wikidata windows gave short files in the container; extracting the blobs directly worked. `bench-release-scaling` shares that step, and the workstation already has the windows.
- Sibling duplicates history-whole-output-mode and whole-output-history-mode were dropped by their authors (#3356, #3359).
**Utility:** 2 | whole-output decode_parallel, the path of Python's `mibz2.decompress` and of the 6 GB/s campaign, is now an interactive, per-release history.
**Incidents:** none
