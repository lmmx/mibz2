# Synthesis pass 56: post-OpenCells scattered-anchor ceiling, two-sensor release invalidation, and cold i9 bundle `485aec45`

Window: `e539658a..df39b77b` (`49f7d2e1`, `#1946` `7b2c210f`, `6299b932`, `#1930` `28c1153f`, `#1904` `df39b77b`), cross-checked cold against `#1944` (`95a9eed6`), `frontier/surface.tsv`, and returned physical i9 bundle `origin/evidence 485aec45` (`segmented-scratch/run-20261130T180042Z.tar.gz`).

Run `python3 docs/notebook/2026-11-30-synthesis-fifty-sixth-pass/verify.py` from the repository root to re-verify all six raw SHA-256 digests, phase lower bounds, census totals, git diffs, source predicates, and the `485aec45` tarball digest.

## 1. One structural root cause separates `BandBipartite v5` (`#1946`) from contiguous `k`-gram return bands (`#1944`), plus a stitched-4-lane harness bias

Cold audit of `#1946` (`heldout_v5_native.txt` `1d0ccf73…`, `heldout_v5_baseline.txt` `44b7270c…`, `exact_v5.txt` `593fa674…`) confirms every reported number for `v5`: decisive cross-build online constructor records (`348.18 ms` native / `377.60 ms` baseline COLD, zero `min..max` overlap against `v2`–`v4`) and clean `guard_runs` repair (`-0.6%` / `+0.5%` vs `ctrl_fwd`).

Cross-reading `#1946`'s phase ledger against `#1944` (`census.tsv` `b790817c…`) exposes three relations neither receipt states alone:

1. **Zero-`cens+cut`, zero-`bsort` lower bound rules out paid crossing for single-round `BandBipartite` even under an oracle partition:**

| Build & arm (COLD, 116 held-out blocks) | `C` (ms) | `rank + wire_ex` (ms) | Full zero-`cens+cut` floor (ms) | `E` gain vs 1L `ctrl_fwd` | `E` gain vs 4L `ctrl_fwd_4lane` | Floor / 1L gain | Floor / 4L gain |
|---|---:|---:|---:|---:|---:|---:|---:|
| Native `v5_B4_lit_only` (`10.883 M` vis) | 348.18 | 106.53 | 121.86 | 19.50 ms | 13.71 ms | **6.25x** | **8.89x** |
| Native `v5_B2_compact` (`10.082 M` vis) | 444.57 | 138.13 | 158.84 | 26.21 ms | 17.53 ms | **6.06x** | **9.06x** |
| Baseline `v5_B4_lit_only` (`10.883 M` vis) | 377.60 | 117.53 | 129.05 | 18.62 ms | 9.44 ms | **6.93x** | **13.67x** |
| Baseline `v5_B2_compact` (`10.082 M` vis) | 455.13 | 147.55 | 163.55 | 25.17 ms | 13.99 ms | **6.50x** | **11.69x** |

Even if `#1946`'s proposed `v6` sampled/band-level digram cut reduced `cens+cut` (`91.89–151.15 ms`) and `bsort` (`6.49–7.31 ms`) to `0.00 ms`, the residual post-`OpenCells` re-indexing tax (`rank + qdec + dict + wire_excess + a6a/a6b_excess`) remains **6.1–13.7x** larger than the entire consumer reward. Indeed, replacing `row_map` with `v5`'s packed rank table saved `-22.9..-33.1 ms` in `rank` while *adding* `+11.05..+18.65 ms` to `wire` (`v4 -> v5`: `38.87 -> 49.92` native, `37.60 -> 56.21` baseline) because scattered surviving rows still require a rank lookup on every wired edge. Further `BandBipartite` golf (`v6`) can improve the standalone single-round constructor record, but cannot cross paid `ctrl_fwd` on a 19.5–25.5% visit cut.

2. **Stitched 4-lane emit in `open_core.rs` biases `4l` consumer numbers against contracted arms:** On `ctrl_fwd`, 4-lane cuts `E` cleanly (`121.34 -> 116.29 ms` native COLD, `119.97 -> 112.47 ms` baseline COLD). On `v5`, switching to `4l` makes `E` *slower* in **7 of 8** held-out cells (`v5_B2 -> v5_B3_4l`: `95.13 -> 98.76 ms` native COLD `+3.63 ms`, `94.80 -> 98.48 ms` baseline COLD `+3.68 ms`, `94.98 -> 99.68 ms` native WARM `+4.70 ms`). Cold inspection of `open_core.rs:1216–1365` shows `emit_fwd_4lane_online` resizes four `n/2` `lane_bufs` and copies all `104.4 MB` into `out` (`out[pos..pos + take].copy_from_slice(...)`), unlike production's zero-stitch 32 KiB slab `src/open/lanes.rs`. Shrinking `edges` (`455.5 -> 339.5 KiB/blk`) shrinks the MLP gain below that fixed `104.4 MB` stitch copy.

3. **Bridge to `#1944` (`top_2gram` / `top_3gram`) and `synthesise-55`:** Scattered anchor sets (`BandBipartite` and RePair `F1a`/`F1b`, `a = 1.31–1.37 M` held-out) incur `cens+cut` + `rank` + `wire_excess` on top of `OpenCells` (`116–129 ms`). By contrast, a single contiguous `k`-gram BWT interval `A = I(w) ∪ {orig_ptr}` (`a <= 2`) eliminates discovery (`O(1)` backward search), membership (`lo <= x < hi`), and rank (`idx = x - lo`), while cutting held-out visits `2.85–4.78x` (`4.75 M` / `2.83 M` vs `ctrl_fwd` `13.53 M` and `v5_B4` `10.88 M`) at smaller total footprint (`top_3gram`: `36.82 MB` direct `4 B/anchor`, `35.92 MB` 12 B packed bands vs `ctrl_fwd` `58.73 MB` and `v5_B4` `52.86 MB`). Critically, `top_3gram` has only **`B_0 = 741,512`** return bands on held-out (`0.0988 r`, `10.13` `L`-runs/band; `1.49 M` across 233 primary blocks vs `OpenCells`'s `1.80 M` Rauzy nodes and `14.44 M` bands). The real online-construction question is therefore bypassing `OpenCells` to build `top_2gram`/`top_3gram` directly in `L`-run band space — contingent on the pending uncontended prebuilt-consumer benchmark confirming that the `7.4–12.0%` cold 1-use visit tail (`U_1/n = 14.3–17.0%`) does not erase the visit gain.

## 2. Two-sensor performance-scope mismatch invalidated `v0.5.23`'s two passed physical i9 runs (`17e59841` and `0cabfed8`)

Cold inspection of `49f7d2e1`, `.github/ci_scope.py`, `.github/workflows/{CI,test,deploy}.yml`, `bench/release_preflight.py`, and `frontier/tools/frontier.py` reveals a direct contradiction between the two release-scope sensors:

- Between `c0e9725a` (`v0.5.23` r2 `VALID PASS`, `0cabfed8`) and `df39b77b`, `git diff --name-only` across `src/`, `python/`, `Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `build.rs`, `examples/ab.rs`, `rust-toolchain.toml`, `.github/workflows/CI.yml`, and `.github/workflows/deploy.yml` is **empty**. The sole file changed under `.github/` is `.github/ci_scope.py` (`#1865`, `b6fc2cfd`).
- `.github/ci_scope.py` is called only by `CI.yml:51` and `test.yml:26–27` (never `deploy.yml`), and line 70 unconditionally returns `True, "release tag"` on `refs/tags/*`. It cannot change a release build, wheel, crate, or worker cost.
- Yet `frontier/tools/frontier.py:2737–2768` (`performance_input_fingerprint`) hashes only `PERFORMANCE_INPUT_PATHS` (`perf-fp 68d94c6faf1d6dca`, unchanged — so `brief` showed `Candidate validation active` and never warned `#1865` to defer), while `bench/release_preflight.py` rejected **both** `0cabfed8` and `17e59841` for two reasons:
  1. `bench/release_preflight.py:1211–1215` (`_check_recalibration_5c`) tests `not is_non_performance_path(p) and _normalize_path(p) not in TRIM_ONLY_PATHS` instead of its own `is_worker_cost_path(p)` (defined at lines 122–144 and 245–249), so any fail-closed non-Rust path falsely invalidates §5c worker-count recalibration;
  2. `NON_PERFORMANCE_EXACT` (lines 78–119) omits `.github/ci_scope.py`.

Opened `idea` claim `preflight-scope-alignment` to audit and align these predicates between releases (with independent review; no waiving of `release-0-5-23`'s active gate).

## 3. Cold readback of returned physical i9 bundle `485aec45` (`segmented-scratch`)

SHA-256 verified (`da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74`). Frozen verdict `STOP` holds strictly under C2: **36 of 37 gates PASS**, with large physical i9 wall and RSS gains across Segmented corpora: `text/1` RSS `0.8375 [0.8355, 0.8395]` (`24.4 -> 20.5 MiB`), `text/4` wall `0.9595` (RSS `0.9129`), `text/8` wall `0.9247 [0.9009, 0.9492]` (RSS `0.9009`, `103.8 -> 93.0 MiB`), `text/10` wall `0.9336` (RSS `0.8944`), `records/8` RSS `0.8886`, `random/8` RSS `0.8665`, and `pattern/8` wall **`0.8907 [0.8797, 0.9018]`** & RSS **`0.8207`** (`66.9 -> 54.9 MiB`). The **sole** failed gate is `pattern/1` (`wall 1.1225 [1.0841, 1.1623]`, `41.7 -> 46.9 ms`, `+5.2 ms`, RSS `0.8699`) — opposite in sign to `pattern/8` (`-10.9%`), isolating a narrow single-thread `pattern/1` overhead rather than a Segmented throughput regression. Resolving PR `#1872`'s lineage mismatch (`#1819`) and landing the decoupled-flush rescue is high marginal value.

## 4. One sensate-backpressure pattern across three operational bottlenecks

`pulse_open` (`#1904`, global non-stopped-run barrier), `release_preflight._check_recalibration_5c` (broad `not is_non_performance_path` instead of `is_worker_cost_path`), and `pressure_relief` (`recovery-producer-base-ancestry`, advertising `#1864` without `take-review`'s producer-base ancestry check, reproduced live during this session) share one structural cause: **over-broad or mismatched sensor predicates between reporting/deferral and enforcement**. `#1930` (`frontier-cold-loop-fixes`) landed cleanly; incident `2026-11-30T215008Z-5f386a.md` (`log-unavailable` on `#1930`'s ARM64 wheel redirect) remains unreviewed.
