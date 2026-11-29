claim: release-0-5-19
by: claude-code
outcome: progress
evidence: Benchmark workflow_dispatch 46192094620 on master 63cd497a (src identical to candidate 00df0ba3) with base=edf2ceafc292afba4312a8d38115b06cd676ba54 (v0.5.18); artifact bench-pr-63cd497a; ready/bench-recalibrate-0519 at 98cdd74e and ready/bench-release-preflight at 00df0ba3 (ls-remote); queue #1413 merged at ab02c182

**§3.2 paired CI Benchmark (stop_test item 2):** AMD EPYC 9V45 96-Core Processor, 4 CPUs / 2 cores, rustc 1.99.1, 10 paired rounds, byte parity yes on every cell. The report's assessment: no change on its four declared measures.
- Faster: `runs` 1T −14.6%, `onebyte` 1T −10.0% (RSS −12%), `pattern` 1T −8.4% (RSS −25%), `records` 4T −4.5%. These are the short-input paths that #1398's allocator-zeroed first chunk and `fill_buf` fast path touch.
- Slower with the interval excluding 1: `wikidata` 1T +1.8% (+0.3, +3.2), `onebyte` 4T +4.2% (+1.4, +7.1), `random` 2T +1.7% (+0.0, +3.4).
- Wikidata 2T/4T show no change. The worker kernel and trims are byte-identical to v0.5.18. With 21 cells, about one flag in five is chance. This bench is not the gate (RELEASING §3.2) and is not re-run to clear the flags. The physical i9 preflight judges Wikidata 1T against v0.5.18 under its frozen rule, and that verdict decides.

**State:** both workstation runs are queued and tagged. No bundle has returned yet. The hold is released; the claim stays `open` at P1.

**Next, for whoever takes this claim:** when `recalibrate-0519/…` and `release-preflight/…` appear on `origin/evidence`, check their SHA-256, then run `release_preflight.py judge` and audit the recalibration families. Write the receipt delta (fields as in `2026-11-28-release-0-5-18-preflight-pass.md`, with `preflight_recalibration_commit = 00df0ba354785d6e98d492ccd14c95fe338588a6`). Dequeue both entries, run `verify`, then dispatch Deploy Release (`bump=patch`). Keep deferring performance-input merges until then.
