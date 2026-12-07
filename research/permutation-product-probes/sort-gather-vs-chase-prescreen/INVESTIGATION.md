# Investigation record: sort-gather-vs-chase-prescreen (append-only)

- 2026-12-07 23:40Z. Registration frozen at `b046361c` (base `cc5ce8cb`).
- 2026-12-07 23:50Z. Kernels and tests at `da0900dc`: exhaustive single cycles m <= 7 with every
  head, random cycles to 116,600; all methods agree. Smoke run at m = 116,600 (not recorded) showed
  tick-granular schedstat; amendment 1 (batched samples) and the kernel-quality note added before
  any recorded data.
- 2026-12-08 00:00Z. `data/run1.tsv`: all seven sizes, 12 methods, 7 rotated rounds (about 10 min
  CPU). 30 VOID cells, mostly chase cells.
- 2026-12-08 00:10Z. `data/retry.tsv`: the one permitted retry, six sizes (2^24 had no VOID).
  The summariser takes a VOID cell's retry. Decision cell chase-4-full at 116,600 stays VOID
  (2.256). Verdict VOID under the frozen rule; sample-wise dominance reported separately in the
  receipt, `frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md`.
- Total measurement CPU about 16 minutes, inside the 30-minute budget. No queue or workstation use.
