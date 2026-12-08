# Segmented scratch arena: frozen local gates 2–3 on current master (29 November 2026)

Claim `segmented-scratch-rss-trim`. Candidate: the preserved prototype `02dd5b95` (flat 512-byte chunk arena for `SegScratch`, `tt` reserve capped at 900,008) cherry-picked cleanly onto master `aa32a836` as `e377971c`, preserved on `origin/build/segmented-scratch-rss-trim`. Control: master `aa32a836`. Both built as `examples/ab` (release profile); binary SHA-256 prefixes `f1745ea9` (ctrl), `a1ae4a43` (cand).

## Gate 2 (safety and exactness): PASS

- `cargo fmt --check`; `cargo clippy --all-targets -D warnings` under default, `trace`, `forward-anchor-lanes`, `walk-stats`: clean.
- `cargo test --release` (lib 213 passed, 2 ignored, and every integration target) and `--features trace --lib` 213 passed.
- Miri (nightly 2026-11-28), 0 UB: `bwt::tests::miri_*` (4: build_lf_and_reverse_copy, build_one_pass, inputs_reach_every_window_path, room_walk_handoffs; 241 s), `coop::tests::miri_walk_room_handoffs` (46 s), `open::b5::miri_open_kernel_small_columns` (50 s).
- `unsafe` occurrences: `src/bwt.rs` 62 -> 39, `src/coop.rs` 46 -> 43.
- Parity: 18/18 cells (`ab gen` scale-4 `onebyte pattern random records runs text`, plus four-stream concatenations `text-x4 records-x4 random-x4`, at 1W and 8W): `AB_SHA256=1` of ctrl and cand identical and equal to C `bzip2 -dc | sha256sum`. Not run here: `wikidata` (no corpus in this container) and the `forward-anchor-lanes` build's parity.

## Gate 3 (paired VM gate): FAIL as frozen (4 of 6 RSS cells)

4-vCPU Xeon @ 2.10 GHz cloud VM, `ab run --arms ctrl,cand --threads 1,8 --rounds 9` (fresh process per run, arm order rotated), `base` build only. RSS is `ru_maxrss` (peak VmHWM); ratio = cand/ctrl paired by round. CPU/wall ratios: geometric mean with a t 95% interval over the 9 pairs.

| cell | ctrl RSS med (MiB) | cand RSS med | RSS ratio med | RSS ratio max | CPU ratio [95% CI] | wall ratio [95% CI] |
|---|--:|--:|--:|--:|--:|--:|
| onebyte/1W | 29.53 | 29.14 | 0.9882 | 0.9897 | 1.0595 [0.970, 1.157] | 1.0095 [0.894, 1.140] |
| onebyte/8W | 29.90 | 29.62 | 0.9910 | 0.9999 | 0.9228 [0.852, 0.999] | 0.9850 [0.883, 1.099] |
| pattern/1W | 12.27 | 10.76 | 0.8774 | 0.8973 | 1.0755 [0.948, 1.220] | 1.0505 [0.928, 1.189] |
| pattern/8W | 68.35 | 58.14 | 0.8435 | 0.8824 | 0.8120 [0.748, 0.881] | 0.7697 [0.690, 0.859] |
| random/1W | 23.17 | 20.57 | 0.8851 | 0.8926 | 1.0345 [0.964, 1.110] | 1.0381 [0.971, 1.110] |
| random/8W | 65.71 | 59.32 | 0.8936 | 1.0133 | 0.9719 [0.918, 1.029] | 1.0002 [0.943, 1.061] |
| random-x4/1W | 24.64 | 22.03 | 0.8949 | 0.8999 | 0.9837 [0.845, 1.145] | 0.9850 [0.849, 1.143] |
| random-x4/8W | 96.45 | 86.68 | 0.8964 | 0.9496 | 0.9605 [0.875, 1.054] | 0.9580 [0.886, 1.036] |
| records/1W | 23.32 | 20.54 | 0.8826 | 0.8850 | 1.0579 [0.872, 1.283] | 1.0585 [0.875, 1.281] |
| records/8W | 73.17 | 65.42 | 0.8961 | 1.0335 | 1.0644 [0.968, 1.170] | 1.0211 [0.930, 1.121] |
| records-x4/1W | 24.73 | 22.06 | 0.8917 | 0.9015 | 0.8934 [0.722, 1.106] | 0.8895 [0.716, 1.105] |
| records-x4/8W | 100.71 | 87.52 | 0.8744 | 0.9613 | 1.0184 [0.948, 1.094] | 1.0096 [0.920, 1.108] |
| runs/1W | 19.25 | 19.15 | 0.9931 | 1.0000 | 1.0506 [0.896, 1.232] | 1.0262 [0.862, 1.222] |
| runs/8W | 20.34 | 20.15 | 0.9877 | 1.0062 | 1.0090 [0.940, 1.083] | 1.0066 [0.941, 1.077] |
| text/1W | 17.87 | 14.89 | 0.8348 | 0.8378 | 0.9818 [0.823, 1.171] | 0.9845 [0.848, 1.143] |
| text/8W | 81.42 | 70.77 | 0.8730 | 0.9567 | 0.9131 [0.840, 0.992] | 0.8381 [0.716, 0.981] |
| text-x4/1W | 23.79 | 20.82 | 0.8761 | 0.8845 | 0.8863 [0.802, 0.979] | 0.8878 [0.804, 0.980] |
| text-x4/8W | 108.04 | 101.04 | 0.9121 | 1.1388 | 0.9067 [0.824, 0.998] | 0.8884 [0.818, 0.964] |

Frozen bars: peak VmHWM `<= 0.88x` on text/1W (0.835 PASS), records/1W (0.883 FAIL), random/1W (0.885 FAIL), pattern/8W (0.844 PASS); `<= 0.86x` on text-x4/8W (0.912 FAIL) and records-x4/8W (0.874 FAIL); no CPU regression with `t_ci95_lo > 1.020` on any cell (PASS: the highest lower bound is 0.970). The `JCC-32B` arm was not run: the base RSS result already decides the gate, and JCC alignment moves code layout, not heap capacity.

## Why the ratios are smaller than the prototype's

The absolute saving is about where the prototype put it at 1W (text -2.98 MiB, records -2.78, random -2.60, against -3.62, -3.40, -3.16 on the prototype's base `b4135e21`), but the control has shrunk under it: text/1W control is 17.87 MiB here against 23.32 MiB in `2026-11-28-segmented-scratch-rss-dissection.md`. A fixed ~3 MiB saving on a smaller denominator is a weaker ratio, and the bars were set as ratios from the older control. The 8W x4 cells are also noisier on four vCPUs (text-x4/8W per-round ratios up to 1.139), where the prototype's machine ran eight workers on more cores.

## Disposition

STOP for this registration at gate 3 (C2 not relaxed; no i9 run spent). The arena is still correct and still saves ~3 MiB per fallback worker with no measured CPU cost and fewer `unsafe` lines, so the advantage is not ruled out. Rescue options, each needing its own decision rule frozen before its data: (a) a combined candidate (this arena plus `input-window-rss-trim`, which the census found orthogonal) judged against a control lacking both, under this claim's gate-3 bars unchanged; (b) a fresh registration whose bar is an absolute per-worker saving measured on the then-current master.
