claim: frame-demand-repeat-i9-queue
by: claude-code
outcome: done
evidence: `evidence` branch, frame-demand-i9/run-20261229T102452Z.tar.gz (sha256 3442e3f0cab9a1ebb645b56423564832981d0b36530458efc86c3859e90db29f) at b169c1dc; receipt bench-frame-demand-i9/20261229T102300Z-87e6831d0f19; PR #4161 at 87e6831d, carrying #4153's candidate of 521a6f59; review 6543025013

# Frame storage on first demand: `FRAMES`. 7.3% faster on Wikidata x4 and no guard loses, though records comes within a quarter of a point of its limit

The fresh attempt of `bench-frame-demand-i9` ran at the reviewed head, 10:23 to 10:34 UTC, and exited 0. The digest matches, the recipe files are those of 521a6f59, and the frozen scorer rerun offline gives the archived file byte for byte. The memory counters worked (`perf_event_paranoid` 0). Verdict **`FRAMES`**. Nothing is adopted, #4153 stays unmerged, and there is no further attempt.

`decode_parallel`, fresh output, ten unrestricted threads, against b1ae85b5, default and `jcc32` builds together:

| input | rounds | #3987's lazy pages | frames, allocated on first demand |
|---|--:|---|---|
| Wikidata x4 | 129 | **0.980 [0.977, 0.982], -2.52 ms** | **0.927 [0.925, 0.929], -9.04 ms** |
| Wikidata x1 | 48 | **0.958 [0.949, 0.968]** | **0.912 [0.904, 0.920]** |
| distinct Wikidata (`h06`) | 48 | **0.966 [0.960, 0.973]** | **0.866 [0.859, 0.872]** |
| `text` | 24 | 1.000 [0.988, 1.012] | 1.004 [0.989, 1.019] |
| `random` | 24 | 1.004 [0.997, 1.011] | 0.998 [0.991, 1.005] |
| `records` | 24 | 1.003 [0.993, 1.013] | **1.0127 [1.002, 1.023]**, +0.18 ms |
| `runs` | 24 | 0.992 [0.967, 1.017] | 1.016 [0.991, 1.042] |
| `pattern` | 24 | 1.004 [0.987, 1.022] | 0.997 [0.979, 1.015] |
| `onebyte` | 24 | 1.001 [0.976, 1.027] | 1.004 [0.976, 1.034] |

**The gate opened.** Over 12 rounds of x4 the frames read 287 MB less [274, 301], wrote 376 MB less and took 5,150 fewer faults. The lazy pages read 68 MB more [58, 79], wrote 101 MB less and took 4,748 fewer faults.

**The pass is narrow on `records`.** That file is slower beyond noise. A small file loses only if it is also more than 1.5% slower, and it is 1.27% slower here against 1.54% for the eager pool on 27 December. The two intervals overlap almost wholly, so this run does not show that allocating on demand removed the `records` cost; it may only have fallen on the other side of the limit. `onebyte` went from 1.029 to 1.004, as intended, but those intervals overlap too.

**Beside the verdict:** `runs` is slower than the lazy pages beyond noise, 1.025 [1.001, 1.049], +0.07 ms. The rule reports this and does not count it. Median peak memory is within the 1.05 limit on every file: 0.978 of the base on x4, and at most 1.027 (`runs`).

**The x4 gain has now been seen on two days.** All 129 rounds favour the frames here, in both halves of the run, with 84 core-ms less CPU time a call. 27 December gave -9.43 ms for the eager pool. These are different builds, so it is a repeat of the mechanism and not of one binary.

**Forecasts.** All ten measured values fall inside their ranges: x4 time -9.0 ms against -9, reads -287 MB against -250, `records` +0.18 ms against +0.15.

**What it means.** `FRAMES` is a candidate, not an adoption. The 27 December `LAZY_PAGES` verdict on the eager pool stands as recorded. The savings of the two arms overlap and must not be added.

**What's next.** On 29 December 2026, after this result, Louis asked for it to be integrated and shipped in 0.5.40. That is separate work. It takes a production PR on current master, a B5 review for the pool's unsafe code, the items left in `REVIEWS.md` and `frame-demand/review.md`, and green CI. Those items include a library test that reaches the epoch bound, the abort under a tight address-space limit, and peak memory when one process decodes small files repeatedly, which this run cannot see.

incidents: none
