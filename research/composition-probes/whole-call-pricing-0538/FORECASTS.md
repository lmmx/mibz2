# Preregistered Forecasts for Unrun Open i9 Experiments

Frozen 2026-12-26 against `v0.5.38` fresh contiguous `decode_parallel` (`125.77 ms`, `6.67 GB/s`, Wikidata ×4, 10 unrestricted threads on i9-10900K), before any of these experiments has executed on hardware.

| PR / Run | Arm vs Control | Model Forecast (`api_s` ratio / ms) | Published PR Forecast | Primary Falsification Trigger |
|---|---|---|---|---|
| **#4104** `bench-ten-worker-memory-traffic-i9` | `A2` vs base (`a60552ac`) | **0.991** `[0.984, 0.996]` (`-1.1 ms`, `[-2.0, -0.5]`) | `0.978` (hopeful) / `0.990–0.993` (#4109 prose) | If `A2` beats `0.982` (`> 2.3 ms`), our `replay-4` finding missed genuine 10-worker buffer-bloat eviction savings on the i9 (update `C4`). |
| **#4104** `bench-ten-worker-memory-traffic-i9` | `base` `0.5.38` IMC traffic (10T, x4) | **2.70–3.25 GB** (`3.22–3.88 B/B`; note `0.5.35` was `3.46 GB`) | `fresh-output` `PREDICTIONS.md`: `2.70 GB [2.40, 3.30]`; `R4` 10T-8T reads `+0.25 GB` | If `0.5.38` reads exceed `1.45 GB` or `R4 < +0.15 GB`, withdraw L3-cliff displacement credit and re-check `DRAM_0538_BB` in `model.py`. |
| **#4111** `bench-strip-constructor-lb64-i9` | `h81` vs `stock` | **0.978** `[0.971, 0.984]` (`-2.8 ms`, `[-3.6, -2.0]`) | `0.979 / 0.978` (`-2.7 ms`) | If `h81/stock > 0.990`, Callgrind `U`→i9 factor is `< 0.35×` (re-price `b2v9` and `uc-intermediate`). |
| **#4111** `bench-strip-constructor-lb64-i9` | `b2v9` vs `stock` | **0.976** `[0.971, 0.983]` (`-3.0 ms`, `[-3.7, -2.2]`) | `0.977 / 0.977` (`-2.9 ms`) | If `b2v9` loses to `h81` by `> 0.5%`, misprediction savings were outweighed by `+13.7M Ir` + `+88.8k DL`. |
| **#4111** `bench-strip-constructor-lb64-i9` | `lb64` vs `b2v9` | **0.994** `[0.990, 1.002]` (`-0.7 ms`, `[-1.2, +0.2]`) | `0.990 / 0.992` (`-1.1 ms`) | **Key test of Contradiction C5:** if `lb64/b2v9 >= 0.998`, `+415.5k DL/x1` (`+106 MB/x4` plan misses) neutralized the `-70.9M Ir` finish gain. |
| **#4100** `bench-direct-handoff-volume-i9` | `S` vs `stock` (mutually exclusive w/ `H81`/`b2v9`) | **0.991** `[0.987, 0.996]` (`-1.1 ms`, `[-1.6, -0.5]`) | `124.66 ms` (`-1.11 ms`) | Only competitive if both `H81` and `b2v9` fail on i9. |
| **#4097** `bench-ordered-rank-j3-i9` | `W1` vs `stock` (mutually exclusive w/ `H81`/`b2v9`/`S`) | **0.996** `[0.992, 1.001]` (`-0.56 ms`, `[-1.0, +0.1]`) | `-0.564 ms` | Dominated by `b2v9`/`H81` on counts; LL misses rose in sim. |
| **#4101** `bench-settled-word-quanta-i9` | `FIUW8` vs `stock` (overlaps `LB64`) | **0.9975** `[0.996, 0.9996]` (`-0.31 ms`) | `0.996 / 0.998` (`-0.19` to `-0.43 ms`) | Sub-bar on Wikidata; stress loses (`-1.37 ms` est.); overlaps `LB64`. |

## Forecast for the Zero-Unsafe Proposed Composition (`b2v9 + A2`)

Not yet run as a combined binary. Note `PR #4109` (`A2`) and `PR #4111` (`b2v9`) share 2 interface files (`src/open.rs`, `src/open/out_tail_tour/program.rs`) with orthogonal mechanisms (`page_tape` vs `strip_ctor`+`aa_wire_rle1`).

- **Predicted `b2v9 + A2` vs `0.5.38`:** **`122.14 ms [121.58, 122.65]`** (`0.971 [0.967, 0.975]`, **`6.87 GB/s`**, `0` new unsafe, **`8.7%` of the 41.89 ms gap closed**).
- **Predicted `b2v9 + LB64 + A2` vs `0.5.38`:** **`121.64 ms [121.00, 122.25]`** (`0.967 [0.962, 0.972]`, **`6.90 GB/s`**, `2` new unsafe calls, **`9.9%` of gap**, DRAM `4.15 B/B` -> `d85 = 121.84 ms`).
- **Predicted `b2v9 + LB64 + A2` vs naive sum of PR headlines (`-2.9 - 1.1 - 2.8 = -6.8 ms -> 119.0 ms`):** naive sum **overstates gain by `+2.7 ms` (65%)** by ignoring `A2` `replay-4`, `LB64` `DL` misses, stack attenuation (`c ≈ 0.90`), and fault-rate contention.

## What Would Falsify the Whole-Call Model

1. **Non-linear concurrency shift:** if a pure user-CPU intervention on `v0.5.38` moves `api_s` at `Δcpu / Δapi_s` outside `[9.3, 10.6]` cores on Wikidata ×4 (outside `±5%` of `eta_par = 9.94`).
2. **Kernel fault serialization surprise:** already flagged in `calibrate.py` (`direct-mpw-128k` / `direct-mpw-block`) — any intervention issuing blocking `mmap_lock` calls or surging `offcore_demand_rfo` is outside the linear `Δcpu / 9.94` regime.
3. **Unmeasured `0.5.38` IMC cliff:** if `#4104` shows `0.5.38` traffic is already `<= 2.9 B/B` (instead of `3.2–3.9 B/B`), the DRAM cap (`d85`) relaxes immediately and moves the bottleneck purely onto user CPU + 4 KiB kernel faults.
