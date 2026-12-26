# Results: `par-fused-pool-lifecycle`

- **Host:** 4-vCPU `INTEL(R) XEON(R) PLATINUM 8581C CPU @ 2.10GHz`, Linux x86_64, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- **Base:** `origin/master` = `d870a2a507eedc3171ce3de4f20aa15831b74179` (post-`v0.5.38` + `#4027` `settled-ranks`).
- **Primary corpus:** exact `wikidata-20261019` dump windows rebuilt from `origin/bench-data` (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `wikidata-x4.bz2` `838,800,784 B`, `1,724` blocks, `932` >= 64 KiB + `792` small blocks).
- **VM scope note:** These runs measure deterministic counters, stage costs, and matched mechanism ratios on a 4-vCPU Xeon VM. They do **not** establish physical 10-core i9-10900K `GB/s` throughput; see [`I9-DIAGNOSTIC.md`](I9-DIAGNOSTIC.md) for the short matched i9 diagnostic proposal.

## 1. Historical Reconciliation Summary

See [`RECONCILIATION.md`](RECONCILIATION.md) for the full pin-by-pin table. `src/pooled/par_fused.rs` has **0 lines diff** across `6efb039e`, `b607368c`, `v0.5.38`, and `origin/master`. The `13.58 ms` historical gap (`108.07 ms` vs `94.494 ms`) splits into:
- **`4.15 ms` (`98.64 - 94.494 ms`)** — decoder/feature delta (`split-flatq` + `retained-ranks` in `#3789`, vs `S*` without `split-flatq` after `#3800` STOP).
- **`9.43 ms` (`108.07 - 98.64 ms`)** — harness, consumer work, affinity, warm-up, and public-entry delta:
  - `ab::Hash::update` over `838.8 MB` on core 0 (the 10th worker of `par_fused`): measured **`141.39 ms` single-threaded CPU** on this 2.1 GHz Xeon (`abhash_only`), cutting `main_decoded` from `~237` blocks to `~95–101` blocks and driving `work_waits` up from `860–3,221` to `3,398–6,012` in our initial trace (`task-169`).
  - Affinity: `bench-release-in-memory` uses `--spread` (pinned CPUs `0..9`); `#3789` and `S*` used `--unpinned` (`20` CPUs).
  - Warm-up: `clock.rs` warms inside the same process; `examples/ab.rs` runs fresh subprocesses.
  - Note: current `master` (`d870a2a50`) adds `settled-ranks` (`#4027`), which was **not** in `v0.5.38`. In our matched 10T probe (`results/paired_all_t10_x4.jsonl`), `v0538_routes / base` was `1.028–1.139x` wall (`1.046–1.112x` CPU), confirming `master`'s `#4027` already recovers substantial CPU on `par_fused`.

## 2. Deterministic Stage Breakdown (`PAR_FUSED_TRACE=1`, `v0_counters` vs `v3_notify_cascade_traced`, `wikidata-x4` 10T fresh)

From `results` / `task-169` and `task-207`:

| Metric | `v0` `internal_endpoint` | `v3_cascade` `internal_endpoint` | `v0` `public_endpoint` | `v3_cascade` `public_endpoint` | `v0` `public_abhash` | `v3_cascade` `public_abhash` |
|---|---:|---:|---:|---:|---:|---:|
| `spawns` (OS threads created/joined) | `18` (`9` with `V1`) | `18` (`9` with `V1`) | `18` (`9` with `V1`) | `18` (`9` with `V1`) | `18` (`9` with `V1`) | `18` (`9` with `V1`) |
| `scan_ms` (incl. wave 1 spawn/join) | `2.82 ms` | `3.62 ms` | `2.66 ms` | `2.72 ms` | `3.13 ms` | `3.42 ms` |
| `wspawn_ms` (wave 2) | `0.10 ms` | `0.13 ms` | `0.11 ms` | `0.13 ms` | `0.13 ms` | `0.14 ms` |
| `levels_ms` / `results_ms` | `0.08 / 0.02 ms` | `0.04 / 0.02 ms` | `0.03 / 0.03 ms` | `0.04 / 0.02 ms` | `0.03 / 0.02 ms` | `0.05 / 0.02 ms` |
| `free_drop_ms` (serial `munmap`) | `1.19 ms` | `1.34 ms` | `0.81 ms` | `1.02 ms` | `0.97 ms` | `1.09 ms` |
| `locks` | `8,153` | `8,122` | `8,086` | `8,189` | `8,081` | `8,127` |
| **`work_waits`** | `1,189` | **`588` (-50.5%)** | `1,481` | **`538` (-63.7%)** | `1,540` | **`716` (-53.5%)** |
| **`nvcsw`** | `1,361` | **`810` (-40.5%)** | `1,664` | **`730` (-56.1%)** | `1,673` | **`939` (-43.9%)** |
| **`nivcsw`** | `377` | **`279` (-26.0%)** | `440` | **`247` (-43.9%)** | `412` | **`340` (-17.5%)** |
| `front_waits` | `17` | `14` | `12` | `21` | `19` | `28` |
| `peak_free` / `misses` / `alloc_mb` | `26 / 26 / 23.71 MiB` | `26 / 26 / 23.71 MiB` | `25 / 25 / 22.80 MiB` | `26 / 26 / 23.71 MiB` | `25 / 25 / 22.80 MiB` | `26 / 26 / 23.71 MiB` |
| `peak_ready_mb` | `21.46 MiB` | `20.60 MiB` | `21.46 MiB` | `21.46 MiB` | `21.46 MiB` | `21.46 MiB` |
| `wall_ms` | `296.71 ms` | **`270.03 ms`** | `289.41 ms` | **`271.05 ms`** | `310.55 ms` | **`305.68 ms`** |

*(In `task-169` on `runs.bz2` 10T, 1-block 9.8 KiB file: `spawns=18`, `scan_ms=2.84 ms`, `join_ms=4.81 ms` vs `cpu_ms=3.97 ms` — thread lifecycle dominated the entire call!)*

## 3. Variant Screen (`results/paired_all_t10_x4.jsonl`, 10T `wikidata-x4`, 6 paired rounds)

- **`V2` (`v2_win2_free_c4`, shrinking `WINDOW_PER_CORE: 4 -> 2`, `READY_BYTE_CAP: 32 -> 16 MiB`, `free_cap: 40 -> 14`):** **REJECTED (STOP).** Although `minflt` fell `12,677 -> 10,033` (`-21%`), `pool_misses` `26 -> 15–17`, and `rss_kb` `103 -> 94 MiB`, wall regressed across **every** mode (`1.131–1.252x`, `0/6`–`1/6` wins) while CPU stayed flat (`0.99–1.06x`), proving the stock window hides block-size skew and must **not** be shrunk.
- **`V1` (`v1_single_spawn`):** Cuts OS thread spawns/joins `18 -> 9` (10T) and `6 -> 3` (4T) via `#![forbid(unsafe_code)]` `OnceLock` + startup scan barrier, zero extra memory.
- **`V3` (`v3_notify_one` / `v3_notify_cascade`):** Replaces `work_cv.notify_all()` on single-block `base` advances with `notify_one()` (keeping `notify_all()` for multi-block skips and `halt()`), plus cascade `notify_one()` inside `claim_work_blocking()` when `can_claim(&st)` remains true after claiming. Zero lost wakeups; slashes `work_waits` `-50% to -64%` and `nvcsw` `-40% to -56%`.
- **`V4` (`v4_single_spawn_cascade_clean.patch` = `V1 + V3`):** **KEPT** (cleanest, cheapest viable mechanism; removes unused `candidates()` helper, `#![forbid(unsafe_code)]`, zero warnings).

## 4. Final Paired Results: `v4_single_spawn_cascade` vs `base` (`default` & `jcc32`, 10 rounds each)

From `results/final_default_t10_x4.jsonl` and `results/final_jcc32_t10_x4.jsonl`:

| Build | Mode | Cond | `base` ms | `v4` ms | Paired Wall Ratio [95% CI] | Wins | CPU Ratio |
|---|---|---|---:|---:|---|---:|---:|
| `default` | `internal_endpoint` | warm | `323.07` | **`292.31`** | **`0.9066 [0.8433, 0.9746]`** | **9/10** | `0.9888` |
| `default` | `internal_endpoint` | fresh | `295.98` | **`286.47`** | **`0.9462 [0.9087, 0.9853]`** | **8/10** | `0.9696` |
| `default` | `public_endpoint` | warm | `314.89` | **`289.81`** | **`0.9149 [0.8607, 0.9725]`** | **9/10** | `0.9903` |
| `default` | `public_endpoint` | fresh | `286.85` | **`265.96`** | **`0.9368 [0.8828, 0.9942]`** | **8/10** | `0.9649` |
| `default` | `public_abhash` | warm | `349.04` | **`325.31`** | **`0.9338 [0.9079, 0.9605]`** | **10/10** | `0.9964` |
| `default` | `public_abhash` | fresh | `313.46` | `317.99` | `1.0152 [0.9905, 1.0405]` | 4/10 | `1.0041` |
| `jcc32` | `internal_endpoint` | warm | `326.39` | **`289.54`** | **`0.8866 [0.8299, 0.9472]`** | **9/10** | `0.9750` |
| `jcc32` | `internal_endpoint` | fresh | `306.72` | **`290.72`** | **`0.9549 [0.9218, 0.9891]`** | **9/10** | `1.0109` |
| `jcc32` | `public_endpoint` | warm | `321.20` | **`287.51`** | **`0.8871 [0.8408, 0.9360]`** | **10/10** | `0.9770` |
| `jcc32` | `public_endpoint` | fresh | `288.79` | `282.55` | `0.9749 [0.9372, 1.0141]` | 6/10 | `1.0129` |
| `jcc32` | `public_abhash` | warm | `352.41` | **`312.69`** | **`0.8978 [0.8528, 0.9452]`** | **10/10** | `0.9674` |
| `jcc32` | `public_abhash` | fresh | `316.08` | `307.63` | `0.9755 [0.9329, 1.0200]` | 8/10 | `0.9784` |

*(Note: on `base`, `warm` was consistently slower than `fresh` across all modes because warm arenas/threads drove more aggressive `notify_all()` thundering herds; `v4` collapsed `warm` down to `fresh`.)*

## 5. Held-Out Corpora (`results/heldout_*.jsonl`, 8 paired rounds)

| Corpus | Build / Threads | Cond | `base` ms | `v4` ms | Paired Wall Ratio [95% CI] | Wins | CPU Ratio | RSS `base -> v4` KiB |
|---|---|---|---:|---:|---|---:|---:|---|
| `runs.bz2` | `default` 10T (x10) | warm | `2.226` | **`1.804`** | **`0.8435 [0.7171, 0.9922]`** | 6/8 | **`0.7752`** | `21,202 -> 15,488` |
| `runs.bz2` | `default` 10T (x10) | fresh | `2.217` | **`1.948`** | **`0.8826 [0.8125, 0.9587]`** | **8/8** | **`0.8110`** | `18,250 -> 15,540` |
| `runs.bz2` | `jcc32` 10T (x10) | warm | `2.320` | **`1.914`** | **`0.8081 [0.7299, 0.8948]`** | **8/8** | **`0.7418`** | `18,178 -> 15,590` |
| `runs.bz2` | `jcc32` 10T (x10) | fresh | `2.154` | **`1.849`** | **`0.8662 [0.8124, 0.9237]`** | **8/8** | **`0.8109`** | `18,142 -> 14,048` |
| `text-x8.bz2` | `default` 10T | warm / fresh | `83.11 / 102.79` | `83.07 / 100.23` | `0.9910 / 0.9727` | 4/8, 7/8 | `0.998 / 0.982` | `159k -> 156k / 149k -> 149k` |
| `text-x8.bz2` | `jcc32` 10T | warm / fresh | `92.85 / 95.86` | `89.01 / 94.79` | `0.9854 / 0.9849` | 4/8, 5/8 | `1.008 / 1.007` | `163k -> 160k / 150k -> 145k` |
| `records.bz2` | `default` 4T (x10) | warm / fresh | `18.45 / 18.33` | `18.91 / 17.49` | `1.0423 /` **`0.9275`** | 4/8, **8/8** | `1.049 / 0.939` | `33.5k -> 34.3k / 33.5k -> 33.8k` |
| `random.bz2` | `default` 4T (x10) | warm / fresh | `17.99 / 17.66` | `17.36 / 17.39` | **`0.9426`** `/ 0.9783` | 6/8, 6/8 | `0.978 / 0.973` | `28.1k -> 26.7k / 28.2k -> 26.3k` |
| `pattern.bz2` | `default` 10T (x10) | warm / fresh | `9.56 / 10.13` | `10.38 / 10.65` | `1.0376 / 1.0200` (CI straddles 1) | 2/8, 2/8 | `1.029 / 1.031` | `47.3k -> 50.9k / 47.2k -> 49.2k` |
| `wikidata-x4` | `default` 4T `public_ep` | warm / fresh | `— / 230.97` | `231.62 / 231.50` | `1.0056 / 0.9899` | 4/8, 5/8 | `1.005 / 0.994` | `93.7k -> 93.7k` |
| `wikidata-x4` | `default` 4T `public_abhash` | warm / fresh | `248.69 / 247.13` | `259.48 / 251.59` | `1.0248 / 1.0364` (CI includes 1) | 2/8, 3/8 | `1.024 / 1.038` | `93.7k -> 93.7k` |

## 6. Exactness & Malformed Parity

- All arms passed byte-exact `ab::Hash` and endpoint parity across `wikidata`, `wikidata-x4`, `text-x8`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
- All arms passed malformed/truncated/trailing/bit-flip parity against `decode_parallel` (38 cases/corpus at `4T` and `10T`).
- Clean `v4_single_spawn_cascade_clean.patch` compiled with **zero warnings** (`#![forbid(unsafe_code)]`) and passed `5/5` `pooled::par_fused::tests` (`empty_streams_succeed_without_fallback`, `bzreader_parallel_in_memory_uses_par_fused_lent_exact_and_early_drop`, `false_magics_and_runt_blocks_preserve_exactness_and_pooling`, `exact_single_and_multistream_across_thread_counts`, `malformed_and_truncated_parity_matches_production`) in `0.26 s`.
- Note: `pattern.bz2` (10T) and `wikidata-x4` (4T `public_abhash`) CIs straddled `1.00` on VM and are explicitly included as guard cells in [`I9-DIAGNOSTIC.md`](I9-DIAGNOSTIC.md).
