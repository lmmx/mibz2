# Results, 1 January 2027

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

On 929 constructed blocks (repeated words, alternations, Fibonacci words, near-repeats), least of eight readings against the same source without the route: the 667 blocks inside the row and strip limits took 459 ms against 1,435. No block stayed slower beyond noise once repeated. One read 1.48x, but the step budget refuses it (4,466 steps against 3,511), and the difference was the first touch of `Segmented`'s table: repeated six times in one file, the two builds are equal after the first block. Those per-block readings were not kept; `../stream-fallback-width/samples/` has the earlier ones.

## 3. Output and errors

- `shapes_differential.py`: 250 inputs, 186 of them damaged, through seven readers and thread counts. No difference from 0.5.42 in bytes or in the error.
- #4233's differential harness (`research/composition-probes/stream-critpath/differential` at `3296d63a8`), seed 31: 162 cases, all on the new reader, no mismatch. In 20 cases where the source itself fails, the bytes before the error or the error that comes first differ from 0.5.42. #4233's reader does the same.
- Unit tests: two in `src/open/sparse.rs` check the counted steps against the kernel's own, and that wide blocks keep to the budget. Two that pinned the old floor now state the new rule.

## 4. Dry validation of the i9 registration

`just validate-bench-sparse-open-stream-i9`, without timing: registration `865cd8d717a817678a4d76b2cd0f9fd1b5f74ef59838e640b451a1ab1cdaadd2`. The pinned files, the plan and the scorer's synthetic cases pass, the four binaries build from the pinned commits, and every arm decodes every registered file to its registered output at 2 and 10 threads.
