# Phase 3 Clean 3-Way Validation Results

Baselines:
- `0.5.43`: `93c87c84ec47616de57c64871d386157f8a5eba7` (`v0.5.43`)
- `#4250`: `4442650caae1b53442e2e1899d1f19dc51461a7a`
- Successor: refined C1 (`src/stream_composed.rs` only, `#![forbid(unsafe_code)]`, zero temporary census hooks)

Environment: 4-CPU Xeon VM (2.0 GHz). Memory/ownership counts use `Machine::of(mcores, 2, 20 << 20)` (`mcores = 10` for the 10T plateau comparisons, `20` for the `1..=20` worker sweep). Short-corpus paired timings run un-posed on the 4-CPU VM at 1T, 2T, and 4T in both Default (D) and JCC32 (J) layouts (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).

## 1. Long-Stream RSS Plateau (`VmHWM`, MiB) — Repeated & Distinct, Fast & Slow

Every case verified identical output byte count and FNV-1a hash across all three builds (`long_3way.jsonl`).

| Case (10T, `mcores = 10`) | `0.5.43` | `#4250` | **Successor** | `succ - #4250` | `succ - 0.5.43` |
|---|---:|---:|---:|---:|---:|
| `text_rep100_0ms` (2.8 GB) | 106.5 (106.4..107.9) | 185.0 (180.7..186.8) | **126.2** (125.0..126.8) | **−58.8** | **+19.7** |
| `text_rep200_0ms` (5.6 GB) | 107.3 (107.1..107.4) | 190.8 (189.8..191.5) | **125.8** (125.8..126.5) | **−65.0** | **+18.5** |
| `text_rep100_3ms` (2.8 GB, slow) | 104.9 (103.9..106.1) | 185.6 (180.0..186.1) | **121.2** (120.8..123.1) | **−64.4** | **+16.3** |
| `records_rep100_0ms` (1.9 GB) | 103.0 (102.3..104.8) | 255.2 (242.3..273.2) | **141.3** (141.3..141.4) | **−113.9** | **+38.3** |
| `records_rep200_0ms` (3.8 GB, n=1) | 93.5 | 278.6 | **141.9** | **−136.7** | **+48.4** |
| `records_rep100_3ms` (1.9 GB, slow) | 103.4 (95.2..111.6) | 237.2 (232.3..242.0) | **140.7** (140.2..141.2) | **−96.5** | **+37.3** |
| `random_rep100_0ms` (1.6 GB) | 107.4 (107.1..107.7) | 241.4 (234.4..248.4) | **138.1** (138.0..138.1) | **−103.3** | **+30.7** |
| `random_rep200_0ms` (3.2 GB, n=1) | 106.5 | 261.5 | **138.0** | **−123.5** | **+31.5** |
| `random_rep100_3ms` (1.6 GB, slow) | 108.6 (107.2..110.0) | 231.4 (227.1..235.7) | **137.9** (137.7..138.2) | **−93.4** | **+29.3** |
| `text_dist2_0ms` (256 MB distinct) | 101.2 (98.7..103.0) | 132.0 (130.2..132.3) | **118.4** (118.2..118.7) | **−13.6** | **+17.2** |
| `text_dist2_3ms` (256 MB distinct, slow) | 102.2 (102.2..102.2) | 131.6 (130.5..132.7) | **116.8** (116.5..117.2) | **−14.8** | **+14.6** |
| `records_dist2_0ms` (240 MB distinct) | 103.8 (103.4..104.4) | 178.5 (178.5..182.5) | **138.4** (137.7..139.3) | **−40.1** | **+34.6** |
| `records_dist2_3ms` (240 MB distinct, slow) | 108.3 (108.1..108.5) | 185.3 (184.4..186.2) | **136.2** (135.8..136.6) | **−49.1** | **+27.9** |
| `random_dist2_0ms` (192 MB distinct) | 100.7 (99.2..103.4) | 212.5 (202.0..219.5) | **140.0** (139.7..140.8) | **−72.5** | **+39.3** |
| `random_dist2_3ms` (192 MB distinct, slow) | 102.5 | 203.4 | **139.1** | **−64.3** | **+36.6** |
| `pattern_gen_10t` | 56.8 | 34.0 | **28.1** | **−5.9** | **−28.7** |
| `onebyte_10t` | 50.1 | 44.2 | **44.2** | **0.0** | **−5.9** |

Plateau flatness (doubling input from `100×` to `200×`):
- `text`: `126.2 -> 125.8 MiB` (−0.4 MiB; `#4250` grew `185.0 -> 190.8 MiB`)
- `records`: `141.3 -> 141.9 MiB` (+0.6 MiB; `#4250` grew `255.2 -> 278.6 MiB`)
- `random`: `138.1 -> 138.0 MiB` (−0.1 MiB; `#4250` grew `241.4 -> 261.5 MiB`)

## 2. 1–20 Worker Sweep (`mcores = 20`, 10× copies, `VmHWM` MiB)

| Corpus | W=1 | W=2 | W=4 | W=8 | W=10 | W=16 | W=20 |
|---|---:|---:|---:|---:|---:|---:|---:|
| `text` (`0.5.43` / `#4250` / **succ**) | 37.5 / 37.7 / **37.5** | 49.5 / 50.7 / **49.3** | 83.2 / 65.8 / **59.6** | 123.0 / 114.5 / **98.7** | 143.6 / 135.7 / **118.4** | 80.6 / 190.3 / **172.6** | 83.9 / 228.7 / **209.4** |
| `records` (`0.5.43` / `#4250` / **succ**) | 37.5 / 37.4 / **37.4** | 51.5 / 51.5 / **51.6** | 80.2 / 98.9 / **68.5** | 107.9 / 175.0 / **116.1** | 132.5 / 188.0 / **136.0** | 83.8 / 280.1 / **187.4** | 84.0 / 297.8 / **218.0** |
| `random` (`0.5.43` / `#4250` / **succ**) | 37.6 / 37.8 / **37.8** | 51.4 / 50.9 / **51.1** | 79.1 / 89.7 / **61.6** | 113.3 / 165.8 / **115.0** | 124.7 / 182.4 / **132.4** | 84.3 / 249.5 / **185.1** | 84.3 / 275.2 / **215.1** |

At `W = 4`, successor is **−11.7 to −23.6 MiB below `0.5.43`** on all three corpora. At `W = 16/20`, `0.5.43` trims workers to `TRIMMED_WORKERS = 6` (`~84 MiB`), while `ComposedStream` runs all `W` threads with clean linear scaling (`~9 MiB/worker`, −19 to −93 MiB below `#4250`).

## 3. Short-Corpus Paired Benchmarks at 4T (Default `D` & JCC32 `J`, 8 rounds each)

Raw JSONL: `short_{D,J}_t{1,2,4}_vs_{0543,4250}.jsonl`, `random_D_t4_recheck.jsonl`. Every output hash matches identically.

| Corpus | D 4T `succ / 0.5.43` | J 4T `succ / 0.5.43` | D 4T `succ / #4250` | J 4T `succ / #4250` |
|---|---|---|---|---|
| `text` | **0.839** [0.765, 0.919] | **0.821** [0.722, 0.933] | 0.943 [0.858, 1.038] | 0.988 [0.883, 1.105] |
| `records` | 0.951 [0.854, 1.060] | 0.944 [0.879, 1.013] | 1.023 [0.945, 1.106] | 0.965 [0.906, 1.029] |
| `random` | 0.933 [0.846, 1.028] | 0.916 [0.830, 1.011] | 0.975 [0.909, 1.046]* | 1.021 [0.946, 1.102] |
| `pattern` | **0.377** [0.284, 0.501] | **0.306** [0.282, 0.333] | 1.044 [0.877, 1.243] | 0.797 [0.653, 0.972] |
| `pattern-gen` | **0.289** [0.264, 0.316] | **0.325** [0.274, 0.385] | 0.931 [0.865, 1.001] | 0.951 [0.823, 1.099] |
| `runs` | **0.897** [0.812, 0.991] | **0.849** [0.738, 0.977] | 0.881 [0.755, 1.028] | 0.937 [0.750, 1.169] |
| `onebyte` | **0.791** [0.701, 0.892] | **0.826** [0.768, 0.889] | 0.920 [0.802, 1.055] | 1.015 [0.884, 1.164] |
| `joined600` | **0.461** [0.427, 0.498] | **0.416** [0.363, 0.477] | 0.969 [0.879, 1.069] | 0.870 [0.666, 1.136] |

`*` `random` D 4T `succ / #4250` read `1.070 [1.013, 1.129]` in the initial 8-round batch; a 16-round isolated recheck (`random_D_t4_recheck.jsonl`) gave **`0.975 [0.909, 1.046]`** (`cpu x1.001`, 146.1 -> 143.4 ms).

## 4. Correctness, Parity & Lints
- `cargo fmt --check`: clean.
- `cargo clippy --lib --tests -- -D warnings`: clean.
- `cargo test --release --lib stream_composed`: **10/10 passed** (including new `slab_pool_recycles_on_final_drop_across_threads`, `in_flight_bytes_stays_exact_on_publish_and_discard`, and `worker_sweep_1_to_20_and_error_parity`).
- `cargo test --release --test reader_panic --test service_default --test cpu_identity`: **9/9 passed**.
- `parity-check` (`W = 1, 2, 4, 10, 20`): passed 1-byte reads, 8 truncated cut points, bad magic, dense magic (>65,536 candidates), mid-stream `io::Error` (`BrokenPipe`), reader panic propagation, and early drop while source is blocked (`W = 4, 10, 20`).
- `shapes_differential.py` (`0.5.43` vs successor, `seed 78`): **250 inputs (190 damaged), 7 readers, 1316 readings with errors, 0 differences**.
- No i9 run queued: requires independent review and Louis's reserved owner decision on `#4250` (including the 10T CPU trade-off and whether to time long files on the i9).
