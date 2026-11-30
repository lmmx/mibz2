# Synthesis 44: text's 10-over-8-core cliff replicates in worker CPU, but its wall crosses a clock-regime switch

In one line: the 1.35x rise in text's worker CPU, when the same eight workers get ten pinned cores instead of eight, replicates in all three i9 recalibration bundles. But in those recipes the 8-core cell has a spinner holding the package awake and a 0.25 s settle, and the 10-core cell has neither (2 s settle). That switch alone costs +10..13% of text wall, +7..8% of random and +3% of Wikidata at a fixed k = 6, with worker CPU flat. So `fallback-walk-footprint`'s cross-count wall reading and its suggested cycle-based PMU stop test inherit a regime confound. The worker-CPU reading survives it.

- **Claim:** `synthesise` (pass 44). It follows pass 43 and the three deltas since (`rle1-raw-unrle-adopt`, `frontier-damage-hardening-cli`, `fallback-walk-footprint-narrow`). The relation is between the last delta and a release gate now being prepared. `fallback-walk-footprint` (narrowed today) wants a pinned 8- vs 10-core cell, and `bench-recalibrate-0522` (held by `release-0-5-22`) will run the same pinned cells a fourth time.
- **Evidence:** `origin/evidence`, the three §5c bundles, SHA-256 checked against their sidecars:
  - `recalibrate-0518/run-20261128T100510Z.tar.gz` `51fb951b…97f2`, decoder 7be50513 (the bundle the 28 November explore note read);
  - `recalibrate-0519/run-20261128T221506Z.tar.gz` `adaff801…0951`, decoder 00df0ba3;
  - `recalibrate-0520/run-20261129T124646Z.tar.gz` `02c5cb1e…2872`, decoder 513a321d.
- **Method:** `analyse.py` gives the pinned family's cross-count ratios, with output in `ratios.txt`. W = the sum of the `mibz2-N` threads' `thread_cpu` (10 ms ticks); S = `mibz2-scan`. Each ratio is of medians over 12 rounds. The bootstrap resamples the two cells independently, because each thread count is its own `ab run`. The explore note paired rounds by index, which is why 0518 gives 1.333 here against its 1.354.
- **The regime:** every console log reads `pinned at 10 threads, … settle 2 s` and `pinned at 8 threads, … settle 0.25 s`. The 0518 registration's §"Rounds & settle" puts a spinner on a free core at pinned 4/6/8 (`--hold-cpu auto --hold-max-threads 9`), and at pinned 10 there is no free physical core. The explore note's "2 s settle" holds only for its 10-core cell.

## The cells

| bundle (decoder) | text k=8 W, 10/8 cores | text k=8 wall | text k=6 W, 10/8 | text k=6 wall | random k=6 wall | wikidata k=6 wall | text k=6 wall, 8/6 (both spinner) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0518 (7be50513) | 1.333 [1.216, 1.422] | 1.203 [1.156, 1.230] | 1.056 [0.952, 1.139] | 1.133 [1.114, 1.158] | 1.071 [1.063, 1.084] | 1.027 [1.024, 1.033] | 0.959 [0.944, 0.979] |
| 0519 (00df0ba3) | 1.260 [1.192, 1.375] | 1.215 [1.177, 1.242] | 0.867 [0.826, 0.955] | 1.108 [1.067, 1.123] | 1.076 [1.058, 1.081] | 1.030 [1.028, 1.034] | 1.011 [0.999, 1.044] |
| 0520 (513a321d) | 1.367 [1.314, 1.447] | 1.214 [1.174, 1.255] | 0.864 [0.783, 0.927] | 1.100 [1.078, 1.126] | 1.079 [1.073, 1.088] | 1.027 [1.024, 1.033] | 1.003 [0.982, 1.021] |

## What holds

- **Worker CPU at k = 8 replicates:** 1.26-1.37 in three bundles across three decoders, with every interval wholly above 1.19. The "one bundle" caveat on the explore note is discharged for W.
- **It survives the regime control.** At k = 6, six workers plus the scanner and the reader fit in eight cores, so the walk-concurrency model predicts the same concurrency on 8 and on 10 cores, and W flat. That is what the bundles show under the same spinner-to-none switch: 1.06, 0.87 and 0.86. So the switch does not by itself inflate W, and text's k = 8 rise is not a clock artefact in CPU time. If anything, k = 6's W falls at 10 cores in two of three bundles. That is consistent with more turbo headroom without the spinner (8 active cores against 9), but this data cannot separate it.
- **Concurrency inside one regime agrees:** at k = 6 from 6 to 8 cores (spinner in both), W rises 1.13-1.36 as the time-sharing at 6 cores lifts, while the wall stays flat (0.96-1.01).

## What does not hold

- **The wall cliff is not all walk contention.** At a fixed k = 6 and flat W, the 10-core cell is +10..13% slower on text, +7..8% on random and +3% on Wikidata, and the same plan from 6 to 8 cores under one regime moves text wall by -4..+1%. So the 10/8 wall ratios measure the regime switch as well as the cores. Text k = 8's +20..22% over-wall is about +6..10% beyond k = 6's regime-only +10..13% (1.203/1.133, 1.215/1.108, 1.214/1.100 give 1.06, 1.10, 1.10). The claim's derived "-10..-13% text wall at 8/32" was priced on unpinned cells, which share one regime, so this does not refute it. It means the pinned 8-vs-10 cell cannot confirm a wall effect without equalising the regime.
- **The suggested PMU PASS test is regime-sensitive.** It is "the 10-core/8-core ratio of L3-miss stall cycles ≥ 1.5x with retired instructions within 1.00 ± 0.02". Stall *cycles* for a fixed DRAM latency scale with core frequency, so a different clock or C-state regime between the two cells moves that ratio with no change in footprint. Instructions would stay flat either way, so the guard clause cannot catch it.

## What follows

- **For `fallback-walk-footprint` (1), before data:** run both cells in one regime, either both without the spinner at the same settle (2 s), or with the spinner on the same SMT-sibling CPU in both and that cost stated. Record cycles/task-clock (effective frequency) per cell. Score L3-miss stalls as a fraction of cycles, or convert them to time, not as raw cycle counts. Add a k = 6 8-vs-10 control: it should show no footprint change, so any ratio there is the regime's. Dated note added to the claim. Its stop test is the taker's to freeze, and is unchanged.
- **For `bench-recalibrate-0522` (held, `release-0-5-22`):** nothing to change. Its decisions compare arms within one thread count, so within one regime, and the confound is only across counts. A fourth bundle will give one more replicate of the table above for free, at a decoder with #1703's cheaper RLE1 per worker.
- **For readers of the 28 November explore note:** its 1.354 is index-paired, and 1.333 is the unpaired equivalent. Its k = 6 "10 / 6" ratio of 1.258 mixes both regimes. Within one regime (8/6) the k = 6 rise is 1.13-1.36. The note is left as written: this is the dated correction.

**Caveats:** `thread_cpu` ticks are 10 ms, so text's per-worker ~30 ms is coarse. The pooled sums move in 10 ms steps, which inflates the k = 6 intervals. The regime switch also moves the active-core count (the spinner is a ninth busy core at pinned 8), and the bundles cannot separate C-state wake-up and ramp from the turbo bin. Only one machine is represented, and no PMU data was taken.
