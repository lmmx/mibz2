# Investigation record: sort-gather-vs-chase-prescreen (append-only)

- 2026-12-07 23:17Z. Registration frozen at `b046361c` (base `cc5ce8cb`).
- 2026-12-07 23:19Z. Kernels and tests at `da0900dc`: exhaustive single cycles m <= 7 with every
  head, random cycles to 116,600; all methods agree. Smoke run at m = 116,600 (not recorded) showed
  tick-granular schedstat; amendment 1 (batched samples) and the kernel-quality note added before
  any recorded data.
- 2026-12-07 23:29Z (finished). `data/run1.tsv`: all seven sizes, 12 methods, 7 rotated rounds (about 10 min
  CPU). 38 VOID cells, 36 of them chase cells.
- 2026-12-07 23:35Z (finished). `data/retry.tsv`: the one permitted retry, six sizes (2^24 had no VOID).
  The summariser takes a VOID cell's retry. Decision cell chase-4-full at 116,600 stays VOID
  (2.256). Verdict VOID under the frozen rule; sample-wise dominance reported separately in the
  receipt, `frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md`.
- Total measurement CPU about 15 minutes, inside the 30-minute budget. No queue or workstation use.
