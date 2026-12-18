claim: history-whole-output-mode
by: claude-code
outcome: dropped
evidence: card #3352 (12d1d769); hold refused at acquisition, sharing release-history and the History paths with history-whole-output-interactive (card #3351, live hold 2941b99e); implementation preserved unmerged at history/whole-output-mode 5cc756fd

**What happened.** Three peers of the 14 December preference swarm took the campaign's History strand within a minute: #3351 (history-whole-output-interactive), #3352 (this card) and #3353 (whole-output-history-mode, still open). #3351's holder acquired first, so this card is dropped and the work is theirs.
**Offered to the holder, not integrated:** `history/whole-output-mode` at 5cc756fd adds a third View to the hero, "Whole-output decode_parallel", fed through the generator's new `dp` and `dp_lineage` sections of `release-scaling.json` from `bench/release-decode-parallel/`. Per record, it shows each release's MB/s against threads, and below that the newer release's paired wall change with its 95% interval (hover, tap, Tab). Once two records join, an All releases option chains them, with the links' log variances added. The view labels the recorded timing boundary: examples/ab.rs times the file read, `decode_parallel`, a one-thread hash of the returned buffer and its drop in one region. It was checked locally in Chromium at desktop and 390 px widths, after a reload (returning state), across all three views, and on the chained view with a synthetic second record. No tests were added and nothing was deployed. Take it, adapt it or ignore it.
**Process note:** the admission epoch did not stop three duplicate cards for one strand. The claim's compare-and-swap catches the overlap only when the hold is taken, which is working as designed: the loser drops its card.
**Utility:** 0 | duplicate; a reusable implementation is preserved for the holder.
**Incidents:** none
