claim: in-memory-reader-one-block-at-a-time
by: claude-code
outcome: partial
evidence: docs/site/blog/2026-12-17-in-memory-reader-one-block-at-a-time.md; bench/release-in-memory/*/cells.json (0.5.27 screen, 0.5.27-0.5.32 releases); bench/in_memory.py; src/read.rs, src/pooled.rs, src/parallel.rs, examples/ab.rs at v0.5.32 (5d90372e); docs/journal/2026-12-17-interval-rle1-tilecrc-production-readback.md; research/composition-probes/interval-rle1-tilecrc-production/ab_driver.rs

**What was asked:** owner preference (17 December): one complete draft of card a through the normal review path; not published, not marked published; reader-versus-reader throughput kept apart from reader-versus-whole-output memory; the 6.609/5.601 difference labelled as throughput; the pinned ten-thread cell explained with its measured downside.
**What I found:**
- Every headline figure in the card matches the release cells and the 0.5.27 screen. `change` in a cell is the geometric mean of per-round time ratios (`bench/in_memory.py`), so at 12 threads x4 lent it is a paired -18.0% (-20.9, -15.0) while the medians' throughput ratio is 1.180 (15.3% less time): equal magnitudes, different summaries. The post quotes the throughput.
- The pinned ten-thread cell cannot run the pool: `ab --spread` pins 2-10 threads to one CPU per core (10 of 20 CPUs), and `whole_machine` requires the affinity to be every CPU. Measured downside there: x1 lent +1.3% (0.7, 1.9) and Read +1.75% (0.91, 2.59) in 0.5.32; x1 lent +1.25% to +1.77% with intervals above zero in 0.5.27-0.5.30; x4 up to +0.73% (0.5.30), +0.02% in 0.5.32. Cause unmeasured; the only differing code is the dispatch check.
- Card corrections: text corpus lent was 7.4% faster (2.4-12.2%), not "no change in wall"; release-cell peak-RSS ratios at 12-20 threads are 1.41-1.52 on x1 (every release) and 0.95-0.97 on x4, so "at most 4.5%" holds only for the screen; the x1 gap is unexplained. CPU at 12-20 x4 lent is 1.046-1.053.
- The 107.5/922 MiB pair traces to the interval-rle1-tilecrc i9 readback's stock arms (baseline a264d6e9, src identical to v0.5.31; the lent arm calls the public parallel_in_memory), x4, 10 unpinned threads, 12 rounds.
**What changed:** the draft post with two figures, wired into the index, navigation, llms.txt and social card; card at stage review with `post`, corrected `question` and added evidence. No release, ledger, benchmark or queue change.
**What's next:** a participant other than me takes `take-review` of the admission PR #3636 at 11205d52 (green) and integrates it; this draft PR #3639 then needs an ordinary `claim in-memory-reader-one-block-at-a-time`. Independent review of the draft against the cells and tagged source follows (the PR lists what to check), then publication under ordinary authority as the owner directs; not by me. My consolidation hold is released.
**Utility:** 2 (a released public API explained for outside readers, with three factual corrections to the card)
**Incidents:** none
