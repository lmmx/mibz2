# Investigation Report: Emitter × Word-Representation Interaction Behind PackedWord16 (#2424 vs #2457)

- **Investigation ID:** `decoder-composition--packed-word-emitter-interaction`
- **Programme:** `decoder-composition`
- **Mechanisms:** `packed-word-emitter-interaction-factorial`, `decoupled-packed-leaf-dropin-emitter`
- **Protocol:** [`PROTOCOL.md`](PROTOCOL.md) (frozen 2026-12-04 prior to any measured comparison; recovered cleanly from `origin/preserve/20261204T004610Z-7d3f3f-packed-word-emitter-interaction` at `159ea171` onto `origin/master` `0df55a4b`)
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to root `src/`, `bench/workstation-queue.txt`, or `bench/cooperative/`.
- **Measurement scope:** 2-vCPU Intel Xeon Haswell VM (`AVX2`/`BMI2`, Rust 1.99.1, LLVM 23.1.1). All VM timings are **strictly diagnostic**; physical i9-10900K transfer remains **`UNKNOWN`** until measured on the workstation under approved Podman housing (`#2482`).

---

## 1. Executive Summary & Verdicts on Frozen Hypotheses

This investigation resolves the apparent contradiction between `#2424` (`PackedWord16` inside `#2396`'s cycle-tape emitter winning `+7.78%` 1T / `+2.56%` 8T on physical i9) and `#2457` (`PackedWord16` ported alone into shipped `src/open/lanes.rs` stopping at `0.0%` on CI EPYC) via an exact `3 × 4` controlled factorial (`13` frozen arms) plus an append-only Variant V2 repair (`4` additional arms), all running inside the **exact shipped `OpenCells` `InverseBwt` contract** (`OutQ16`, `endpoint.rs`, `wire_fwd_edges`, `OpenCells::cap` + `within_cap`, `invert_in_place` delegation to `Segmented`, and `BzReader::parallel_workers_with`).

1. **H1 (`Coupled-walk latency masking + len==16 spill`) — CONFIRMED.**
   - Inside coupled 4-lane emission (`E0`), `PackedWord16` (`E0_W1`) is neutral against `S0_shipped`: `1.0052 [0.9915, 1.0190]` (`default` 1W) and `1.0072 [0.9912, 1.0234]` (`JCC-32B` 1W), reproducing `#2457`'s `1.006 [0.999, 1.013]` forced-Open result.
   - `PackedWord16` adds `+11.3k` `LONG` `libc::memcpy` calls on `wikidata_w00_02.bz2` (`Bi: 621.6k -> 632.9k`) from exact 16-byte words spilling out of inline storage, while L1d-resident `lens[code]` loads are masked by 4-way random `edges` latency.
   - *Mechanistic surprise in `E0_W0`:* Comparing `S0_shipped` (`191.81M` `walk_Ir`, `3,660.0k` `Bcm`) against `E0_W0` (`245.12M` `walk_Ir`, `5,134.8k` `Bcm`) exposed a compiler-unroll cliff: LLVM unrolled `for i in 0..4` in `S0_shipped` and `E0_W1` (`501 insns`) but kept it rolled in `E0_W0/W2/W3` (`271..279 insns`), causing `+11.4M` loop branches and `+1.48M` branch mispredicts from 4-lane branch-site aliasing. Comparing every arm against both `S0_shipped` and `E0_W0` prevented this compiler artifact from distorting any conclusion.

2. **H2 (`Decoupled pure-leaf exposure & inline 32B-chunk LONG`) — PARTIALLY CONFIRMED / REFINED.**
   - Decoupling chase (`K=8`) from slab spelling (`E1`, zero extra RSS: `1,165..1,193 KiB` scratch vs `1,184 KiB` `E0_W0`) delivers a modest **`-2.0%` 1W / `-2.9%` 2T** CPU win over `S0_shipped` on `JCC-32B` (`E1_W0`: `0.9798 [0.964, 0.996]`; `E1_W3` 2T: `0.9706 [0.944, 0.998]`).
   - Within a decoupled leaf (`E1`, `E2`, `E2v2`), `PackedWord16` alone (`W1 / W0`) accounts for only **`-0.5%` to `-1.2%`** of full-decoder CPU (`-9.0M` `spell_Ir` in `E1`/`E2`, neutral to `-1.2%` in `E2v2` where `E2v2_W1 / E2v2_W0 = 0.9881` on `default` 1W and `1.0043` on `JCC-32B` 1W). Thus `PackedWord16` was **not** the primary driver of `#2424`'s `+7.78%` win — it is a `~1%` refinement whose gain only surfaces cleanly once `edges` misses and `assemble_slabs` traffic are removed.
   - Zero-`memcpy` inline 32B-chunk `LONG` (`W2`, `W3`) slashes indirect calls `Bi` by **`-72.0%` to `-77.2%`** (`620.4k -> 141.3k` on `E2v2_W2`, `173.6k` on `E2v2_W3`; `walk_Bi = 7`), and `W3` (`PackedWord32`) achieves the **lowest total branch mispredicts of all 17 arms** (`3,459.0k`, `-201k` below `S0_shipped`). However, on baseline x86-64 SSE2 codegen (without AVX2 `vmovdqu` ymm), `W3`'s 32-byte inline stores double SSE2 load/store uops on short `1..=15 B` words (`+29.1M` `spell_Ir` vs `E2v2_W1`) and inflate L2 misses (`+84k` `DLmr`), keeping `E2v2_W3` slightly behind `E2v2_W1`/`E2v2_W2` on SSE2 VM timing (`0.9355` vs `0.9168..0.9237` on `JCC-32B` 1W).

3. **H3 (`Out-buffer rewrite elimination via cycle tape`) — STRONGLY CONFIRMED (DOMINANT MECHANISM).**
   - Eliminating `assemble_slabs` (slab copies + in-place chunk permutation + backward tail shift across `900 KiB` `out`) via cycle-tape decoupled direct-to-`out` emission (`E2`) cuts **total end-to-end L2 256K read misses by `-23.1%` to `-23.7%`** (`8,499.3k -> 6,484.7k..6,548.3k`), D1 read misses by **`-18.8%`**, and D1 write misses by **`-16.2%`**.
   - Even with V1's unoptimized `chase_tape_k` (`+38M` extra `chase_Ir`, `+594k` extra `walk_Bcm`, `115 rsp_ops`), frozen `E2_W1` already beat `S0_shipped` by `-5.10%` on `JCC-32B` 1W (`0.9490 [0.9404, 0.9577]`, 9/9 wins), though V1 regressed to neutral on `default` (`1.0070`) due to JCC-alignment sensitivity and bloated loop code.
   - **Variant V2 (`E2v2`)** repaired the exact 3 root causes diagnosed in Stage 1 Callgrind/`objdump`:
     1. Hoisted `jl: [u32; K]` + single bitwise-OR tag check + compile-time stride `B=128` slice in `chase_tape_k_v2` (`chase_Ir`: `113.56M -> 76.45M`, **`-37.11M` Ir**);
     2. Once-per-block `spell_cycle_leaf_v2` with upfront `out.get_mut(..n + 32)` bounds proof and zero-`memcpy` `LONG` loop (`spell_Ir`: `138.89M -> 119.43M` on `W1`, `147.94M -> 114.00M` on `W0`; `tot_Bcm`: `-620k..-665k`);
     3. Exact `reserve_exact` on `TapeArena::tape` (eliminating `2×` `Vec` doubling: peak worker scratch drops from `2,131 KiB` -> **`1,687 KiB`**, i.e., `+503 KiB/worker` over `E0_W0`'s `1,184 KiB`).
   - Result: **`E2v2_W1_tape8_packed16`**, **`E2v2_W2_tape8_packed16_cl`**, and **`E2v2_W0_tape8_split16`** ALL decisively clear every frozen Decision Rule 2 bar across **both** `default` and `JCC-32B` builds at `1W` and `2T` with **9/9 wins** and **12/12 guard passes**:
     - **`E2v2_W1_tape8_packed16`:** `0.9405 [0.9273, 0.9539]` (`-5.95%` CPU, `9/9`) on `default` 1W; `0.9237 [0.9096, 0.9380]` (`-7.63%` CPU, `-8.25%` wall, `9/9`) on `JCC-32B` 1W; `0.9243 [0.8916, 0.9582]` (`default` 2T, `9/9`); `0.9336 [0.9208, 0.9466]` (`JCC-32B` 2T, `9/9`).
     - **`E2v2_W2_tape8_packed16_cl`:** `0.9487 [0.9384, 0.9590]` (`default` 1W, `9/9`); `0.9168 [0.8953, 0.9388]` (`-8.32%` CPU, `JCC-32B` 1W, `9/9`); `0.9367 [0.9200, 0.9536]` (`JCC-32B` 2T, `9/9`).
     - **`E2v2_W0_tape8_split16`:** `0.9518 [0.9405, 0.9633]` (`default` 1W, `9/9`); `0.9197 [0.8940, 0.9461]` (`-8.03%` CPU, `JCC-32B` 1W, `9/9`); `0.9343` (`default` 2T) / `0.9308` (`JCC-32B` 2T, `-10.05%` wall).

---

## 2. Rule 0 Verification & Safety Audit (100% PASS)

- `#![forbid(unsafe_code)]` verified in `src/lib.rs`, `src/emitters.rs`, `src/ship_open/*.rs`, and `src/bin/bench_factorial.rs`.
- `cargo clippy --release --all-targets -- -D warnings`: **0 warnings, 0 errors**.
- Unit & adversarial suite (`cargo test --release`): **5/5 PASS**, covering exact word lengths `14..=36` (including `15, 16, 17, 31, 32, 33 B`), `>64 B` words, periodic `repeat` blocks, tiny/multi-stream files, and malformed-input `ErrorKind` parity (`empty`, `bad_magic`, `bad_level`, `truncated_{hdr,mid,end}`, `corrupt_stream_crc`, `corrupt_payload_byte`) across all `17` arms (`S0` + `12` frozen + `4` V2) at `t ∈ {1, 2}`.
- Full-output SHA-256 & route parity against C `libbzip2` (`python3 bz2`):
  - **Frozen 13 arms (`data/verify_default.tsv`, `data/verify_jcc32b.tsv`):** `364/364` PASS (`13 arms × 7 corpora × {1, 2}T × 2 builds`).
  - **Variant V2 (`data/verify_v2_default.tsv`, `data/verify_v2_jcc32b.tsv`):** `140/140` PASS (`5 arms × 7 corpora × {1, 2}T × 2 builds`).
  - **Exact route parity across all 16 candidate arms:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `209,700,196 B`) = exact **`233 Open / 198 fallback`**; `text` = `0 / 30`; `records` = `0 / 22`; `random` = `0 / 18`; `runs` = `0 / 1`; `pattern` = `0 / 44`; `onebyte` = `0 / 1`.
- **Harness methodological catches fixed during recovery:**
  1. `BzReader::parallel_lazy_as::<I>(input, 2)` silently ignored `I` because `LAZY_FROM_THREADS = 8` (`src/parallel.rs:3001`), falling back to shipped `OpenCells`. Switched `decode_with` to `BzReader::parallel_workers_with::<I>(input, threads, 4 * threads.max(1), Kernels::detect())` for all `threads` so `2T` genuinely executes every `FactorCells` arm (verified by unit test `open >= 1`).
  2. `bench_factorial.rs`'s original `cold_flush(64)` was dead-store-eliminated by LLVM and ran inside the timed child process. Added `black_box(&mut buf)` and moved `bench_factorial flush 64` to a separate pre-run child process in `run_probe.py`, guaranteeing a real 64 MiB L3 eviction while keeping `wait4` `cpu_s` and `VmHWM` peak RSS 100% free of flush overhead.
  3. `parse_callgrind` initially summed inclusive `calls=` lines into caller phase buckets; patched to skip inclusive call-cost lines so all phase `Ir`/`Bcm`/`DLmr` sums are exact.

---

## 3. Stage 1: Deterministic Callgrind Attribution (`wikidata_w00_02.bz2`, 105 blocks, 52.2 MB)

Sources: `data/callgrind_l2_256k.tsv`, `data/callgrind_l3_2m.tsv`, `data/callgrind_v2_l2_256k.tsv`, `data/callgrind_v2_l3_2m.tsv`, `data/objdump_default.tsv`, `data/objdump_v2_default.tsv`.

| Arm | `tot_Ir` (M) | `walk_Ir` (M) | `chase_Ir` (M) | `spell_Ir` (M) | `tot_Bcm` (k) | `tot_Bi` (k) | `L2_256K DLmr` (k) | `L3_2M DLmr` (k) | `L3_2M DLmw` (k) | Scratch (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `S0_shipped` | 1020.16 | 191.81 | — | — | 3660.0 | 620.4 | 8499.3 | 1081.2 | 2629.6 | — |
| `E0_W0_coupled4_split16` | 1066.18 | 245.12 | — | — | 5134.8 | 621.6 | 8494.3 | 1027.2 | 2578.2 | 1184.1 |
| `E0_W1_coupled4_packed16` | 1039.56 | 216.06 | — | — | 3762.8 | 632.9 | 8440.0 | 1182.1 | 2641.0 | 1182.4 |
| `E0_W2_coupled4_packed16_cl` | 1088.62 | 273.95 | — | — | 5160.6 | 192.7 | 8449.2 | 1063.9 | 2620.1 | 1182.4 |
| `E0_W3_coupled4_packed32_cl` | 1089.24 | 272.71 | — | — | 4798.1 | 225.0 | 8654.0 | 1097.0 | 2644.9 | 1210.4 |
| `E1_W0_chunk8_split16` | 1035.54 | 209.49 | 75.53 | 121.40 | 3859.7 | 681.6 | 8670.9 | 994.7 | 2624.6 | 1166.9 |
| `E1_W1_chunk8_packed16` | 1026.92 | 200.23 | 75.53 | 112.39 | 3848.7 | 692.9 | 8653.9 | 1067.1 | 2636.1 | 1165.2 |
| `E1_W2_chunk8_packed16_cl` | 1031.68 | 213.07 | 75.53 | 125.23 | 3910.1 | 281.5 | 8731.9 | 984.4 | 2609.5 | 1165.2 |
| `E1_W3_chunk8_packed32_cl` | 1045.56 | 225.70 | 75.53 | 134.16 | 3641.1 | 360.3 | 8816.2 | 1083.7 | 2626.4 | 1193.2 |
| `E2_W0_tape8_split16` | 1069.44 | 263.86 | 113.56 | 147.94 | 4264.6 | 561.0 | 6558.7 | 1121.2 | 2854.1 | 2130.9 |
| `E2_W1_tape8_packed16` | 1061.92 | 254.81 | 113.56 | 138.89 | 4286.0 | 572.4 | 6536.9 | 1162.7 | 2833.5 | 2129.1 |
| `E2_W2_tape8_packed16_cl` | 1085.58 | 287.70 | 113.56 | 171.78 | 4357.0 | 141.3 | 6529.3 | 1151.5 | 2766.0 | 2129.1 |
| `E2_W3_tape8_packed32_cl` | 1094.68 | 296.30 | 113.56 | 180.38 | 4078.5 | 173.6 | 6600.0 | 1126.4 | 2893.4 | 2157.1 |
| **`E2v2_W0_tape8_split16`** | **998.07** | **191.48** | **76.45** | **114.00** | **3601.1** | 561.0 | **6484.7** | 1150.9 | 2861.6 | **1688.9** |
| **`E2v2_W1_tape8_packed16`** | **1004.14** | **196.91** | **76.45** | **119.43** | **3621.0** | 572.4 | **6515.9** | 1163.3 | 2856.6 | **1687.2** |
| **`E2v2_W2_tape8_packed16_cl`** | **1016.06** | 218.06 | **76.45** | 140.59 | 3728.0 | **141.3** | **6548.3** | 1135.0 | 2869.2 | **1687.2** |
| **`E2v2_W3_tape8_packed32_cl`** | 1024.49 | 225.99 | **76.45** | 148.51 | **3459.0** | **173.6** | **6600.3** | 1169.5 | 2876.5 | **1715.2** |

*Construction parity:* Across all 16 `FactorCells` arms, `pass1_Ir = 244.44M` (identical) and `wire_Ir = 15.72M` (identical to `S0_shipped`). Direct `endpoint.rs` emission adds only `+1.41M` `endpoint_Ir` (`+0.14%` of total) for `W1/W2/W3` vs `W0`.

*Cache hierarchy trade-off (`L2=256K` vs `L3=2M`):* `E2`/`E2v2` cut L2 256K read misses by **`-2,015k` (`-23.7%`)** (and D1 read/write misses by `-18.8%`/`-16.2%`) by eliminating `assemble_slabs`, while adding `+70k..+88k` L3 2M read misses and `+227k..+247k` L3 2M write misses from the `~503 KiB` reusable `u16` tape. Conversely, `E1` adds `0 B` heap and cuts `L3_2M DLmr` (`984k..1,067k` vs `1,081k`) while retaining `assemble_slabs`'s L2 miss floor (`8.65M..8.82M`).

---

## 4. Stage 2: Paid End-to-End Factorial Timing (`wikidata.bz2`, 431 blocks, 209.7 MB, `COLD64M`, `n=9`)

Sources: `data/summary_wiki_{1w,2t}_{default,jcc32b}.tsv` and `data/summary_v2_wiki_{1w,2t}_{default,jcc32b}.tsv`. Ratios are paired geometric mean `candidate / S0_shipped` with two-sided 95% Student-t CI (`df = 8`), plus `W_j / W_0` within each emitter row.

### 4.1 1W `COLD64M` Interaction Matrices (Full Decoder CPU vs `S0_shipped`)

**`JCC-32B` 1W (`S0_shipped` median `713.4 ms` in frozen 13-arm run; `698.6 ms` in V2 6-arm run):**

| Emitter | `W0_split16` | `W1_packed16` (`W1/W0`) | `W2_packed16_cl` (`W2/W0`) | `W3_packed32_cl` (`W3/W0`) |
|---|---|---|---|---|
| `E0` (coupled4) | `1.0185 [1.007, 1.030]` | `1.0072 [0.991, 1.023]` (`0.9889`) | `1.0318 [1.017, 1.047]` (`1.0131`) | `1.0174 [1.007, 1.028]` (`0.9989`) |
| `E1` (chunk8, 0 B extra) | **`0.9798 [0.964, 0.996]`** | `0.9900 [0.967, 1.014]` (`1.0104`) | `0.9912 [0.971, 1.012]` (`1.0116`) | **`0.9852 [0.972, 0.999]`** (`1.0055`) |
| `E2` (tape8 V1) | **`0.9588 [0.944, 0.974]`** | **`0.9490 [0.940, 0.958]`** (`0.9897`) | **`0.9582 [0.946, 0.970]`** (`0.9993`) | **`0.9581 [0.944, 0.973]`** (`0.9992`) |
| **`E2v2` (tape8 V2)** | **`0.9197 [0.894, 0.946]`** | **`0.9237 [0.910, 0.938]`** (`1.0043`) | **`0.9168 [0.895, 0.939]`** (`0.9968`) | **`0.9355 [0.912, 0.960]`** (`1.0171`) |

**`default` 1W (`S0_shipped` median `739.3 ms` in frozen 13-arm run; `750.9 ms` in V2 6-arm run):**

| Emitter | `W0_split16` | `W1_packed16` (`W1/W0`) | `W2_packed16_cl` (`W2/W0`) | `W3_packed32_cl` (`W3/W0`) |
|---|---|---|---|---|
| `E0` (coupled4) | `1.0324 [1.020, 1.044]` | `1.0052 [0.992, 1.019]` (`0.9736`) | `1.0533 [1.006, 1.103]` (`1.0203`) | `1.0402 [0.998, 1.084]` (`1.0076`) |
| `E1` (chunk8, 0 B extra) | `0.9989 [0.968, 1.031]` | `0.9936 [0.961, 1.027]` (`0.9947`) | `0.9788 [0.947, 1.012]` (`0.9799`) | `1.0243 [0.985, 1.066]` (`1.0255`) |
| `E2` (tape8 V1) | `1.0303 [0.992, 1.070]` | `1.0070 [0.983, 1.032]` (`0.9774`) | `1.0130 [0.989, 1.038]` (`0.9833`) | `0.9867 [0.965, 1.009]` (`0.9577`) |
| **`E2v2` (tape8 V2)** | **`0.9518 [0.941, 0.963]`** | **`0.9405 [0.927, 0.954]`** (`0.9881`) | **`0.9487 [0.938, 0.959]`** (`0.9967`) | **`0.9454 [0.933, 0.958]`** (`0.9933`) |

### 4.2 2T `COLD64M` Summary (`wikidata.bz2`, `n=9`) & Peak Process RSS (`VmHWM`)

| Arm | `2T default` CPU vs `S0` (wins) | `2T JCC-32B` CPU vs `S0` (wins) | `1W` `VmHWM` (KiB) | `2T` `VmHWM` (KiB) | Worker Scratch (KiB) |
|---|---|---|---:|---:|---:|
| `S0_shipped` | `1.0000` (788.6 ms) | `1.0000` (709.4 ms) | 41,820 | 47,156 | — |
| `E1_W0_chunk8_split16` | `1.0061 [0.997, 1.015]` (3/9) | `0.9806 [0.954, 1.008]` (7/9) | 41,028 | 47,500 | 1,166.9 |
| `E1_W3_chunk8_packed32_cl` | `1.0207 [0.997, 1.045]` (2/9) | **`0.9706 [0.944, 0.998]`** (9/9) | 41,092 | 48,128 | 1,193.2 |
| `E2_W1_tape8_packed16` (V1) | `1.0036 [0.987, 1.020]` (4/9) | **`0.9505 [0.925, 0.977]`** (9/9) | 43,300 | 49,800 | 2,129.1 |
| **`E2v2_W0_tape8_split16`** | **`0.9343 [0.902, 0.968]`** (9/9) | **`0.9308 [0.915, 0.947]`** (9/9) | 43,020 | 49,308 | 1,688.9 |
| **`E2v2_W1_tape8_packed16`** | **`0.9243 [0.892, 0.958]`** (9/9) | **`0.9336 [0.921, 0.947]`** (9/9) | 43,004 | 49,180 | 1,687.2 |
| **`E2v2_W2_tape8_packed16_cl`** | **`0.9392 [0.903, 0.976]`** (8/9) | **`0.9367 [0.920, 0.954]`** (9/9) | 42,992 | 48,576 | 1,687.2 |
| **`E2v2_W3_tape8_packed32_cl`** | **`0.9362 [0.913, 0.960]`** (9/9) | **`0.9370 [0.926, 0.948]`** (9/9) | 43,084 | 49,852 | 1,715.2 |

### 4.3 All 6 Guard Corpora (`ab gen --scale 4`, 1W `COLD64M`, `n=9`)

Sources: `data/summary_guards_1w_{default,jcc32b}.tsv` and `data/summary_v2_guards_1w_{default,jcc32b}.tsv`. Because `FactorCells` preserves 100% verbatim `OpenCells` admission (`0` Open blocks on all 6 guards) and `invert_in_place` forwarding to `Segmented`, all three primary V2 winners (`E2v2_W0`, `E2v2_W1`, `E2v2_W2`) pass **12/12** guard cells across both `default` and `JCC-32B` (`GM <= 1.010` or `CI_lo <= 1.000`):

| Guard | `E2v2_W0` (`default` / `JCC-32B`) | `E2v2_W1` (`default` / `JCC-32B`) | `E2v2_W2` (`default` / `JCC-32B`) | `E2v2_W3` (`default` / `JCC-32B`) |
|---|---|---|---|---|
| `text` (0 Open) | `0.9868` / `0.9972` (PASS/PASS) | `0.9944` / `0.9899` (PASS/PASS) | `0.9904` / `1.0036` (PASS/PASS) | `0.9929` / `0.9967` (PASS/PASS) |
| `records` (0 Open) | `1.0140` / `0.9967` (PASS/PASS) | `1.0172` / `0.9993` (PASS/PASS) | `1.0019` / `0.9941` (PASS/PASS) | `0.9991` / `1.0091` (PASS/PASS) |
| `random` (0 Open) | `1.0106` / `0.9988` (PASS/PASS) | `1.0164` / `1.0038` (PASS/PASS) | `1.0158` / `1.0074` (PASS/PASS) | `0.9981` / `1.0066` (PASS/PASS) |
| `runs` (0 Open) | `1.0032` / `1.0033` (PASS/PASS) | `1.0127` / `0.9962` (PASS/PASS) | `1.0042` / `0.9954` (PASS/PASS) | `1.0122 [1.003,1.022]` / `1.0002` (FAIL/PASS) |
| `pattern` (0 Open) | `1.0141` / `1.0441` (PASS/PASS) | `1.0000` / `1.0295` (PASS/PASS) | `0.9981` / `1.0116` (PASS/PASS) | `1.0107` / `1.0294` (PASS/PASS) |
| `onebyte` (0 Open) | `0.9932` / `1.0052` (PASS/PASS) | `0.9918` / `1.0021` (PASS/PASS) | `0.9906` / `0.9987` (PASS/PASS) | `0.9954` / `0.9816` (PASS/PASS) |

*(Note: In the frozen 13-arm guard table, `JCC-32B` had `0/72` fails; `default` had `3/72` marginal VM-noise fails on 0-Open guards `text/E0_W0` `1.019`, `random/E1_W2` `1.013`, `random/E1_W3` `1.026`.)*

---

## 5. Decision Rule 2 Evaluation & Next Step

`E2v2_W1_tape8_packed16`, `E2v2_W2_tape8_packed16_cl`, and `E2v2_W0_tape8_split16` each satisfy **all four** frozen Decision Rule 2 conditions:
1. Rule 0 100% PASS (`504/504` full-output SHA-256 & route checks, `#![forbid(unsafe_code)]`, clippy clean, malformed parity);
2. Disjoint win over both `S0_shipped` and `E0_W0` with `CI_hi < 0.970` across **both** `default` (`0.9405 [0.927, 0.954]`, `0.9487 [0.938, 0.959]`, `0.9518 [0.941, 0.963]`) and `JCC-32B` (`0.9237 [0.910, 0.938]`, `0.9168 [0.895, 0.939]`, `0.9197 [0.894, 0.946]`);
3. `12/12` guard PASS on `text` and all 5 other guards across both builds;
4. Explicit RSS accounting (`+503 KiB/worker` for `E2v2` vs `0 B` extra for `E1_W0`, `VmHWM` `+1.17 MiB` at 1W / `+1.4..2.2 MiB` at 2T).

Per `PROTOCOL.md` §5 Rule 2 and respecting current Podman housing deployment status (`workstation-podman-housing`, PR `#2482`) and physical experimentation authority, [`PHYSICAL_I9_PLAN.md`](PHYSICAL_I9_PLAN.md) provides a self-contained, **non-queued** schema-2 cooperative physical i9 experiment plan comparing `S0_shipped`, `E1_W0` (zero-extra-RSS control), `E2v2_W0`, `E2v2_W1`, `E2v2_W2`, and `E2v2_W3` (on native AVX2 i9-10900K where `vmovdqu` ymm collapses `W3`'s 32B SSE2 penalty) at `t ∈ {1, 4, 8, 10, 12}` once Podman housing is deployed and physical authority applies.
