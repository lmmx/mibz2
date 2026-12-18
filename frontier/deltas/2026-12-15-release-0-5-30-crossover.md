claim: release-0-5-30-history
by: codex
outcome: partial
evidence: [History](2026-12-15-release-0-5-30-history.md), [receipt](https://github.com/lmmx/mibz2/pull/3514), [deployment](https://github.com/lmmx/mibz2/actions/runs/49658094489)

# Keep the 0.5.30 team thresholds
Intel Core i9-10900K, 93b115bb4d762c13f052dc874b8626c327c4bd72. Attempt 20261215T211327Z-93b115bb4d76, origin/evidence 8f18e14fb003cf9d15da30b9f5f3f7d208ec847c, crossover/run-20261215T211332Z.tar.gz, SHA-256 c792e10e8ae763bd951859cae8dab421b89753cb31e198cd39c5e30a6398b025.
All 400 rows on Wikidata produced 209700196 bytes and hash a8830caee5c511a6. Ten paired rounds. Wall time relative to shipped [95% CI] followed by the CPU ratio. Shipped column gives median seconds.

| Threads | Shipped | Workers W | Teams of two | Teams of three |
|---|---|---|---|---|
| 4 | 0.087 | 1.465 [1.436, 1.494] • 1.567 | 2.059 [2.014, 2.104] • 2.102 | 2.993 [2.916, 3.073] • 2.167 |
| 5 | 0.076 | 1.491 [1.449, 1.534] • 1.634 | 2.279 [2.210, 2.351] • 2.074 | 3.484 [3.283, 3.697] • 2.128 |
| 6 | 0.063 | 1.668 [1.617, 1.722] • 1.781 | 2.091 [2.024, 2.160] • 2.223 | 2.396 [2.307, 2.489] • 2.285 |
| 7 | 0.058 | 1.717 [1.657, 1.780] • 1.948 | 2.146 [2.078, 2.216] • 2.193 | 2.442 [2.336, 2.554] • 2.205 |
| 8 | 0.047 | 1.093 [1.069, 1.118] • 1.038 | 2.526 [2.506, 2.547] • 2.650 | 2.993 [2.923, 3.065] • 2.221 |
| 9 | 0.044 | 1.018 [1.002, 1.035] • 1.038 | 2.739 [2.691, 2.789] • 2.766 | 2.517 [2.488, 2.547] • 2.455 |
| 10 | 0.044 | 1.026 [0.948, 1.110] • 1.077 | 3.033 [2.860, 3.216] • 3.538 | 2.477 [2.333, 2.630] • 2.467 |
| 12 | 0.048 | 1.106 [1.064, 1.149] • 1.305 | 3.655 [3.565, 3.749] • 5.432 | 2.584 [2.538, 2.631] • 3.330 |
| 16 | 0.049 | 1.157 [1.117, 1.199] • 1.328 | 4.667 [4.520, 4.817] • 9.405 | 3.050 [2.962, 3.141] • 4.903 |
| 20 | 0.049 | 1.191 [1.166, 1.217] • 1.318 | 5.762 [5.617, 5.912] • 13.779 | 3.658 [3.539, 3.781] • 6.819 |

No forced arm has an upper bound below one at any physical count. The eager worker baseline differs from Open at 4–7. No CPU exception, threshold move or §5b attribution. Keep COOP_MIN_CORES at 6 and WORKERS_BELOW_THREADS at 11. The spinner on CPU 19 overlapped at 10 among physical counts. Counts above 10 are for reporting only.

**Dense anchors.** Replayed the estimator, checked PLAN records and parity for both arms, and checked all 2,268 timings. Incomplete panel. IQR above 10% invalidated 55 cells. Of the rest, 19 were faster, 41 slower, three unresolved. Wikidata improves at 2 and 3 requested threads in both placements. Unpinned text regresses sharply there and the pinned text cells are invalid. No adoption.
P gives pinned and U unpinned results at threads 1–8 and 10, plus 12 unpinned, where measured. Each item gives observed shipped/anchor workers × median paired wall ratio. F means faster, S slower, U unresolved, X invalid. See architecture/summary.md and crossover.json there for intervals and plans.

- onebyte  P 1/1×1.197X, 2/2×0.694X, 3/3×0.709X, 3/4×0.646X, 5/5×0.749X, 5/6×0.702X, 6/7×0.654X, 6/8×0.807X  U 1/1×1.189S, 2/2×0.726X, 3/3×0.650X, 4/4×0.636X, 5/5×0.667X, 6/6×0.613X, 7/7×0.540X, 8/8×0.584X
- pattern  P 1/1×0.210X, 2/2×0.203X, 3/3×0.207F, 3/4×0.214X, 5/5×0.239X, 5/6×0.255F, 6/7×0.251X, 6/8×0.280X  U 1/1×0.210X, 2/2×0.169X, 3/3×0.198X, 4/4×0.175X, 5/5×0.210X, 6/6×0.223X, 7/7×0.266X, 8/8×0.285F
- random  P 1/1×1.015S, 2/2×1.005U, 3/3×1.304X, 3/4×1.036U, 5/5×1.072X, 5/6×0.822F, 6/7×0.853X, 6/8×0.838X  U 1/1×1.018S, 2/2×1.215S, 3/3×1.058S, 4/4×1.123S, 5/5×0.850F, 6/6×0.845F, 7/7×0.879F, 8/8×0.882F
- records  P 1/1×1.014S, 2/2×0.966X, 3/3×1.013X, 3/4×0.952X, 5/5×0.947F, 5/6×0.911F, 6/7×0.740F, 6/8×0.724X  U 1/1×1.013S, 2/2×1.227S, 3/3×1.166S, 4/4×0.991U, 5/5×0.928F, 6/6×0.732F, 7/7×0.775F, 8/8×0.804F
- runs  P 1/1×1.389S, 2/2×0.910X, 3/3×0.860X, 3/4×0.773X, 5/5×0.738X, 5/6×0.794X, 6/7×0.752X, 6/8×0.838X  U 1/1×1.380S, 2/2×0.911X, 3/3×0.948X, 4/4×0.633X, 5/5×0.975X, 6/6×0.705X, 7/7×0.703X, 8/8×0.799X
- text  P 1/1×1.461S, 2/2×1.261X, 3/3×1.198X, 3/4×1.210X, 5/5×1.141X, 5/6×1.128S, 6/7×1.229X, 6/8×1.218S, 7/10×1.287S  U 1/1×1.482S, 2/2×1.439S, 3/3×1.336S, 4/4×1.206S, 5/5×1.155S, 6/6×1.173S, 7/7×1.223S, 8/8×1.124S, 8/10×1.154S, 8/12×1.216S
- wikidata  P 1/1×1.053S, 2/2×0.784F, 3/3×0.740F, 3/4×1.053S, 5/5×1.061S, 5/6×1.175S, 6/7×1.119S, 6/8×1.275S, 7/10×1.316S  U 1/1×1.054S, 2/2×0.844F, 3/3×0.838F, 4/4×1.177S, 5/5×1.199S, 6/6×1.202S, 7/7×1.217S, 8/8×1.234S, 8/10×1.326S, 8/12×1.400S

History landed in #3522 at 70ba1c34dd41e4c562a309eceab135baadf0b2bd. Its macos-15 x86_64 job 152929358024 was cancelled before any steps. The squash message missed this exception. Deployment succeeded. At gh-pages a4a5850a4a38d1c57e7885af45901ec400364555 the data matched the verified build. Chromium 154 ran the published selector containers, JS, CSS and data locally. Fresh and three returning profiles from 019e0b76f7dd50b0421dc59cb427b5338eecc85a passed all three views, switching and independent older-run selection. The live host returned HTTP 403 here. Verify [History](https://lmmx.github.io/mibz2/benchmarks/history/) from a network with access before closing.

The [reader review](2026-12-15-release-0-5-30-published.md) stands. The normal grid omits the newly accelerated five-thread case. No additional release note. [wikidata-pq #239](https://github.com/lmmx/wikidata-pq/pull/239) at ea0d7c897e95b1cc1adc574413515990b7b5c1c5 is still testing the earlier jump from 0.5.7 to 0.5.28. Carry the next bump through that repository's bench procedure after resolving #239. Update reshape/Cargo.toml and its lock to 0.5.30 or the latest published successor.
