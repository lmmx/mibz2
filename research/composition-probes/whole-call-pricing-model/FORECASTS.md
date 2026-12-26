# Preregistered Forecasts (Frozen Before Unread i9 Runs)

Frozen 2026-12-26 from `model/whole_call.py` (`SEED = 20261226`, `N_MC = 10,000`) on `origin/master` `29ce1ebc829a` (`v0.5.38` + `#4027`, Wikidata ×4 fresh `decode_parallel(10)` = **125.77 ms**, goal **83.88 ms**).

No i9 hardware dispatch was issued by this investigation. These forecasts are falsifiable predictions for **already-registered** or **proposed** i9 runs.

## 1. Competing single controls & registered PRs

| Candidate / PR | Wall p50 (ms) | [p10, p90] (ms) | Ratio vs 125.77 | DRAM Δ (GB, x4) | Falsification / Reopen Rule |
|---|---:|---|---:|---:|---|
| **`A2` (`#4104`)** | 123.89 | [123.2, 124.4] | 0.985 [0.980, 0.989] | −0.11 [−0.26, +0.01] | **STOP/reprice** if paired CI lower bound > 0.995 OR `base@10W` IMC total falls outside `[2.40, 3.60]` GB (which also decides `loving-goodall` vs `A2` traffic hypothesis). |
| **`H81` (`#4105` arm)** | 124.09 | [123.6, 124.5] | 0.987 [0.983, 0.990] | −0.02 [−0.06, 0.00] | **STOP/reprice** if paired CI lower bound > 0.997 on `wikidata-x4` or regresses `h06` > 1.005. |
| **`b2v9` (`#4106`)** | 123.62 | [122.9, 124.3] | 0.983 [0.977, 0.988] | −0.02 [−0.06, +0.01] | **Prefer `b2v9` over `H81`** if paired `b2v9/H81 < 1.000` in both `default` and `jcc32` (models predict ~−0.47 ms edge from −239k Bcm). |
| **`H81 + LB64` (`#4105`)** | 123.65 | [122.9, 124.3] | 0.983 [0.977, 0.988] | +0.06 [−0.02, +0.16] | **STOP `LB64`** if incremental `h81_lb64/h81_aot` CI spans 1.000 on `wikidata-x4` OR `h06` regresses > +0.5% beyond noise. |
| **`C1-mpw` (early handoff)** | 122.79 | [121.7, 123.8] | 0.976 [0.968, 0.984] | −0.18 [−0.35, −0.05] | **STOP** if `byp_full < 40%` on real 10 cores OR paired CI spans 1.000. |
| **`C1-l3` (sync cleanup)** | 125.25 | [124.8, 125.6] | 0.996 [0.992, 0.999] | −0.02 [−0.08, 0.00] | Sub-bar alone; fold into `C1-mpw` evaluation rather than standalone PR. |
| **`S1a + S2` (sticky+scope)** | ~124.0 | [123.1, 124.9] | 0.986 | −0.03 | Competing scheduler against `C1-mpw`; keep only if it beats `C1-mpw` head-to-head on real 10 cores. |
| **`C2-clflushopt` (contested)** | 121.54 | [118.2, 124.9] | 0.966 [0.940, 0.993] | −0.75 [−1.25, −0.25] | **Decided by breakeven:** `STOP` if `api_s >= 0.99` in either layout or `clflushopt` net flush + RMW-drain cost exceeds **11.9–15.8 cyc/line** (at 17.8 cyc/miss). |
| **`A1-front` (external Q-H)** | 119.33 | [118.7, 120.2] | 0.949 [0.944, 0.956] | −0.10 [−0.20, −0.02] | Owned by `claude/quirky-hopper-j5ap9r`; tracked here only for composed frontier. |

## 2. Diagnostic reading that separates the three models (`#4104` `base` IMC)

| Metric on `base` (`a60552acc`, `wikidata-x4`) | `loving-goodall` replay | `A2` (`#4104`) | `0.5.35` measured ref | What it decides |
|---|---:|---:|---:|---|
| `base@10W` total IMC (GB) | **2.70** [2.40, 3.30] | **3.15** [2.70, 3.60] | 3.452 (3.457) | Whether safe stack already drops below `3.39 B/B` (`2.84 GB`) for 10 GB/s E2 cap. |
| `base@10W − base@8W` direct reads (GB) | **+0.25** [+0.15, +0.38] | (diagnostic) | N/A (`insitu-8` used StreamDecoder!) | Confirms or refutes the `2.5 MiB → 2.0 MiB` L3-share cliff hypothesis (only valid if `W=8` enters `direct`). |

## 3. Composed non-additive stacks (Pareto anchors)

| Stack | Wall p50 (ms) | [p10, p90] (ms) | DRAM p50 (GB, at base=3.15) | Gap to 83.88 ms |
|---|---:|---|---:|---:|
| **`b2v9 + A2`** (safe Wave 2 build candidate) | **122.21** | [121.3, 123.0] | 3.01 (3.59 B/B) | +38.3 ms |
| **`b2v9 + A2 + C1-mpw`** (safe, 0 unsafe) | **119.54** | [118.2, 120.8] | 2.82 (3.36 B/B) | +35.7 ms |
| **`b2v9 + A2 + C1-mpw + FlatQ + C3-tile8`** (Tier-1 Pareto safe) | **117.85** | [116.3, 119.3] | 2.74 (3.27 B/B) | +34.0 ms |
| **`b2v9 + A2 + C1-mpw + FlatQ + C2`** (Tier-2 Pareto risk-bearing) | **114.37** | [110.9, 117.7] | 1.99 (2.37 B/B) | +30.5 ms |
| **`A1 + b2v9 + A2 + C1-mpw + C2`** (Tier-3 Pareto full non-HELD) | **110.09** | [106.5, 113.6] | 1.96 (2.33 B/B) | +26.2 ms |

## 4. What evidence reopens the 10 GB/s route (`83.88 ms`)

1. **Non-algorithmic floor** (`4 KiB` fresh faults `23.4` + user copy `4.4` + scratch `3.0` + CRC/RLE1 `7.9` + magic `2.4` + serial gap `2.8` = **`43.9 ms`**) leaves **`40.0 ms`** (`~405 core-ms`) for ALL algorithmic stages combined.
2. Even after `A1 + b2v9 + A2 + C1-mpw + C2` (`110.1 ms`), **`26.2 ms` wall (`~266 core-ms`, `39.6%` of remaining algorithmic work)** must still be eliminated from:
   - `Huffman` (`14.0 ms` wall / `140 core-ms`)
   - `A1` remaining front (`~9.5 ms` wall / `95 core-ms`)
   - `UC` inverse-BWT pool (`~47.0 ms` wall / `470 core-ms`, owned by `focused-mayer`).
3. **E2 traffic cap** (`3.39 B/B = 2.84 GB`) is lifted by the Tier-1 safe stack under `base_dram <= 3.25 GB`, and lifted under *every* `base_dram` hypothesis (`2.70..3.45 GB`) once `C2` or `hosted-links` confirms.
4. **Reopening held `2 MiB` output pages** (owner decision only; NOT proposed here) shifts the floor by `~9.8 ms` net on paper (`+7..+14 ms` before waits/admission/frag), still leaving **`+21.9 ms` (`~222 core-ms`)** of algorithmic work to remove.
