# Results, 1 January 2027

Sections 1 to 4 are about the first candidate, `69d30545f`, which was never queued. Section 5 is about the revised one, `477c99dea`, which is registered.

A 4-CPU cloud VM (Xeon, 2.8 GHz, L3 shared with other tenants). No i9 run. Candidate `69d30545f` against 0.5.42 (`d7bb84749`).

## 1. Paired readings

16 interleaved pairs a cell, ordinary `BzReader::parallel` through `Read`; ratio of wall times with its 95% interval, then medians. D is the default code layout, J the one with branches kept off 32-byte boundaries. J was not run at 1 thread. The new reader is used at 4 threads and not below.

| layout | threads | file | wall ratio | wall, ms | CPU ratio | peak RSS, MiB |
|---|---|---|---|---|---|---|
| D | 1 | pattern-gen | 0.122 [0.109, 0.136] | 196.5 to 22.4 | 0.121 | 14.5 to 14.5 |
| D | 1 | pattern | 0.178 [0.159, 0.199] | 31.3 to 5.1 | 0.219 | 14.5 to 14.5 |
| D | 1 | onebyte | 1.011 [0.944, 1.082] | 6.3 to 7.0 | 1.065 | 14.6 to 14.6 |
| D | 1 | runs | 0.952 [0.826, 1.097] | 4.3 to 4.5 | 0.984 | 14.6 to 14.6 |
| D | 1 | wikidata | 0.909 [0.832, 0.992] | 425.9 to 407.2 | 0.955 | 17.1 to 17.5 |
| D | 1 | text | 0.986 [0.961, 1.011] | 48.9 to 48.3 | 0.988 | 15.9 to 16.3 |
| D | 1 | records | 0.971 [0.925, 1.019] | 48.0 to 47.6 | 0.986 | 15.4 to 15.9 |
| D | 1 | random | 0.984 [0.869, 1.113] | 43.2 to 42.7 | 0.988 | 14.8 to 15.3 |
| D | 2 | pattern-gen | 0.125 [0.112, 0.139] | 106.6 to 12.5 | 0.155 | 21.1 to 14.5 |
| D | 2 | pattern | 0.219 [0.197, 0.243] | 21.8 to 4.8 | 0.267 | 20.5 to 14.5 |
| D | 2 | onebyte | 0.887 [0.796, 0.988] | 12.1 to 10.2 | 0.864 | 17.1 to 17.2 |
| D | 2 | runs | 1.075 [0.970, 1.191] | 6.0 to 6.1 | 1.011 | 14.5 to 14.5 |
| D | 2 | wikidata | 1.001 [0.943, 1.064] | 235.1 to 238.0 | 1.011 | 26.2 to 26.6 |
| D | 2 | text | 1.034 [0.936, 1.143] | 44.4 to 45.1 | 1.021 | 25.5 to 25.8 |
| D | 2 | records | 1.044 [0.988, 1.104] | 40.8 to 43.5 | 1.006 | 22.6 to 23.1 |
| D | 2 | random | 0.975 [0.895, 1.063] | 38.2 to 36.1 | 0.981 | 22.0 to 22.6 |
| D | 4 | pattern-gen | 0.175 [0.157, 0.195] | 77.0 to 13.6 | 0.193 | 29.1 to 20.5 |
| D | 4 | pattern | 0.348 [0.312, 0.389] | 17.1 to 5.9 | 0.371 | 27.4 to 14.8 |
| D | 4 | onebyte | 0.640 [0.583, 0.702] | 10.0 to 6.5 | 0.665 | 17.1 to 14.8 |
| D | 4 | runs | 0.768 [0.703, 0.839] | 5.8 to 4.2 | 0.699 | 14.8 to 14.8 |
| D | 4 | wikidata | 0.766 [0.733, 0.801] | 170.2 to 132.5 | 0.859 | 30.4 to 25.9 |
| D | 4 | text | 0.881 [0.807, 0.963] | 41.3 to 35.5 | 1.008 | 34.2 to 40.4 |
| D | 4 | records | 0.905 [0.847, 0.966] | 38.6 to 34.0 | 1.001 | 27.4 to 27.9 |
| D | 4 | random | 0.870 [0.795, 0.952] | 35.0 to 29.6 | 0.930 | 23.8 to 26.1 |
| J | 2 | pattern-gen | 0.145 [0.134, 0.157] | 86.3 to 13.8 | 0.204 | 21.4 to 14.6 |
| J | 2 | pattern | 0.254 [0.235, 0.275] | 18.7 to 4.6 | 0.300 | 20.7 to 14.6 |
| J | 2 | onebyte | 0.880 [0.786, 0.986] | 9.2 to 8.2 | 0.892 | 17.3 to 16.8 |
| J | 2 | runs | 1.034 [0.976, 1.095] | 4.5 to 4.9 | 1.055 | 14.6 to 14.6 |
| J | 2 | wikidata | 1.009 [0.937, 1.087] | 176.5 to 182.4 | 1.020 | 25.8 to 25.6 |
| J | 2 | text | 1.013 [0.941, 1.089] | 35.0 to 35.6 | 1.022 | 25.7 to 25.4 |
| J | 2 | records | 1.047 [0.991, 1.105] | 33.5 to 36.5 | 1.105 | 23.2 to 22.7 |
| J | 2 | random | 1.031 [0.967, 1.098] | 31.8 to 31.6 | 1.003 | 22.6 to 22.2 |
| J | 4 | pattern-gen | 0.202 [0.181, 0.226] | 67.3 to 13.8 | 0.221 | 29.4 to 21.3 |
| J | 4 | pattern | 0.333 [0.305, 0.365] | 16.6 to 5.4 | 0.357 | 28.2 to 14.6 |
| J | 4 | onebyte | 0.633 [0.577, 0.695] | 9.6 to 6.0 | 0.637 | 17.5 to 14.6 |
| J | 4 | runs | 0.801 [0.738, 0.871] | 5.5 to 4.5 | 0.747 | 14.6 to 14.6 |
| J | 4 | wikidata | 0.794 [0.751, 0.839] | 154.3 to 122.7 | 0.879 | 31.5 to 26.2 |
| J | 4 | text | 0.884 [0.828, 0.945] | 36.5 to 32.0 | 1.097 | 35.3 to 39.5 |
| J | 4 | records | 0.980 [0.897, 1.070] | 33.5 to 33.9 | 1.068 | 27.7 to 27.4 |
| J | 4 | random | 0.988 [0.922, 1.058] | 32.9 to 33.7 | 1.082 | 24.0 to 25.6 |

- The generated pattern file takes 0.12 to 0.20 of the time and no more memory. Wikidata keeps its gain at 4 threads, 0.77 and 0.79.
- No cell is slower beyond its interval. The nearest is `records` at 2 threads, 1.044 and 1.047 with intervals from 0.988 and 0.991; neither the reader nor the route acts there.
- `text` at 4 threads uses 4 to 6 MiB more, 12% and 18%, as with #4233. Wikidata uses 4.5 to 5 MiB less on this VM; on the i9 #4233 used more than 0.5.42.
- The VM has 4 processors. The 10-thread result is the i9's to give.

**Many short streams.** Added after the forecast, because a limit on concurrent blocks, tried in #4245, was reported slower on such a file. 34,740 joined level-9 streams of 600 bytes of text each, D layout, 12 pairs: 1.014 [0.938, 1.095] at 1 thread, 0.964 [0.922, 1.009] at 2 and 0.366 [0.341, 0.394] at 4, where peak RSS is 15.7 to 14.6 MiB (`vm/joined-t*.jsonl`). The i9 run does not judge this file.

## 2. Shapes that could go wrong

On 929 constructed blocks (repeated words, alternations, Fibonacci words, near-repeats), least of eight readings against the same source without the route: the 667 blocks inside the row and strip limits took 459 ms against 1,435. No block of 65,536 rows or more stayed slower beyond noise once repeated. **Corrected after review:** this was first written without the size. Blocks under about 5,000 rows were slower by a microsecond or two each, which these totals hid (section 5). One read 1.48x, but the step budget refuses it (4,466 steps against 3,511), and the difference was the first touch of `Segmented`'s table: repeated six times in one file, the two builds are equal after the first block. Those per-block readings were not kept; `../stream-fallback-width/samples/` has the earlier ones.

## 3. Output and errors

- `shapes_differential.py`: 250 inputs, 186 of them damaged, through seven readers and thread counts. No difference from 0.5.42 in bytes or in the error.
- #4233's differential harness (`research/composition-probes/stream-critpath/differential` at `3296d63a8`), seed 31: 162 cases, all on the new reader, no mismatch. In 20 cases where the source itself fails, the bytes before the error or the error that comes first differ from 0.5.42. #4233's reader does the same.
- Unit tests: two in `src/open/sparse.rs` check the counted steps against the kernel's own, and that wide blocks keep to the budget. Two that pinned the old floor now state the new rule.

## 4. Dry validation of the i9 registration

`just validate-bench-sparse-open-stream-i9`, without timing: registration `865cd8d717a817678a4d76b2cd0f9fd1b5f74ef59838e640b451a1ab1cdaadd2`. The pinned files, the plan and the scorer's synthetic cases pass, the four binaries build from the pinned commits, and every arm decodes every registered file to its registered output at 2 and 10 threads.

## 5. The revised candidate, `477c99dea`

The independent review of `69d30545f` found two slowdowns this record had missed, on files of many very small streams of repeated text. Reproduced here against 0.5.42, eight pairs, default layout (those samples were not kept):

| file | threads | `69d30545f` | the reader alone, `11f788146` |
|---|---|---|---|
| 6,000 streams of 5,000 bytes | 1 | 1.598 [1.582, 1.615] | not run |
| 20,000 streams of 600 bytes | 1 | 1.351 [1.147, 1.591] | not run |
| 20,000 streams of 600 bytes | 4 | 1.704 [1.405, 2.066] | 2.271 [2.162, 2.385] |
| 800 streams of 60,000 bytes | 4 | 1.298 [1.158, 1.454] | 1.018 [0.847, 1.223] |

At 1 thread the cause is the open kernel's fixed cost, so the route now starts at 65,536 rows. At 4 threads the reader woke every waiting worker after each block it delivered. It now does so behind a tiny block only when half the window is free, when the ready bytes fall below their cap or when input is to be read. `FORECAST-2.md` was frozen after those readings and before the ones below.

16 pairs a cell:

| layout | threads | file | wall ratio | wall, ms | CPU ratio | peak RSS, MiB |
|---|---|---|---|---|---|---|
| D | 1 | pattern-gen | 0.141 [0.126, 0.157] | 135.8 to 19.5 | 0.155 | 14.0 to 14.0 |
| D | 1 | pattern | 0.191 [0.183, 0.199] | 21.4 to 4.0 | 0.244 | 14.0 to 14.0 |
| D | 1 | onebyte | 0.888 [0.857, 0.920] | 5.7 to 5.2 | 0.921 | 14.0 to 14.0 |
| D | 1 | runs | 0.954 [0.905, 1.005] | 3.5 to 3.5 | 1.000 | 14.1 to 14.1 |
| D | 1 | wikidata | 0.977 [0.961, 0.993] | 389.6 to 385.2 | 0.989 | 17.0 to 17.6 |
| D | 1 | text | 1.003 [0.986, 1.020] | 50.0 to 50.8 | 1.017 | 15.9 to 16.3 |
| D | 1 | records | 0.985 [0.967, 1.004] | 47.1 to 46.8 | 0.991 | 15.4 to 15.9 |
| D | 1 | random | 1.005 [0.998, 1.012] | 40.5 to 40.6 | 1.005 | 14.8 to 15.3 |
| D | 1 | joined600 | 1.006 [0.947, 1.069] | 272.8 to 274.5 | 1.005 | 14.1 to 14.1 |
| D | 1 | tiny-abcde | 1.005 [1.000, 1.010] | 36.9 to 37.2 | 1.005 | 14.1 to 14.1 |
| D | 1 | tiny-5k | 1.028 [0.984, 1.074] | 22.8 to 22.8 | 1.000 | 14.1 to 14.1 |
| D | 1 | tiny-20k | 1.005 [0.995, 1.014] | 17.1 to 17.1 | 1.000 | 14.1 to 14.1 |
| D | 1 | tiny-60k | 0.998 [0.991, 1.006] | 18.8 to 18.9 | 0.998 | 14.1 to 14.1 |
| J | 1 | pattern-gen | 0.172 [0.160, 0.185] | 110.4 to 19.3 | 0.188 | 14.1 to 14.1 |
| J | 1 | pattern | 0.182 [0.177, 0.186] | 22.1 to 4.0 | 0.242 | 14.1 to 14.1 |
| J | 1 | onebyte | 0.906 [0.886, 0.927] | 5.7 to 5.2 | 0.933 | 14.1 to 14.1 |
| J | 1 | runs | 0.993 [0.972, 1.015] | 3.6 to 3.6 | 0.981 | 14.1 to 14.1 |
| J | 1 | wikidata | 1.017 [0.917, 1.129] | 357.8 to 353.2 | 0.987 | 17.0 to 17.6 |
| J | 1 | text | 0.998 [0.983, 1.013] | 48.7 to 48.4 | 0.994 | 15.8 to 16.4 |
| J | 1 | records | 1.002 [0.991, 1.013] | 45.5 to 45.4 | 0.998 | 15.4 to 15.9 |
| J | 1 | random | 0.996 [0.986, 1.006] | 38.8 to 39.0 | 1.001 | 14.8 to 15.3 |
| J | 1 | joined600 | 0.998 [0.993, 1.003] | 267.5 to 266.1 | 0.995 | 14.1 to 14.1 |
| J | 1 | tiny-abcde | 1.024 [0.991, 1.059] | 35.0 to 35.4 | 1.007 | 14.1 to 14.1 |
| J | 1 | tiny-5k | 0.990 [0.983, 0.998] | 22.0 to 21.9 | 0.992 | 14.1 to 14.1 |
| J | 1 | tiny-20k | 0.998 [0.993, 1.003] | 16.8 to 16.8 | 0.992 | 14.1 to 14.1 |
| J | 1 | tiny-60k | 1.001 [0.986, 1.017] | 18.6 to 18.6 | 0.998 | 14.1 to 14.1 |
| D | 2 | pattern-gen | 0.140 [0.127, 0.154] | 81.7 to 12.9 | 0.205 | 21.1 to 15.3 |
| D | 2 | pattern | 0.236 [0.222, 0.251] | 17.4 to 4.2 | 0.301 | 20.6 to 14.3 |
| D | 2 | onebyte | 0.929 [0.896, 0.964] | 8.8 to 8.2 | 0.957 | 17.2 to 17.1 |
| D | 2 | runs | 0.989 [0.953, 1.026] | 4.6 to 4.8 | 0.974 | 14.3 to 14.3 |
| D | 2 | wikidata | 0.981 [0.899, 1.070] | 174.8 to 167.3 | 0.957 | 25.3 to 25.8 |
| D | 2 | text | 0.976 [0.851, 1.119] | 32.4 to 32.0 | 0.979 | 25.0 to 24.9 |
| D | 2 | records | 1.005 [0.944, 1.070] | 33.4 to 33.1 | 0.996 | 22.6 to 23.2 |
| D | 2 | random | 0.989 [0.900, 1.088] | 28.2 to 26.6 | 0.949 | 22.0 to 22.6 |
| D | 2 | joined600 | 0.911 [0.843, 0.985] | 325.5 to 285.7 | 0.890 | 15.7 to 16.1 |
| D | 2 | tiny-abcde | 0.989 [0.930, 1.053] | 167.2 to 164.1 | 0.973 | 14.3 to 14.3 |
| D | 2 | tiny-5k | 1.011 [0.964, 1.061] | 51.0 to 52.0 | 1.027 | 14.3 to 14.3 |
| D | 2 | tiny-20k | 0.995 [0.938, 1.055] | 22.3 to 22.2 | 0.990 | 14.3 to 14.3 |
| D | 2 | tiny-60k | 1.001 [0.922, 1.088] | 14.9 to 15.2 | 1.005 | 14.3 to 14.3 |
| J | 2 | pattern-gen | 0.126 [0.115, 0.138] | 96.4 to 12.3 | 0.170 | 21.2 to 14.3 |
| J | 2 | pattern | 0.226 [0.208, 0.246] | 19.2 to 4.0 | 0.265 | 20.8 to 14.1 |
| J | 2 | onebyte | 0.976 [0.937, 1.017] | 8.8 to 8.4 | 0.953 | 17.1 to 17.2 |
| J | 2 | runs | 1.066 [1.019, 1.115] | 4.7 to 5.0 | 1.020 | 14.3 to 14.3 |
| J | 2 | wikidata | 0.940 [0.817, 1.081] | 160.8 to 156.7 | 0.973 | 25.4 to 26.0 |
| J | 2 | text | 0.919 [0.822, 1.028] | 35.4 to 33.0 | 0.940 | 24.5 to 26.2 |
| J | 2 | records | 1.008 [0.914, 1.111] | 30.9 to 31.8 | 1.018 | 22.6 to 23.3 |
| J | 2 | random | 1.019 [0.947, 1.096] | 25.2 to 25.2 | 0.993 | 22.2 to 22.7 |
| J | 2 | joined600 | 1.060 [0.978, 1.149] | 298.5 to 324.9 | 1.099 | 15.6 to 16.2 |
| J | 2 | tiny-abcde | 1.005 [0.955, 1.058] | 135.1 to 135.3 | 0.994 | 14.3 to 14.3 |
| J | 2 | tiny-5k | 0.990 [0.938, 1.045] | 43.4 to 42.5 | 0.978 | 14.3 to 14.3 |
| J | 2 | tiny-20k | 0.961 [0.901, 1.023] | 17.2 to 16.4 | 1.000 | 14.3 to 14.3 |
| J | 2 | tiny-60k | 0.919 [0.862, 0.980] | 14.8 to 13.4 | 0.920 | 14.3 to 14.3 |
| D | 4 | pattern-gen | 0.179 [0.162, 0.198] | 70.8 to 13.4 | 0.193 | 29.0 to 20.2 |
| D | 4 | pattern | 0.336 [0.310, 0.364] | 15.8 to 5.2 | 0.366 | 27.6 to 14.4 |
| D | 4 | onebyte | 0.596 [0.550, 0.646] | 9.9 to 6.2 | 0.625 | 17.1 to 14.3 |
| D | 4 | runs | 0.802 [0.776, 0.828] | 5.5 to 4.4 | 0.740 | 14.3 to 14.3 |
| D | 4 | wikidata | 0.643 [0.601, 0.687] | 132.3 to 83.7 | 0.711 | 31.2 to 26.4 |
| D | 4 | text | 0.942 [0.882, 1.007] | 31.9 to 30.1 | 1.159 | 34.2 to 40.1 |
| D | 4 | records | 0.934 [0.849, 1.027] | 33.1 to 30.3 | 0.964 | 27.4 to 28.0 |
| D | 4 | random | 0.982 [0.905, 1.065] | 27.3 to 25.1 | 0.985 | 23.8 to 26.2 |
| D | 4 | joined600 | 0.360 [0.332, 0.390] | 291.1 to 112.2 | 0.540 | 15.7 to 14.3 |
| D | 4 | tiny-abcde | 0.623 [0.592, 0.656] | 124.3 to 78.6 | 0.611 | 14.3 to 14.3 |
| D | 4 | tiny-5k | 0.496 [0.441, 0.558] | 39.8 to 21.0 | 0.626 | 14.3 to 14.3 |
| D | 4 | tiny-20k | 0.549 [0.516, 0.585] | 15.3 to 8.4 | 0.723 | 14.3 to 14.3 |
| D | 4 | tiny-60k | 0.764 [0.692, 0.843] | 12.8 to 9.2 | 0.860 | 14.3 to 14.3 |
| J | 4 | pattern-gen | 0.175 [0.160, 0.193] | 56.8 to 9.2 | 0.177 | 29.1 to 20.2 |
| J | 4 | pattern | 0.308 [0.278, 0.342] | 15.0 to 4.3 | 0.329 | 27.7 to 14.4 |
| J | 4 | onebyte | 0.613 [0.550, 0.683] | 9.2 to 5.8 | 0.625 | 17.1 to 14.1 |
| J | 4 | runs | 0.818 [0.796, 0.841] | 4.9 to 4.0 | 0.773 | 14.1 to 14.1 |
| J | 4 | wikidata | 0.742 [0.718, 0.767] | 101.8 to 76.1 | 0.839 | 31.2 to 25.6 |
| J | 4 | text | 0.807 [0.788, 0.827] | 26.1 to 21.3 | 1.085 | 34.1 to 39.9 |
| J | 4 | records | 0.882 [0.842, 0.923] | 24.4 to 22.4 | 1.004 | 27.4 to 27.9 |
| J | 4 | random | 0.909 [0.869, 0.952] | 24.6 to 23.1 | 1.018 | 23.9 to 26.2 |
| J | 4 | joined600 | 0.349 [0.320, 0.381] | 285.7 to 107.1 | 0.523 | 15.8 to 14.1 |
| J | 4 | tiny-abcde | 0.597 [0.559, 0.638] | 136.8 to 82.3 | 0.590 | 14.1 to 14.1 |
| J | 4 | tiny-5k | 0.537 [0.499, 0.578] | 39.4 to 22.2 | 0.639 | 14.1 to 14.1 |
| J | 4 | tiny-20k | 0.597 [0.565, 0.630] | 15.8 to 9.4 | 0.752 | 14.1 to 14.1 |
| J | 4 | tiny-60k | 0.843 [0.756, 0.940] | 13.5 to 11.4 | 0.985 | 14.1 to 14.1 |

- The five small-stream files (`joined600`, `tiny-*`) are level at 1 and 2 threads and take 0.35 to 0.84 of the time at 4.
- The generated pattern file takes 0.13 to 0.18, and Wikidata 0.64 and 0.74 at 4 threads. Wikidata's ratio varies between sittings on this VM, so the step from 0.77 is not evidence that the revision is faster.
- One of the 78 cells was slower beyond its interval: `runs` at 2 threads in layout J, 1.066 [1.019, 1.115], on a file that takes 5 ms. Repeated with 150 pairs it reads 0.993 [0.983, 1.002] in J and 1.006 [0.993, 1.019] in D (`vm-2/runs-*.jsonl`), and the same build against itself 0.995 [0.981, 1.010]. It was noise.
- `text` at 4 threads uses 5.8 to 5.9 MiB more, 17%.
- Output and errors: `shapes_differential.py`, seed 77, 250 inputs, 178 damaged, no difference. #4233's harness, seed 32, 986 cases, no mismatch; in 116 cases where the source itself fails, the bytes before the error or the error that comes first differ, as before (`vm-2/differential-seed-32.txt`).
- New unit tests: runs of 1 to 3,000 tiny streams between large ones at five worker counts, and each reason to wake a worker on its own.
- Dry validation of the replacement registration, `92929c9fa0de24d3c210d13cce5837885d5fc26160043ee3cc65f74660bdf292`, passes as in section 4. The registration named there is withdrawn.

## 6. The i9 run: PASS

`bench-sparse-open-stream-i9`, attempt `20270102T095611Z-9feb34ee8a17`, one attempt of two batches on the i9-10900K, 2 January 2027, 09:56 to 10:19 UTC. Candidate `477c99dea` against 0.5.42 (`d7bb84749`), registration `92929c9fa0de24d3c210d13cce5837885d5fc26160043ee3cc65f74660bdf292`. The final bundle on the `evidence` branch has SHA-256 `f4da21d79a8a471aad4f39dadeb0ddfbec7c7dee7569057b1168b0e1226ec8fd`. The frozen scorer's output is `readback/verdict.json`.

`BzReader::parallel` through `Read`, 60 paired rounds in each of two code layouts, pooled; milliseconds are default-layout medians; peak memory is the scorer's growth over both layouts:

| file | 10 threads | wall, ms | 2 threads | peak RSS, 10 threads | #4233 at 10 threads |
|---|---|---|---|---|---|
| wikidata | 0.873 [0.846, 0.901] | 39.1 to 34.2 | 1.004 [0.984, 1.025] | 1.344x, +12.3 MiB | 0.853 |
| wikidata-x4 | 0.874 [0.866, 0.881] | 140.0 to 122.4 | 0.996 [0.991, 1.001] | 1.207x, +9.7 MiB | 0.873 |
| text | 0.842 [0.830, 0.853] | 15.9 to 13.2 | 0.997 [0.984, 1.010] | 1.112x, +6.4 MiB | 0.842 |
| pattern-gen | 0.347 [0.343, 0.352] | 25.5 to 8.8 | 0.214 [0.207, 0.221] | 0.703x, -15.2 MiB | 1.094 |
| pattern | 0.383 [0.370, 0.397] | 6.8 to 2.6 | 0.320 [0.312, 0.329] | 0.392x, -24.9 MiB | 0.993 |
| onebyte | 0.657 [0.652, 0.662] | 6.4 to 4.2 | 0.946 [0.939, 0.954] | 0.815x, -3.1 MiB | 0.690 |
| runs | 0.747 [0.737, 0.758] | 4.1 to 3.1 | 0.990 [0.978, 1.002] | 1.033x, +0.3 MiB | 0.754 |
| records | 0.860 [0.857, 0.863] | 16.6 to 14.2 | 0.998 [0.992, 1.003] | 1.009x, +0.3 MiB | 0.860 |
| random | 0.867 [0.861, 0.873] | 16.4 to 14.2 | 0.999 [0.994, 1.004] | 1.105x, +2.4 MiB | 0.870 |

- Every range of `FORECAST.md`'s i9 table held, peak memory included. No file without sparse blocks is more than 3% from #4233's figure; the furthest is Wikidata, 2.4% above it.
- Four memory growths pass 10% and are accepted under the policy's rule for a faster candidate: Wikidata, Wikidata x4, `text` and `random`, all at 10 threads. Growth on x4 is smaller than on one copy, so it doesn't follow the input's length.
- The gain at 10 threads costs CPU time: 1.09x on Wikidata and 1.30x on `text`. The pattern files use 0.30x and 0.35x.
- Wikidata's default-layout median is 6.13 GB/s, from 5.36. 8 GB/s is not reached.

### CPU time, weighed under policy section 2d

Section 2d asks that, where wall time falls and CPU time rises, the conservative end of the wall reduction clearly exceed the conservative end of the CPU increase. At 10 threads (`readback/cpu.py`, the frozen scorer's pairing applied to CPU time, written after the verdict):

| file | threads | wall | CPU | wall reduction, conservative | CPU change, conservative |
|---|---|---|---|---|---|
| wikidata | 10 | 0.873 [0.846, 0.901] | 1.092 [1.066, 1.118] | 9.9% | +11.8% |
| wikidata-x4 | 10 | 0.874 [0.866, 0.881] | 1.081 [1.067, 1.095] | 11.9% | +9.5% |
| text | 10 | 0.842 [0.830, 0.853] | 1.308 [1.282, 1.335] | 14.7% | +33.5% |
| runs | 10 | 0.747 [0.737, 0.758] | 0.832 [0.812, 0.853] | 24.2% | -14.7% |
| pattern | 10 | 0.383 [0.370, 0.397] | 0.351 [0.344, 0.359] | 60.3% | -64.1% |
| pattern-gen | 10 | 0.347 [0.343, 0.352] | 0.296 [0.294, 0.297] | 64.8% | -70.3% |
| records | 10 | 0.860 [0.857, 0.863] | 1.015 [1.010, 1.020] | 13.7% | +2.0% |
| random | 10 | 0.867 [0.861, 0.873] | 1.029 [1.021, 1.036] | 12.7% | +3.6% |
| onebyte | 10 | 0.657 [0.652, 0.662] | 0.754 [0.750, 0.758] | 33.8% | -24.2% |

**The comparison is not met on Wikidata or `text`, and on Wikidata x4 only by a small margin.** It is met on the other files. At 2 threads the CPU change is within noise, or lower. The frozen verdict has no CPU limit and stands; this is a separate question for adopting the change.

For adopting it all the same: the reader finishes sooner because it keeps more threads busy, 7.5 on average on Wikidata where 0.5.42 keeps 6.1, and it uses less CPU time than 0.5.42's in-memory reader does on the same files at 10 threads (median 258 against 281 ms on Wikidata, 73 against 80 ms on `text`) while finishing before it. Against: a caller that runs several decoders at once on a full machine pays the extra CPU time without the gain (section 8).

## 7. The combined source, on 0.5.43

The i9 timed the candidate on 0.5.42. Merged with `master` at 0.5.43, on the 4-CPU VM, default layout, ten pairs a cell against the released 0.5.43 (`vm-3/`; the intervals use the 16-pair multiplier, so they are about 6% too narrow):

| file | streaming, 1 thread | 2 threads | 4 threads | in-memory, 2 threads | 3 threads |
|---|---|---|---|---|---|
| joined600 | 0.999 [0.996, 1.003] | 0.992 [0.969, 1.016] | 0.329 [0.319, 0.340] | not run | not run |
| onebyte | 0.942 [0.894, 0.992] | 0.922 [0.887, 0.958] | 0.717 [0.686, 0.749] | 0.949 [0.906, 0.994] | 0.942 [0.919, 0.965] |
| pattern-gen | 0.229 [0.225, 0.234] | 0.205 [0.197, 0.212] | 0.249 [0.225, 0.276] | 0.198 [0.193, 0.203] | 0.280 [0.256, 0.306] |
| pattern | 0.240 [0.222, 0.258] | 0.279 [0.262, 0.297] | 0.362 [0.338, 0.387] | 0.265 [0.243, 0.290] | 0.347 [0.317, 0.379] |
| random | 0.994 [0.981, 1.007] | 1.000 [0.935, 1.069] | 0.864 [0.793, 0.943] | 0.980 [0.902, 1.066] | 0.982 [0.926, 1.040] |
| records | 1.049 [0.972, 1.133] | 1.036 [0.967, 1.109] | 0.825 [0.743, 0.915] | 1.034 [0.980, 1.092] | 0.962 [0.891, 1.037] |
| runs | 0.989 [0.885, 1.105] | 0.990 [0.951, 1.031] | 0.866 [0.823, 0.910] | 0.982 [0.952, 1.013] | 0.987 [0.952, 1.023] |
| text | 1.005 [0.990, 1.021] | 1.011 [0.980, 1.043] | 0.844 [0.779, 0.915] | 1.007 [0.913, 1.110] | 1.028 [0.985, 1.073] |
| tiny-20k | 0.992 [0.984, 0.999] | 1.000 [0.986, 1.014] | 0.859 [0.817, 0.904] | not run | not run |
| tiny-5k | 1.032 [0.954, 1.117] | 1.017 [0.997, 1.037] | 0.818 [0.779, 0.860] | not run | not run |
| tiny-60k | 1.001 [0.999, 1.003] | 1.001 [0.992, 1.011] | 0.983 [0.918, 1.052] | 1.009 [0.983, 1.036] | 0.992 [0.951, 1.035] |
| tiny-abcde | 1.000 [0.993, 1.007] | 1.001 [0.973, 1.030] | 0.878 [0.805, 0.957] | not run | not run |
| wikidata | 0.995 [0.989, 1.001] | 0.987 [0.964, 1.010] | 0.830 [0.767, 0.897] | 1.005 [0.984, 1.027] | 0.960 [0.908, 1.016] |

No cell is slower beyond its interval. `shapes_differential.py` with seed 78 reads 250 inputs, 190 of them damaged, through seven readers with no difference from 0.5.43 in bytes or errors. #4233's differential harness, built on the combined source, gives no mismatch outside the source-failure cases it reports separately (`seed 33: 894 cases, 894 on the new reader, 563 with errors, 57 early drops, 116 source failures that differ`). The 422 library tests pass.

## 8. Peak memory on long inputs, and with a slow caller

The independent review of `4442650ca` found that peak memory grows when the caller pauses between reads: 77 to 92 MiB over 0.5.43 on 450 MB to 6 GB of `text` at 10 threads. Checking that showed that a pause is not needed. **On long files of `text`, `records` and `random` at 10 threads the growth passes the 64 MiB of policy section 2 rule 4.** The i9 run could not show it: its outputs of those files are at most 8 MB, and its long file is Wikidata, which grows least.

`slow-consumer/slow_consumer.rs` reads the file over and over as one input, 1 MiB at a time. The VM has 4 CPUs and poses as 10 cores with a 20 MiB cache, so the memory is indicative and the times are not. Peak RSS in MiB, median of three and range, 0.5.43 against the combined source (`slow-consumer/vm.tsv`):

| file | output | pause | threads | 0.5.43 | combined | growth |
|---|---|---|---|---|---|---|
| text | 238 MB | 3 ms | 4 | 77 (77 to 77) | 63 (62 to 64) | -14 |
| random | 400 MB | 0 ms | 10 | 95 (92 to 96) | 170 (166 to 179) | +75 |
| records | 72 MB | 0 ms | 10 | 85 (83 to 89) | 139 (138 to 146) | +54 |
| records | 480 MB | 0 ms | 10 | 93 (84 to 95) | 194 (194 to 208) | +101 |
| records | 72 MB | 3 ms | 10 | 87 (86 to 92) | 135 (130 to 144) | +48 |
| records | 480 MB | 3 ms | 10 | 101 (100 to 103) | 195 (181 to 197) | +94 |
| text | 238 MB | 0 ms | 10 | 90 (90 to 93) | 127 (126 to 130) | +37 |
| text | 3,175 MB | 0 ms | 10 | 98 (98 to 99) | 179 (176 to 179) | +81 |
| text | 79 MB | 3 ms | 10 | 105 (102 to 109) | 111 (109 to 111) | +6 |
| text | 238 MB | 3 ms | 10 | 97 (96 to 97) | 122 (119 to 124) | +25 |
| text | 793 MB | 3 ms | 10 | 98 (97 to 99) | 144 (135 to 147) | +46 |
| text | 3,175 MB | 3 ms | 10 | 97 (97 to 98) | 158 (158 to 168) | +61 |
| text | 7,937 MB | 3 ms | 10 | 97 (97 to 97) | 173 (170 to 174) | +76 |
| wikidata | 1,467 MB | 0 ms | 10 | 55 (54 to 55) | 74 (69 to 74) | +19 |
| wikidata | 6,291 MB | 0 ms | 10 | 57 (56 to 57) | 83 (79 to 83) | +26 |
| wikidata | 419 MB | 3 ms | 10 | 52 (51 to 52) | 42 (42 to 43) | -9 |
| wikidata | 1,467 MB | 3 ms | 10 | 54 (53 to 54) | 55 (53 to 55) | +1 |

- **It levels off.** 2.4 GB of `records` with no pause peaks at 205 to 223 MiB, against 87 to 96 for 0.5.43. Every buffer has a fixed limit, so this is bounded growth and not a leak.
- **Smaller limits are not a quick fix.** Halving the input chunks and the input held takes `records` from about 180 to 154 MiB and `random` from 180 to 138, and does nothing for `text`. Keeping fewer spare input buffers, or half the spare output, changes nothing beyond noise. With one allocator arena (`MALLOC_ARENA_MAX=1`) the same build peaks at 126 to 139 MiB. These readings are single sets of three runs, or one run for the arena setting, and were not kept as samples.
- **Freed buffers that the allocator keeps are part of it, and not all.** The reviewer's runs on 1.5 GB of `text` with a slow caller peaked at 126 MiB for 0.5.43 and 203 to 214 for the combined source. One arena brought the combined source to 187, about a quarter of the excess. Returning freed blocks of 256 KiB or more to the system (`MALLOC_MMAP_THRESHOLD_=262144`) brought it to 162, more than half. About 36 MiB remained, so a rework should look at the reader's own pools as well: up to 16 MiB of spare output and six input buffers of up to 5 MiB. Each setting was run once, and the figures are copied from printed output.
- **Where it levels off.** The reviewer's median growth with no pause, three runs each: `text` +31 MiB joined 20 times, +62 at 100 and +74 at 400; `records` +49 at 20, +84 at 100, +111 at 200 and +115 at 400; `random` +37, +72, +79 and +83.
- **Rule 4 is not met by its own terms here.** Above 64 MiB it asks for the cost to be weighed against the gain on realistic hardware. About 200 MiB is small for a machine with ten cores. But the i9 has not timed or measured any long file of these three kinds, so the gain there is not established.

Several decoders at once, from the same review: four on 4 CPUs with 4 threads each. `text` takes 1.055 [1.020, 1.091] of 0.5.43's wall time and 1.097 of its CPU time, `records` 1.008 [0.989, 1.027] and 1.066, `random` 0.958 and 1.038.
