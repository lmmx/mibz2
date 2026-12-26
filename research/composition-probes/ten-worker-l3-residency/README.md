# Ten-Worker L3 Residency & Dead-Tile Eviction (`decode_parallel`)

- **Investigation:** `decoder-composition--ten-worker-l3-residency`
- **Branch:** `research/ten-worker-l3-residency`
- **Base commit:** `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, post-`v0.5.38`)
- **Objective:** Public Rust `decode_parallel(data, 10)` on fresh contiguous `wikidata-x4.bz2` (`838,800,784 B`, 1,724 blocks) in **83.88 ms** (10 GB/s) vs **125.77 ms** in `v0.5.38` (6.67 GB/s). Gap: **-41.89 ms wall (-418.87 worker-ms, -33.31%)**.
- **Scope / non-overlap:** Complementary to PR #4104/#4109 (`A2`, `decoder-composition--ten-worker-memory-traffic`), #4105/#4106 (narrow-ID/b2v9/LB64), #3923 (streaming scheduler), #4102 (fallback forward table), #4100 (sparse rank handoff S), and `fresh-output-pay-once` (discovery only). Zero changes to `src/` on `origin/master`; all candidates are standalone `git apply`-ready patches in `candidates/`.

## Executive Summary

Reconciling the archived i9-10900K traces (`SWEEPS.md`, `RECONCILIATION.md`) and simulating the exact i9-10900K L3 geometry (`20 MiB = 10 x 2 MiB 16-way`) in Valgrind Cachegrind proves why `decode_parallel` hits a sharp concurrency cliff between 8 and 10 workers:

1. **Per-worker working set overflows `2.00 MiB/worker` at 10W (fits below `2.50 MiB/worker` at 8W):**
   Measured by `wt-census` on the 928 Open blocks of `wikidata-x4.bz2`: active `Plan` scratch averages **`1,476.4 KiB` (`1.44 MiB`)** (`syms` 104.3 + `OutQ16` 345.3 + `FlatSlice` 138.2 + `edges` 444.0 + `tape` 289.6 + `other` 155.1 KiB). Adding one fresh output block (`dst` = **`878.9 KiB`**) pushes the combined working set to **`2.30 MiB/worker`**, overflowing the 10-worker slice by **`~307 KiB/worker`**.
2. **100% of the `+963.1 MB` `DLmw` cliff is `dst` evicting live reusable scratch:**
   In `base_master`, `spell_inline_long_avx2` (`dst`) writes `836.2 MB` at every L3 size (`d = 0.0 MB`), while total `DLmw` jumps **`888.0 MB` (`16M_1w`) -> `983.4` (`4M_5w`) -> `1,343.6` (`2.5M_8w`) -> `1,851.1 MB` (`2.0M_10w`, `+507.5 MB` from `8W -> 10W` alone)**.
3. **Top candidate `C2` (`candidates/c2-tile-evict.patch`)** evicts strictly interior 64B-aligned cache lines of each dead 32 KiB output tile using `clflushopt` immediately after `crc::update_with` (zero extra copy, zero `sfence`, L1-hot CRC preserved, `program.rs` stays `#![forbid(unsafe_code)]`, runtime CPUID + `#[cfg(not(miri))]` gated).
   - **L3-eviction ceiling (`c2_oracle_32k`, Cachegrind oracle ONLY — NOT a runnable decoder):** cuts `2M_10w` non-`dst` `DLmw` from **`1,014.9 MB -> 269.8 MB` (`-745.1 MB`, `-73.4%` — 11x larger than `A2`'s `-67.9 MB` alone)** and cuts `ILmr` from **`233,408 -> 52,821` (`-77.4%`)**.
   - **Enabling effect for `A2` (PR #4104):** without `C2`, `A2` recovers only `-67.9 MB` (44% of `__memset`'s `153.8 MB`) because `dst` immediately refills L3; **on top of `C2_oracle`**, `A2` cuts another **`-48.8 MB`** (`269.8 -> 221.0 MB`, **-78.2% non-`dst` vs `base_master`**, `ILmr` **`45,836`, `-80.4%`**).
4. **Honest downgrades / defers:**
   - **`C1` (`candidates/c1-direct-handoff.patch`):** did **NOT** reduce cross-worker handoff (`p2f_diff = 1,374/1,724 = 79.7%` unchanged at `window=40`) because only 156–159 blocks finish `Plan` while `i == st.front`. Downgraded to a clean minor sync/free-list hygiene patch (`notify_all` `1,880 -> 823 + 73 notify_one`, `-52.3%` wakeups; `peak_free` `44 -> 34`; `Ir -67.5K`).
   - **`C3` (`candidates/c3-two-tier-outq.patch`):** two-tier `OutQ16` (`1st 240/256`, overflow `1008/1024`) shrinks Open `OutQ16` allocation by `-49.4 KiB/blk` (`-46.9 MB/x4`), saving **`-25.1 MB` `DLmw` at `2.5M_8w`** (`-21.2 MB` on top of `A2`), **but yields `0` net win at `2M_10w` (`+1.4 MB` alone, `-5.2 MB` on top of `A2`)** at **`+16.1M Ir` (`+0.52%`) and `+6.4M Dw`**. **Verdict: DEFER** unless tested *after* `C2` lands (where `OutQ16` becomes the #1 remaining `DLmw` item at `35.4%` of `a2_c2oracle`'s `221.0 MB`).

## Reconciled Cost Taxonomy (i9-10900K Archived Physical Traces)

Full tables and commit pins are in [`SWEEPS.md`](SWEEPS.md) and [`RECONCILIATION.md`](RECONCILIATION.md). Summary on `wikidata-x4.bz2` (`838.8 MB`, 10W, `v0.5.38`):

- **Serial / idle (`10T - C`):** `<= 6.72 ms` wall (PR #4100 `OCCUPANCY.md`); whole-block reordering idle share only `0.7%` (#3912). Perfect packing alone leaves `>= 119.05 ms` (7.05 GB/s).
- **Super-linear concurrency loss (2 MiB/worker L3 cliff + DRAM knee):** `inmem_lent` (zero fresh faults) drops `1,012.3 MB/s/w` (1T) -> `843.8` (8T, `-16.6%`) -> **`776.1` (10T, `-23.3%`, `-8.0%` from `8T -> 10T` alone)**. `stage-counters-i9` (`3271d52f`) shows non-`dst` stages `mtf..chase` cost **`+101.7 core-ms`** (`+490.2M` cyc, `~10.2 ms` wall) more in `10t_direct` than `10t_stream`, led by `wiring` (`18.3% -> 48.2%` BE%, IPC `1.55 -> 1.02`, `+33.5 c-ms` for only `+41.8M` insns). `pool-thread-counters` measured `+88.8–92.6 c-ms` excess `STALLS_L3_MISS`; `pool-contention-combined` measured super-additive `+80.5 c-ms` at 27.8 GB/s IMC.
- **Fresh-output floor:** `contended-first-touch` (`4ec4a8a9`) puts fresh `clear_page`+fault at `12.5 ms` crit path (`+4.9 ms` unnamed kernel residual = `17.4 ms`), matching `inmem_lent(10)` `108.1 ms` vs `decode_parallel(10)` `125.8 ms` (`17.7 ms` gap).
- **Dispatch artifact in `release-decode-parallel`:** `src/parallel.rs:3969` (`whole_output_workers`) requires `shared_cores(t) && threads >= t.phys && t.phys >= 8`, so pinned `T=1..10` (`cpus=0..T-1`) runs `StreamDecoder` (6 workers + scanner, `47.80 ms` x1) while unpinned `T=12..20` (`cpus=all`) runs `placed::contiguous` at `MAX_WORKERS=10` (`36.68 ms` x1).

## Deterministic Measurements (`29ce1ebc8`, `l3_direct_budget`)

All Cachegrind numbers are single-process deterministic simulations (`I1/D1=32 KiB 8-way`, `LL=2 MiB 16-way [10W] / 2.5 MiB 20-way [8W] / 4 MiB 16-way [5W] / 16 MiB 16-way [1W]`) on SHA-verified `wikidata.bz2` (`209,700,196 B`, FNV-1a `7c8f9ec6cf35f47a`), scaled `x4` for `DLmr`/`DLmw` comparison. Raw summary: [`results/cg_matrix.txt`](results/cg_matrix.txt).

| Variant | Status | `Ir` | `Dw` | `2M_10w` `DLmw` (MB ×4) | Δ vs `base` | `2.5M_8w` `DLmw` (MB ×4) | `8W→10W` cliff | `2M_10w` `ILmr` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `base_master` | baseline | `3,070.2M` | `416.6M` | `1,851.09` | — | `1,343.65` | `+507.44` | `233,408` |
| `base_master` (`4M_5w` / `16M_1w`) | baseline | `3,070.2M` | `416.6M` | `983.40` / `887.99` | — | — | — | `13,786` / `5,036` |
| `a2_ctrl` (PR #4104) | control | `3,019.3M` | `366.1M` | `1,783.22` | `-67.87` | `1,289.15` | `+494.07` | `222,179` |
| `c1_direct` | runnable | `3,070.1M` | `416.6M` | `1,850.81` | `-0.28` | — | — | `232,289` |
| `c2_clflushopt` *(VM lacks clflushopt)* | runnable | `3,069.6M` | `416.4M` | `1,851.90` | `+0.81` | — | — | `234,225` |
| `c3_tier2_outq` | runnable | `3,086.2M` | `423.0M` | `1,852.46` | `+1.37` | `1,318.54` (`-25.11`) | `+533.92` | `235,663` |
| `a2_c3` (`A2+C3`) | composed | `3,035.4M` | `372.6M` | `1,777.98` | `-73.11` (`-5.24` vs `A2`) | `1,267.95` (`-21.20` vs `A2`) | `+510.03` | `223,089` |
| `c2_oracle_32k` *(ORACLE ONLY)* | ceiling | `3,066.9M` | `416.4M` | **`269.77`** | **`-1,581.32`** (`-745.1` non-`dst`) | **`114.58`** | **`+155.19`** | **`52,821` (-77.4%)** |
| **`a2_c2oracle` *(ORACLE ONLY)*** | ceiling | **`3,016.6M`** | **`366.0M`** | **`221.01`** | **`-1,630.08`** (`-48.76` vs `c2_orac`) | **`91.85`** | **`+129.16`** | **`45,836` (-80.4%)** |

> **Critical caveat on `c2_oracle_32k` and `a2_c2oracle`:** These overwrite a thread-local 256 KiB tile reset every 32 KiB after real `spell_program_page` + `crc::update_with` + CRC verification (hence their intentional `fnv=eba0b28b0c574ca1` digest). They are **strictly Cachegrind L3-eviction ceiling models**, NOT runnable decoders and NOT measured wall times. Real `clflushopt` hardware execution cannot be simulated by Cachegrind or by this 4-vCPU Xeon VM (which lacks `clflushopt`).

### Per-function `DLmw` (MB ×4 @ `2M_10w`)

| Function | `base_master` | `a2_ctrl` | `c3_tier2_outq` | `c2_oracle_32k` | `a2_c2oracle` |
|---|---:|---:|---:|---:|---:|
| `spell_inline_long_avx2` (`dst`) | `836.18` | `836.18` | `836.18` | `4.19` | `3.92` |
| `ranks::front` (`OutQ16` write) | `161.63` | `183.93` | `155.78` | `34.89` | `29.27` |
| `__memset_avx2_unaligned_erms` (`tape`) | `153.79` | `0.00` | `155.13` | `68.63` | `16.30` |
| `wire_fwd_edges` (`edges` + `OutQ16`) | `144.59` | `145.20` | `141.87` | `32.54` | `30.93` |
| `__memcpy_avx_unaligned_erms` | `138.36` | `133.53` | `136.32` | `27.40` | `25.59` |
| `induced_out_scratch_flat_with` | `101.96` | `104.51` | `101.71` | `19.43` | `18.03` |
| `put_cold_bm8` | `71.81` | `68.85` | `70.63` | `13.06` | `11.45` |
| `wire_fwd_slow` | `68.95` | `67.93` | `74.80` | `18.99` | `18.28` |
| `eliminate_narrow_bm8_avx2` | `43.42` | `40.86` | `46.61` | `9.35` | `8.22` |
| `run_out_u16_const_bits::<17,12>+<18,12>` | `32.93` | `110.00` | `33.47` | `~4.7` | `~37.86` |

*Note:* In `a2_ctrl` and `a2_c2oracle`, `Program::tape` eliminates the `50.4M` `Dw` `__memset`, while shifting `+77.1 MB` (`a2_ctrl`) / `+33.2 MB` (`a2_c2oracle`) onto `run_out_u16_const_bits`. Also after `A2 + C2`, **`OutQ16` (`ranks::front` + `wire_fwd_edges` + `wire_fwd_slow` = `78.48 MB` ×4, `35.5%` of `221.0 MB`)** becomes the single largest remaining L3 write-miss source!

### Census highlights (`results/census_summary.txt`, `wikidata-x4.bz2`, 10W)

- Route split (1,724 blocks): `rank_prog=928` (`835.17 MB`), `prog=4` (`3.60 MB`), `fallback=600` (`33.7 KB`, `tape_cap=434 MB`), `small=192` (`1.86 KB`, `tape_cap=173.7 MB`).
- `C1` window sweep:
  - `base_w40`: `waits=130`, `notify_all=1,880`, `peak_pending=39` (`6.90 MB` live / `34.33 MB` cap), `peak_free=44`, `p2f_diff=1,374/1,724 (79.7%)`, `df_eligible=156`.
  - `c1_w40`: `waits=146`, `notify_all=823` (+`73 notify_one`, **-52.3%**), `peak_pending=38` (`6.58 MB` live / `33.67 MB` cap), `peak_free=34`, `p2f_diff=1,374/1,724 (79.7%)`, `df_hits=159`.
  - `c1_w20`: `waits=636`, `notify_all=1,426` (+`226`), `peak_pending=19` (`3.73 MB` live / `17.41 MB` cap), `peak_free=22`, `p2f_diff=1,300/1,724 (75.4%)`, `df_hits=239`.
  - `c1_w16`: `waits=854`, `notify_all=1,439` (+`263`), `peak_pending=15` (`3.77 MB` live / `13.80 MB` cap), `peak_free=20`, `p2f_diff=1,315/1,724 (76.3%)`, `df_hits=267`.
- `OutQ16` occupancy (928 Open blocks, 79,784 active byte queues): **64.4%** (`51,368/79,784`) fit in one chunk. Two-tier `1st 240/256 (512 B) + 1008/1024`: `296.0 KiB/blk` (`-49.4 KiB/blk = -46.9 MB/x4`, `16,112` extra refills), strictly dominating `1st 112/128`.

## Runnable Candidates, B5 Safety & Verification

All three patches live in `candidates/`, pass `git apply --check` on `29ce1ebc8`, compose cleanly together (`c1+c2+c3` and `a2+c1+c2+c3`), and build with **0 warnings**:

| Patch | Lines | Files | Build warnings | Exactness (x1 1W/4W, x4 10W) | Stress & malformed (21 cases, 1W & 10W) |
|---|---:|---|---|---|---|
| [`candidates/c1-direct-handoff.patch`](candidates/c1-direct-handoff.patch) | 152 | `src/placed/contiguous.rs` | 0 | exact | **21/21 PASS** |
| [`candidates/c2-tile-evict.patch`](candidates/c2-tile-evict.patch) | 97 | `src/open/out_tail_tour.rs`, `src/open/out_tail_tour/program.rs` | 0 | exact (`clflushopt` no-op on VM) | **21/21 PASS** |
| [`candidates/c3-two-tier-outq.patch`](candidates/c3-two-tier-outq.patch) | 348 | `src/open/outq.rs`, `src/runs/ranks.rs`, `src/open.rs` | 0 | exact | **21/21 PASS** |

Stress suite (`gen_stress.py`, `bin/stress_check.rs`, [`results/stress_base_10w.txt`](results/stress_base_10w.txt)) verified exact `(len, fnv, fb)` on valid cases (`empty`, `1 B`, `4 B`, `3 MB` single-block RLE1 >900 KB, multi-run, `2 MB` random, `3 MB` records, `pattern` l1/l9, `8 MB` mixed concat, RLE boundary, `128 KiB` tile edge, 32× tiny concat, uniform mod) and exact `Error { kind, block, bit }` on malformed cases (`Empty`, `BadBlockMagic`, `Truncated`, `StreamCrc`, `TrailingData`, `NotBz2`).

### B5 Audit & Distinction from Stopped `K2_tile_nt_stream` (`dead-ends.tsv:255`)

- **`program.rs` stays `#![forbid(unsafe_code)]`.** The single `unsafe` block is `core::arch::asm!("clflushopt [{p}]", p = in(reg) addr, options(nostack, preserves_flags))` in `src/open/out_tail_tour.rs`.
- **Bounds:** `start = (base + 63) & !63`, `end = (base + tile.len()) & !63`. Every flushed line satisfies `base <= addr` and `addr + 64 <= end <= base + tile.len()`. Partial boundary lines shared with the next tile or block are **never** evicted.
- **Ordering:** `asm!` omits `nomem`/`readonly` so it stays strictly ordered after `crc::update_with`; zero per-line `sfence` so writebacks pipeline asynchronously.
- **Gating:** runtime `CPUID.(EAX=07H, ECX=0):EBX.CLFLUSHOPT[bit 23]` (cached in `AtomicU8`), compiled out under `miri` and non-`x86_64`.
- **Verified emitted loop (`objdump -d`, `<Program>::emit`):**
  ```asm
  aa790: 66 0f ae 38   clflushopt (%rax)
  aa794: 48 83 c0 40   add    $0x40,%rax
  aa798: 48 39 d8      cmp    %rbx,%rax
  aa79b: 72 f3         jb     aa790
  ```
- **Distinct from `K2_tile_nt_stream` (STOP, `dead-ends.tsv:255`):** `K2` copied into an extra 64 KiB buffer and issued AVX2 NT stores + `sfence` onto unmapped fresh pages (`#PF + WC stall + extra tile copy`). `C2` performs **zero extra copy**, **zero `sfence`**, **keeps L1-hot CRC**, and only flushes already-faulted, already-CRC'd dead lines.

## Frozen Forecasts for Physical i9-10900K Qualification

Measured at `decode_parallel(data, 10)` fresh contiguous `wikidata-x4.bz2` (`838.8 MB`, baseline `125.77 ms` on `v0.5.38`, `inmem_lent(10)` `108.07 ms`). **Do NOT treat these as measured gains; i9 hardware qualification is mandatory.**

| Arm | `api_s` ratio [90% band] | Wall Δ (ms) | `STALLS_L3_MISS` (c-ms) | `uncore_imc` write/total | Notes / failure modes |
|---|---|---|---|---|---|
| **`C2` (`clflushopt`, 32 KiB)** | **`0.945 [0.905, 0.995]`** | **`-6.9 [-12.0, -0.6]`** | **`-40 to -80`** | **-0.4 to -1.2 GB** | Ceiling `-745.1 MB` scratch `DLmw` (`~80–100 c-ms` max from `pool-thread-counters` / `pool-contention-combined`), minus `~13.1M` `clflushopt` issue ops (`~1–3 ms`) + unmodeled writeback-queue pressure. `verify_s` (outside `api_s`) may pay `~0.5 ms` cold read on last `~20 MiB`. |
| **`C2` + `A2` (PR #4104)** | **`0.915 [0.875, 0.965]`** | **`-10.7 [-15.7, -4.4]`** | **`-50 to -90`** | **-0.5 to -1.4 GB** | `A2` alone saves `-50.9M Ir`, `-50.4M Dw`, `-67.9 MB DLmw`; with `C2`, `A2` saves an extra `-48.8 MB DLmw` and drops `ILmr -80.4%`. |
| **`C1` (`direct-handoff`)** | `0.996 [0.990, 1.002]` | `-0.5 [-1.3, +0.3]` | `~0` | `~0` | Sync cleanup only (`-52.3%` wakeups, `peak_free` `44 -> 34`); pair cleanly with `C2`/`A2` only if zero regression. |
| **`C3` (`tier2-outq`, alone)** | `1.004 [0.995, 1.015]` | `+0.5 [-0.6, +1.9]` | `~0` | `~0` | **DEFER.** `+16.1M Ir` outweighs `0` net `DLmw` saving at `2M_10w`. Re-evaluate *only* after `C2+A2` lands (where `OutQ16` is 35.5% of remaining `221.0 MB`). |

**Stop / keep criteria for i9 qualification:**
- **Keep `C2`** if paired `api_s` ratio `<= 0.97` on **both** `default` and `jcc32` builds across `wikidata-x4` AND `distinct-1200`, with zero `verify_s` / RSS / malformed-input regressions.
- **Stop `C2` (32 KiB)** if `api_s >= 0.99` or if writeback-queue stalls erase the `STALLS_L3_MISS` gain; check the `64 KiB` / `128 KiB` cadence arms in the same run before closing the `clflushopt` mechanism.

## Explicit Next Steps (i9-10900K Qualification Plan — NOT Dispatched Here)

1. **Paired i9 run (16 rounds, `default` + `jcc32`, `wikidata-x4.bz2` + `distinct-1200`, fresh `decode_parallel(10)`):**
   - Arms: `base` (`29ce1ebc8`), `C2_32k`, `C2_64k`, `C2_128k` (same `evict_dead_tile`, threshold `TILE * {1, 2, 4}`), `A2`, `A2 + C2_best`.
   - Also run **`C2_32k_skip_tail`** (omit final tile flush to eliminate the last-20 MiB cold read in `verify_s` if visible).
   - Counters per arm: `api_s`, `verify_s`, `cpu_s`, `sys_s`, `rss`, `STALLS_L3_MISS`, `MEM_LOAD_RETIRED.L3_MISS`, `LONGEST_LAT_CACHE.MISS`, `uncore_imc/data_reads,data_writes/`, `cycles`, `instructions`.
2. **Optional `window` sweep on i9 (`window = 40 vs 20 vs 16`, with `C1`):** test whether cutting peak pending cap from `34.33 MB` (`1.7x` L3) to `13.80 MB` (`0.69x` L3) reduces cross-block eviction once `C2` keeps each worker under `2 MiB`.
3. **Follow-up mechanism if `C2 + A2` confirms on i9:** re-open **`OutQ16` residency** (`35.5%` of remaining `221.0 MB` `DLmw`) and **`induced_out_scratch_flat` / `edges`** (`27.7%`), and combine with the fresh-output page-cost line (`17.4 ms` floor) to close the remaining gap toward `83.88 ms`.
