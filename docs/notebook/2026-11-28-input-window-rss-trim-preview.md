# Pre-build verification: `input-window-rss-trim` (`CHUNK`/`COMPACT` 512 KiB, `LOOKAHEAD` 1 MiB, O(1)-amortized pre-growth drain)

Date: 2026-11-28
Claim: `input-window-rss-trim` (local turnkey pre-build on `build/input-window-rss-trim` at `d72a1b9635a583aaeab97ec08ba6d032bd34dd06`, branched off `b4135e21`; **held locally and NOT pushed** while `#1282` holds `src/parallel.rs`; benchmarks below ran on `c53f07d1`, bit-identical production code amended only to drop the `miri_` prefix from the two purely safe 3 MiB compaction unit tests so CI Miri stays fast)
Prior census: `docs/notebook/2026-11-28-opencells-rss-heap-census.md` (`#1401`)

## Summary

The strictly scoped turnkey pre-build of `input-window-rss-trim` (`d72a1b96` / `c53f07d1` vs `b4135e21`, 4 files, `+211 / -8`, zero `src/runs.rs` changes, zero new `unsafe`) passes every local safety, parity, and paired VM verification gate across all 4 build matrices (`base` and `JCC-32B`, both `default` and `--features forward-anchor-lanes`):

- **Primary `wikidata-x4` peak `VmHWM` (`n = 11` alternating fresh processes, 12/12 primary cells wholly below `0.87×` — well past `PERFORMANCE-POLICY.md` §2's `<= 0.90×` memory-gain bar):**
  - **`1T` (`mibz2-workers-lazy`):** `35.15–35.40 MiB -> 13.24–13.50 MiB` — **`0.3851–0.3893×` (`-61.1%` to `-61.5%`, `-21.82` to `-21.91 MiB`)**, 95% CI upper bound `<= 0.400×` across all 4 matrices.
  - **`4T` (`mibz2`):** `97.97–103.59 MiB -> 78.32–81.64 MiB` — **`0.7825–0.8247×` (`-17.5%` to `-21.8%`, `-17.04` to `-25.27 MiB`)**, 95% CI upper bound `<= 0.869×`.
  - **`8T` (`mibz2`):** `65.68–67.03 MiB -> 45.43–45.74 MiB` — **`0.7025–0.7292×` (`-27.1%` to `-29.8%`, `-19.94` to `-21.36 MiB`)**, 95% CI upper bound `<= 0.782×`.
- **Throughput (`n = 11`, 84/84 matrix × corpus × thread cells):** **0/84** cells show a `> 2.0%` CPU regression (`t_ci95_lo > 1.020`). Removing `src/runs.rs` `reserve_exact` completely eliminated the earlier `#1401` probe's `text/1T` slowdown (`text/1T` CPU GM ratio is now `0.985–1.019×`, all CIs crossing `1.00`, while `runs` is `3–15%` faster on CPU).
- **`A/A` control (`ctrl_base_def` vs `ctrl_base_def`, `n = 11`, 5 cells):** RSS GM ratio `0.9720–1.0105×` (`<= 2.8%` noise vs `-61% / -20% / -29%` treatment effect).
- **Exactness & safety:** `168/168` `AB_SHA256=1` C `libbzip2` parity (`7` corpora × `1T/4T/8T` × `8` distinct release binaries), `cargo fmt --check`, 3-matrix `cargo clippy --all-targets -- -D warnings` (`default`, `forward-anchor-lanes`, `trace`), `215/215` unit tests, `73/73` integration tests across all 13 suites, and `8/8` Miri `0 UB` (`4/4` default + `4/4` `-C target-feature=+avx2`).

## Scope of Local Pre-build (`d72a1b96`)

| File | Diff | Change |
|---|---:|---|
| `src/read.rs` | `+118 / -2` | `CHUNK = 512 << 10`, `COMPACT = 512 << 10`; O(1)-amortized pre-growth compaction in `ReadSource::view` (`drop_n >= COMPACT \|\| (drop_n > 0 && drop_n >= self.buf.len() / 4 && self.buf.len() + CHUNK > self.buf.capacity())`); added `read_source_pre_growth_compaction_bounds_capacity` and `incompressible_900k_straddling_512k_chunks_and_multistream` (900 KiB level-9 incompressible block `> 512 KiB`, 2-stream concatenation, `BzReader::new`, `BzReader::parallel(4)`, and `StreamDecoder::write` with 1-byte and 17-byte chunks). |
| `src/parallel.rs` | `+50 / -2` | `COMPACT = 512 << 10`; matching O(1)-amortized pre-growth compaction in `ChannelSource::view` (`drop_n >= COMPACT \|\| (drop_n > 0 && drop_n >= self.buf.len() / 4 && self.buf.len() + chunk.len() > self.buf.capacity())`); added `channel_source_pre_growth_compaction_bounds_capacity`. |
| `src/stream.rs` | `+41 / -2` | `LOOKAHEAD = 1 << 20` (preserves auto-doubling up to `MAX_ITEM = 64 MiB` on oversized blocks); added `miri_scanner_lookahead_doubles_on_oversized_block` (`0.47s` under Miri). |
| `src/trace.rs` | `+2 / -2` | Synced `LOOKAHEAD = 1 << 20` and `CHUNK = 512 << 10` footprint constants (`trace::tests::*` 5/5 pass). |

*Why the `drop_n >= self.buf.len() / 4` guard matters:* draining on every `drop_n > 0` before growth could degrade to O(N^2) under adversarial 1-byte `StreamDecoder::write` increments, whereas requiring at least 25% dead prefix guarantees O(1)-amortized bytes moved per byte consumed while still bounding `Vec` capacity below the `16 MiB` doubling jump.

## Safety, Test, and Parity Verification (`d72a1b96` / `c53f07d1`)

- `cargo fmt --all --check`: **PASS**
- `cargo clippy --all-targets -- -D warnings`: **PASS (0 warnings)** on `default`, `--features forward-anchor-lanes`, and `--features trace`
- `cargo test --lib` (excluding the 2 slow debug fuzz tests): **215 passed; 0 failed** (including all 5 `trace::tests::*` and all 4 new compaction/straddling/lookahead tests)
- Integration tests (**73/73 PASS across 13 suites**): `corpus` (2), `decode` (14), `in_place` (7), `lazy_admission` (3), `lazy_workers` (1), `read_api` (7), `reader_panic` (1), `admission` (3), `cells` (5), `cooperative` (4), `pipelined` (12), `service` (10), `service_default` (4)
- Miri (**8/8 PASS, 0 UB**): `4/4` default Miri + `4/4` AVX2 Miri (`-C target-feature=+avx2`) on `miri_the_job_queue`, `miri_the_ready_ring`, `miri_sequential_default_cells_route`, and `miri_scanner_lookahead_doubles_on_oversized_block` (`0.47s`)
- **Release `ab` binaries (`CARGO_PROFILE_RELEASE_LTO=thin`, 8 distinct SHA-256s):**
  - `ctrl_base_def` (`b4135e21`, default): `8c76b094...`
  - `cand_base_def` (`c53f07d1`, default): `bd9067bd...`
  - `ctrl_base_lanes` (`b4135e21`, `forward-anchor-lanes`): `d99216ec...`
  - `cand_base_lanes` (`c53f07d1`, `forward-anchor-lanes`): `d75efbd8...`
  - `ctrl_jcc_def` (`b4135e21`, `JCC-32B`, default): `6c76f205...`
  - `cand_jcc_def` (`c53f07d1`, `JCC-32B`, default): `7ff79116...`
  - `ctrl_jcc_lanes` (`b4135e21`, `JCC-32B`, `forward-anchor-lanes`): `c4e38f5e...`
  - `cand_jcc_lanes` (`c53f07d1`, `JCC-32B`, `forward-anchor-lanes`): `63221730...`
- **`AB_SHA256=1` parity vs C `libbzip2`:** **`168/168` PASS** (`8` binaries × `7` corpora [`wikidata-x4`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`] × `3` thread counts [`1T` `mibz2-workers-lazy`, `4T` `mibz2`, `8T` `mibz2`]).

## Paired Alternating Benchmarks (`n = 11` fresh processes, `c53f07d1` vs `b4135e21`)

All ratios are geometric means of paired `(cand / ctrl)` observations with 95% Student-$t$ CIs (`df = 10`, `t_crit = 2.2281`). Medians are reported for CPU and peak `VmHWM` (`MiB`). Arms: `1T` = `mibz2-workers-lazy`, `4T` & `8T` = `mibz2`. `JCC-32B` uses `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`.

### 1. A/A Control (`ctrl_base_def` vs `ctrl_base_def`, `n = 11`)

| Cell | CPU GM ratio [95% CI] | RSS GM ratio [95% CI] | Med RSS (A vs B) |
|---|---:|---:|---:|
| `wikidata-x4/1T` | `1.0241 [1.004, 1.044]` | `1.0105 [0.964, 1.059]` | `35.13 vs 35.10 MiB` |
| `wikidata-x4/4T` | `1.0043 [0.988, 1.021]` | `0.9997 [0.962, 1.039]` | `99.29 vs 102.57 MiB` |
| `wikidata-x4/8T` | `1.0034 [0.982, 1.025]` | `0.9860 [0.973, 0.999]` | `65.99 vs 64.73 MiB` |
| `text/1T` | `0.9696 [0.927, 1.014]` | `0.9720 [0.898, 1.052]` | `27.23 vs 27.00 MiB` |
| `text/8T` | `0.9985 [0.941, 1.059]` | `0.9975 [0.976, 1.020]` | `100.51 vs 100.16 MiB` |

### 2. Base — Default Features (`cand_base_def` vs `ctrl_base_def`, `n = 11`)

| Cell | Ctrl CPU | Cand CPU | CPU GM [95% CI] | Wall GM | Ctrl RSS | Cand RSS | RSS GM [95% CI] | Delta RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4/1T` | 3.917s | 3.852s | `0.9904 [0.960, 1.022]` | `0.9900` | 35.15M | 13.24M | **`0.3861 [0.377, 0.395]`** | `-21.91M` |
| `wikidata-x4/4T` | 4.453s | 4.442s | `1.0111 [0.992, 1.030]` | `0.9874` | 97.97M | 80.93M | **`0.8224 [0.786, 0.861]`** | `-17.04M` |
| `wikidata-x4/8T` | 4.097s | 4.058s | `0.9931 [0.981, 1.005]` | `0.9940` | 65.68M | 45.74M | **`0.7169 [0.678, 0.758]`** | `-19.94M` |
| `text/1T` | 0.283s | 0.295s | `1.0190 [0.950, 1.093]` | `0.9969` | 28.11M | 21.11M | `0.7635 [0.734, 0.794]` | `-7.00M` |
| `text/4T` | 0.357s | 0.353s | `0.9838 [0.960, 1.008]` | `1.0348` | 63.60M | 51.66M | `0.8188 [0.800, 0.838]` | `-11.95M` |
| `text/8T` | 0.410s | 0.385s | `0.9508 [0.911, 0.993]` | `0.9867` | 98.98M | 80.73M | `0.8167 [0.802, 0.832]` | `-18.25M` |
| `records/1T` | 0.519s | 0.506s | `0.9849 [0.963, 1.008]` | `0.9307` | 40.84M | 23.56M | `0.5779 [0.571, 0.585]` | `-17.28M` |
| `records/4T` | 0.567s | 0.565s | `1.0035 [0.969, 1.039]` | `1.0340` | 60.98M | 48.97M | `0.8041 [0.786, 0.822]` | `-12.01M` |
| `records/8T` | 0.587s | 0.604s | `1.0180 [0.997, 1.040]` | `0.9698` | 85.95M | 77.16M | `0.8981 [0.877, 0.919]` | `-8.80M` |
| `random/1T` | 0.446s | 0.440s | `1.0006 [0.979, 1.023]` | `1.0283` | 36.38M | 23.19M | `0.6371 [0.635, 0.640]` | `-13.18M` |
| `random/4T` | 0.476s | 0.485s | `1.0091 [0.992, 1.026]` | `0.9942` | 58.97M | 50.06M | `0.8461 [0.829, 0.864]` | `-8.91M` |
| `random/8T` | 0.513s | 0.504s | `0.9945 [0.966, 1.024]` | `0.9834` | 85.34M | 73.68M | `0.8790 [0.865, 0.893]` | `-11.65M` |
| `runs/1T` | 0.052s | 0.047s | `0.9094 [0.858, 0.964]` | `0.9485` | 33.02M | 29.05M | `0.8969 [0.870, 0.925]` | `-3.97M` |
| `runs/4T` | 0.053s | 0.049s | `0.9121 [0.854, 0.975]` | `0.9141` | 30.96M | 28.41M | `0.9192 [0.897, 0.942]` | `-2.55M` |
| `runs/8T` | 0.056s | 0.050s | `0.9172 [0.850, 0.990]` | `0.9178` | 31.10M | 28.48M | `0.9163 [0.885, 0.949]` | `-2.62M` |
| `pattern/1T` | 0.191s | 0.185s | `1.0168 [0.922, 1.121]` | `0.9704` | 12.46M | 12.44M | `1.0129 [0.980, 1.047]` | `-0.02M` |
| `pattern/4T` | 0.238s | 0.235s | `0.9936 [0.955, 1.034]` | `1.0846` | 37.94M | 36.35M | `0.9695 [0.939, 1.001]` | `-1.59M` |
| `pattern/8T` | 0.281s | 0.278s | `0.9940 [0.948, 1.042]` | `1.0207` | 68.85M | 68.95M | `1.0074 [0.992, 1.023]` | `+0.10M` |
| `onebyte/1T` | 0.085s | 0.083s | `0.9836 [0.940, 1.029]` | `1.1154` | 52.45M | 51.61M | `0.9651 [0.942, 0.989]` | `-0.83M` |
| `onebyte/4T` | 0.084s | 0.082s | `0.9748 [0.921, 1.032]` | `1.0194` | 51.20M | 48.71M | `0.9511 [0.930, 0.973]` | `-2.48M` |
| `onebyte/8T` | 0.082s | 0.083s | `0.9771 [0.927, 1.030]` | `0.9461` | 51.34M | 49.02M | `0.9569 [0.935, 0.979]` | `-2.33M` |

### 3. Base — `--features forward-anchor-lanes` (`cand_base_lanes` vs `ctrl_base_lanes`, `n = 11`)

| Cell | Ctrl CPU | Cand CPU | CPU GM [95% CI] | Wall GM | Ctrl RSS | Cand RSS | RSS GM [95% CI] | Delta RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4/1T` | 3.313s | 3.349s | `0.9983 [0.980, 1.017]` | `0.9697` | 35.19M | 13.37M | **`0.3862 [0.378, 0.394]`** | `-21.82M` |
| `wikidata-x4/4T` | 4.464s | 4.560s | `1.0067 [0.990, 1.024]` | `1.0005` | 101.62M | 80.49M | **`0.7956 [0.764, 0.829]`** | `-21.13M` |
| `wikidata-x4/8T` | 3.579s | 3.534s | `0.9920 [0.976, 1.008]` | `0.9883` | 66.78M | 45.70M | **`0.7050 [0.662, 0.750]`** | `-21.08M` |
| `text/1T` | 0.288s | 0.283s | `0.9861 [0.956, 1.017]` | `0.9113` | 27.16M | 21.03M | `0.7764 [0.753, 0.801]` | `-6.13M` |
| `text/4T` | 0.355s | 0.350s | `0.9821 [0.955, 1.010]` | `1.0151` | 64.83M | 51.79M | `0.7916 [0.773, 0.811]` | `-13.04M` |
| `text/8T` | 0.400s | 0.386s | `1.0098 [0.950, 1.074]` | `1.0727` | 100.05M | 81.55M | `0.8190 [0.799, 0.840]` | `-18.50M` |
| `records/1T` | 0.502s | 0.497s | `0.9845 [0.956, 1.013]` | `0.9277` | 40.91M | 23.56M | `0.5781 [0.573, 0.583]` | `-17.34M` |
| `records/4T` | 0.551s | 0.541s | `0.9676 [0.930, 1.006]` | `0.9516` | 61.10M | 49.23M | `0.8006 [0.775, 0.827]` | `-11.87M` |
| `records/8T` | 0.580s | 0.569s | `0.9803 [0.949, 1.012]` | `0.9814` | 85.48M | 75.74M | `0.8784 [0.864, 0.893]` | `-9.75M` |
| `random/1T` | 0.439s | 0.430s | `0.9890 [0.973, 1.005]` | `0.9675` | 36.39M | 23.30M | `0.6400 [0.637, 0.643]` | `-13.09M` |
| `random/4T` | 0.481s | 0.471s | `1.0062 [0.967, 1.047]` | `1.0056` | 58.44M | 48.97M | `0.8428 [0.812, 0.875]` | `-9.47M` |
| `random/8T` | 0.498s | 0.509s | `0.9992 [0.961, 1.039]` | `1.0022` | 83.08M | 75.53M | `0.9077 [0.889, 0.927]` | `-7.55M` |
| `runs/1T` | 0.051s | 0.050s | `0.9658 [0.926, 1.008]` | `1.0298` | 32.23M | 29.40M | `0.9128 [0.869, 0.958]` | `-2.83M` |
| `runs/4T` | 0.054s | 0.054s | `0.9831 [0.943, 1.025]` | `1.0552` | 30.96M | 28.39M | `0.9135 [0.875, 0.954]` | `-2.57M` |
| `runs/8T` | 0.055s | 0.051s | `0.9237 [0.863, 0.988]` | `0.9835` | 31.04M | 28.45M | `0.9060 [0.874, 0.939]` | `-2.59M` |
| `pattern/1T` | 0.174s | 0.207s | `1.1085 [0.994, 1.236]` | `1.1315` | 12.38M | 12.40M | `0.9984 [0.975, 1.022]` | `+0.02M` |
| `pattern/4T` | 0.241s | 0.252s | `1.0319 [0.991, 1.074]` | `1.0506` | 36.20M | 35.99M | `0.9953 [0.974, 1.018]` | `-0.21M` |
| `pattern/8T` | 0.283s | 0.290s | `1.0377 [0.996, 1.082]` | `1.0822` | 68.87M | 69.78M | `1.0094 [0.995, 1.024]` | `+0.91M` |
| `onebyte/1T` | 0.080s | 0.081s | `1.0438 [0.966, 1.128]` | `1.0690` | 54.00M | 52.47M | `0.9626 [0.947, 0.978]` | `-1.53M` |
| `onebyte/4T` | 0.085s | 0.083s | `0.9727 [0.908, 1.042]` | `0.9807` | 51.26M | 52.12M | `0.9808 [0.956, 1.007]` | `+0.86M` |
| `onebyte/8T` | 0.086s | 0.091s | `0.9992 [0.932, 1.071]` | `1.0366` | 52.03M | 51.21M | `0.9751 [0.949, 1.002]` | `-0.82M` |

### 4. `JCC-32B` — Default Features (`cand_jcc_def` vs `ctrl_jcc_def`, `n = 11`)

| Cell | Ctrl CPU | Cand CPU | CPU GM [95% CI] | Wall GM | Ctrl RSS | Cand RSS | RSS GM [95% CI] | Delta RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4/1T` | 3.517s | 3.695s | `1.0164 [0.986, 1.047]` | `1.3624`* | 35.35M | 13.45M | **`0.3893 [0.379, 0.400]`** | `-21.91M` |
| `wikidata-x4/4T` | 4.361s | 4.385s | `1.0056 [0.990, 1.021]` | `1.0270` | 103.59M | 78.32M | **`0.7825 [0.751, 0.816]`** | `-25.27M` |
| `wikidata-x4/8T` | 3.864s | 3.853s | `0.9952 [0.976, 1.015]` | `0.9645` | 66.00M | 45.43M | **`0.7025 [0.668, 0.739]`** | `-20.57M` |
| `text/1T` | 0.288s | 0.282s | `0.9854 [0.939, 1.034]` | `1.0192` | 28.38M | 21.29M | `0.7891 [0.745, 0.836]` | `-7.09M` |
| `text/4T` | 0.354s | 0.345s | `0.9773 [0.938, 1.018]` | `1.0096` | 65.49M | 52.43M | `0.7991 [0.788, 0.810]` | `-13.06M` |
| `text/8T` | 0.382s | 0.384s | `1.0028 [0.970, 1.037]` | `0.9894` | 100.24M | 81.61M | `0.8080 [0.791, 0.826]` | `-18.63M` |
| `records/1T` | 0.506s | 0.487s | `0.9749 [0.955, 0.996]` | `0.9707` | 41.09M | 23.75M | `0.5804 [0.576, 0.585]` | `-17.34M` |
| `records/4T` | 0.545s | 0.540s | `0.9667 [0.928, 1.007]` | `0.9506` | 61.34M | 51.89M | `0.8312 [0.809, 0.854]` | `-9.45M` |
| `records/8T` | 0.567s | 0.570s | `1.0052 [0.989, 1.022]` | `1.0462` | 85.41M | 76.59M | `0.8898 [0.873, 0.907]` | `-8.82M` |
| `random/1T` | 0.411s | 0.409s | `0.9946 [0.973, 1.017]` | `1.0020` | 36.61M | 23.48M | `0.6415 [0.639, 0.644]` | `-13.13M` |
| `random/4T` | 0.471s | 0.473s | `0.9924 [0.958, 1.028]` | `0.9458` | 59.70M | 49.90M | `0.8303 [0.790, 0.873]` | `-9.80M` |
| `random/8T` | 0.496s | 0.492s | `0.9916 [0.969, 1.015]` | `0.9858` | 84.06M | 74.22M | `0.8818 [0.860, 0.905]` | `-9.84M` |
| `runs/1T` | 0.052s | 0.049s | `0.9248 [0.889, 0.962]` | `0.9177` | 32.73M | 29.46M | `0.9253 [0.902, 0.950]` | `-3.27M` |
| `runs/4T` | 0.054s | 0.053s | `0.9555 [0.905, 1.008]` | `1.2426` | 31.07M | 28.58M | `0.9043 [0.862, 0.949]` | `-2.50M` |
| `runs/8T` | 0.058s | 0.052s | `0.8912 [0.818, 0.971]` | `1.0793` | 31.31M | 29.19M | `0.9192 [0.883, 0.957]` | `-2.12M` |
| `pattern/1T` | 0.215s | 0.208s | `0.9479 [0.876, 1.025]` | `0.8899` | 12.59M | 12.61M | `1.0051 [0.971, 1.040]` | `+0.02M` |
| `pattern/4T` | 0.252s | 0.241s | `0.9740 [0.928, 1.022]` | `0.9631` | 36.32M | 36.37M | `1.0039 [0.981, 1.027]` | `+0.04M` |
| `pattern/8T` | 0.283s | 0.294s | `1.0311 [0.984, 1.081]` | `1.0861` | 68.04M | 69.18M | `1.0151 [0.996, 1.034]` | `+1.14M` |
| `onebyte/1T` | 0.078s | 0.078s | `0.9926 [0.916, 1.076]` | `0.8649` | 53.76M | 52.32M | `0.9702 [0.950, 0.991]` | `-1.45M` |
| `onebyte/4T` | 0.086s | 0.086s | `0.9893 [0.913, 1.072]` | `0.9910` | 51.36M | 52.68M | `1.0059 [0.980, 1.033]` | `+1.32M` |
| `onebyte/8T` | 0.089s | 0.086s | `0.9514 [0.902, 1.003]` | `0.9992` | 51.36M | 49.12M | `0.9677 [0.943, 0.993]` | `-2.24M` |

\*`wikidata-x4/1T` wall GM `1.3624` reflects concurrent VM host scheduling contention during those rounds (paired CPU GM remained flat at `1.0164 [0.986, 1.047]`; in the other 3 matrices `wikidata-x4/1T` wall GM was `0.9900`, `0.9697`, and `0.8905`).

### 5. `JCC-32B` — `--features forward-anchor-lanes` (`cand_jcc_lanes` vs `ctrl_jcc_lanes`, `n = 11`)

| Cell | Ctrl CPU | Cand CPU | CPU GM [95% CI] | Wall GM | Ctrl RSS | Cand RSS | RSS GM [95% CI] | Delta RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4/1T` | 3.302s | 3.299s | `0.9840 [0.953, 1.016]` | `0.8905` | 35.40M | 13.50M | **`0.3851 [0.378, 0.393]`** | `-21.90M` |
| `wikidata-x4/4T` | 4.668s | 4.683s | `1.0096 [0.996, 1.024]` | `1.0123` | 99.52M | 81.64M | **`0.8247 [0.783, 0.869]`** | `-17.87M` |
| `wikidata-x4/8T` | 3.530s | 3.698s | `1.0287 [0.996, 1.063]` | `1.0232` | 67.03M | 45.66M | **`0.7292 [0.680, 0.782]`** | `-21.36M` |
| `text/1T` | 0.290s | 0.296s | `1.0175 [0.969, 1.068]` | `1.0076` | 28.27M | 21.65M | `0.7923 [0.756, 0.830]` | `-6.62M` |
| `text/4T` | 0.382s | 0.362s | `0.9485 [0.892, 1.009]` | `0.9648` | 65.07M | 52.23M | `0.8016 [0.789, 0.815]` | `-12.85M` |
| `text/8T` | 0.413s | 0.422s | `1.0105 [0.954, 1.070]` | `1.0598` | 100.95M | 82.38M | `0.8124 [0.794, 0.832]` | `-18.57M` |
| `records/1T` | 0.516s | 0.491s | `0.9659 [0.922, 1.012]` | `1.0345` | 41.07M | 23.57M | `0.5753 [0.574, 0.577]` | `-17.50M` |
| `records/4T` | 0.562s | 0.550s | `0.9822 [0.962, 1.003]` | `0.9598` | 60.46M | 49.18M | `0.8258 [0.808, 0.844]` | `-11.28M` |
| `records/8T` | 0.580s | 0.582s | `1.0108 [0.985, 1.038]` | `0.9801` | 85.18M | 75.72M | `0.8878 [0.865, 0.911]` | `-9.46M` |
| `random/1T` | 0.437s | 0.430s | `0.9747 [0.928, 1.024]` | `0.9769` | 36.50M | 23.31M | `0.6384 [0.636, 0.641]` | `-13.19M` |
| `random/4T` | 0.477s | 0.478s | `0.9967 [0.975, 1.018]` | `0.9988` | 58.80M | 48.61M | `0.8411 [0.806, 0.878]` | `-10.19M` |
| `random/8T` | 0.509s | 0.520s | `1.0180 [0.986, 1.052]` | `1.0156` | 83.44M | 75.10M | `0.8980 [0.878, 0.918]` | `-8.34M` |
| `runs/1T` | 0.054s | 0.051s | `0.9596 [0.880, 1.046]` | `0.9533` | 33.84M | 30.36M | `0.8985 [0.867, 0.931]` | `-3.48M` |
| `runs/4T` | 0.059s | 0.050s | `0.8530 [0.803, 0.906]` | `0.8318` | 32.78M | 29.29M | `0.8973 [0.872, 0.923]` | `-3.49M` |
| `runs/8T` | 0.059s | 0.053s | `0.9387 [0.875, 1.007]` | `0.9860` | 33.75M | 31.12M | `0.9178 [0.883, 0.954]` | `-2.63M` |
| `pattern/1T` | 0.197s | 0.187s | `0.9587 [0.840, 1.094]` | `0.9685` | 12.54M | 12.53M | `1.0167 [0.994, 1.040]` | `-0.01M` |
| `pattern/4T` | 0.235s | 0.246s | `1.0320 [1.004, 1.061]` | `1.0291` | 37.86M | 36.28M | `0.9681 [0.933, 1.004]` | `-1.59M` |
| `pattern/8T` | 0.280s | 0.282s | `1.0068 [0.970, 1.045]` | `1.0051` | 67.78M | 67.02M | `0.9853 [0.962, 1.009]` | `-0.77M` |
| `onebyte/1T` | 0.078s | 0.076s | `0.9672 [0.896, 1.044]` | `0.9352` | 54.09M | 52.48M | `0.9656 [0.953, 0.979]` | `-1.61M` |
| `onebyte/4T` | 0.089s | 0.080s | `0.9131 [0.868, 0.960]` | `0.9123` | 51.45M | 52.02M | `0.9835 [0.955, 1.013]` | `+0.57M` |
| `onebyte/8T` | 0.086s | 0.085s | `0.9719 [0.922, 1.025]` | `1.0034` | 51.54M | 49.22M | `0.9740 [0.945, 1.003]` | `-2.31M` |

## Readiness & Handoff

- **Local branch:** `build/input-window-rss-trim` at `d72a1b9635a583aaeab97ec08ba6d032bd34dd06` in `/home/antigravity/wt-input-window-rss` (**not pushed**, clean working tree, `target/` removed).
- **Zero overlap with `#1282`:** No `src/` files are touched in this preview PR; `input-window-rss-trim` remains unclaimed (`status = "idea"`) until `#1282` clears `src/parallel.rs`.
- **Rebase & ship path once `src/parallel.rs` clears:** Claim `input-window-rss-trim`, rebase `d72a1b96` onto `origin/master`, verify against `PERFORMANCE-POLICY.md` §2 ("A memory gain is a gain", `>= 10%` primary RSS reduction with no slowdown), and open the implementation PR.
