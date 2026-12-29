# Matched budget before writing the histogram builder

[Raw calls](results/oracle.tsv) and [all matched rows](results/oracle-blocks.tsv), first five paired serial rounds under [REGISTER](REGISTER.md). No other local benchmarks or builds were running. The [executable scoring rule](prices.py) applied to these rows gives the [decision](results/oracle.txt). Units are milliseconds of CPU for one complete streaming input. Each C and E column is the median of five per-process sums on eligible blocks. Whole calls keep every block. The records count is exact.

| train | rows | records | C0 | E0 | old C | old E | break-even C | C for 5% serial | estimated new C | projected joint ratio | link cut |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| text | 48,967,240 | 20,151,144 | 71.46 | 171.01 | 108.59 | 144.76 | 97.71 | 72.71 | 84.81 | 0.947 | 37.2% |
| e articles | 95,688,265 | 28,236,806 | 115.70 | 375.68 | 155.25 | 271.49 | 219.89 | 168.89 | 136.24 | 0.830 | 38.6% |
| pattern | 100,400,000 | 812,097 | 37.50 | 274.14 | 29.60 | 246.67 | 64.97 | 43.47 | 44.60 | 0.935 | 38.8% |

The estimated C includes all 1,528 text tiles and their worst seam corrections. It misses the 5% serial text budget by 12.10 ms. At the fixed pressure sensitivity, a gain of 12.90 ms locally would need another 20.10 ms out of the 360 ms i9 gap to reach 33 ms. The hypothesized 90 ms allowance therefore clears this screening hurdle. There is no measurement of that recovery. The room on e is especially uncertain. The paired old E ratios are 0.837 [0.679, 1.032] and 0.761 [0.574, 1.009] on text and e, with corresponding paid C+E ratios 1.023 [0.844, 1.241] and 0.918 [0.700, 1.203]. Preserve the earlier paid STOP. The old constructor is a control.

This passes the pre-implementation hurdle. Proceed with the whole-record histogram and one overhang patch per tile. Keep the entire bounded walk of #3513. First use masked indexing by each record's starting coordinate in both loops, with a single range proof from the shipped Runs front for trusted calls. Keep a separate validation path for invalid synthetic records. Use the same real reader for paid timing. No access to held performance data.
