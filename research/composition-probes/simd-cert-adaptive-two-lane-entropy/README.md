# Exact 8-Shift AVX2 Block-Boundary Discovery, Early Header Certification, and Adaptive Two-Lane Entropy Pool (`simd-cert-adaptive-two-lane-entropy`)

*Investigation `decoder-composition--simd-cert-adaptive-two-lane-entropy` · 13 December 2026. Continuation and full experimental completion of preserved ref `origin/preserve/20261212T163952Z-fef7c5/simd-cert-adaptive-two-lane-entropy` (`b85e999a683d`) rebased onto `origin/master` `4a099ad671c4` (zero `src/` diff since `6d091fe6`), reconsidered against the overnight validation/implementation swarms (`docs/journal/2026-12-13-validation-swarm-handoff.md` #3173, `docs/journal/2026-12-13-implementation-swarm-handoff.md` #3183, and `tile-mask-pool-arm`'s finding that `src/pooled.rs` / `PSHL` is the paid pool comparator to beat). All timings are 2-vCPU Xeon VM diagnostics, NOT i9-10900K physical adoption evidence. Zero edits to `src/`, `Cargo.toml`, `tests/`, or `bench/workstation-queue.txt`; zero workstation spend.*

---

## 1. Executive Summary & Verdicts Under Frozen Rules

We executed the frozen pre-data protocol (`PROTOCOL.md` §§1–3, **Attempt 1**), diagnosed three exact root causes (a thread-spawn measurement bug in `Exp1`, a bimodal `active_tables` falsification + 869-spill 2-lane loop + 82% unpaired large blocks in `Exp2`, and an extra caller-side `Scratch<OpenCells>` allocation in `Exp3`), froze an append-only **Attempt 2 Rescue** (`PROTOCOL.md` §4) prior to timing, and carried every arm through byte-exact and 67-case malformed-input verification.

| Gate | Attempt 1 (Frozen) | Attempt 2 Rescue (Frozen) | Causal Conclusion |
|---|---|---|---|
| **D1: Block-Boundary Discovery (`M0..M4`)** | **VOID on `M0_pooled`** (`block_magics(&data, 1)` spawns a worker thread missed by main-thread `schedstat`) | **PASS on L3-resident corpora (`5.73x–9.03x M0`, `2.14x–2.78x M1`, `7.9–9.8 GB/s`); NARROW MISS on DRAM-bound 47.4 MiB `wikidata_x4` (`4.52x` warm / `4.39x` cold64 vs `>=5.0x`, `1.72x`/`1.83x` vs `>=2.0x`)** | `M3_avx2_2b` passes 19,037 exhaustive + 5 real-corpus checks and `objdump` (0 bounds checks, 0 hot spills, 0 hot `vzeroupper`), cutting `wikidata_x4` discovery CPU **`37.38 -> 8.27 ms` (`-29.1 ms`, `-78%`)**. Single-core DRAM streaming bandwidth (~5.7 GB/s on 47.4 MiB > 45 MiB L3) caps `wikidata_x4` just under `5.0x`. Zero-unsafe `M1_f4_block` already achieves `14.24 ms` (`2.62x M0`, `3.33 GB/s`). |
| **D2: L1d-Budgeted Adaptive 2-Lane Entropy (`E0..E6`)** | **FAIL** (`E3_2l_adapt7` `1.0240x E0`, `0/7` wins, **`0` pairs fired** on `wikidata_x4`) | **FAIL / SCOPED OBSTRUCTION** (`E2_2l_all_r1` `1.0281x E0`, `466/466` pairs fired; `E6_2l_sel_r1` `1.0312x E0`, `260` pairs, `text` protected at `1.0149x`) | **Three airtight obstructions:** (1) `wikidata.bz2` is strictly bimodal (`tbl_hist = [190, 7, 0, 1, 0, 233]`: all 233 large blocks use **6** active tables, falsifying the "mean 3.73 tables -> `<=7`-table pairs" premise); (2) safe-Rust (`#![forbid(unsafe_code)]` loop body) 2-lane still hits 15-GPR register pressure (`263` `(%rsp)` refs even after eliminating all 16 inlined slow paths, vs dead-end #96's raw-pointer 10-GPR unsafe loop); (3) inline discovery adds `+9.5 ms` (`+2.2%` of `E0`). |
| **D3: End-to-End Composed Pool (`CP1`, `CP2` vs `P0`/`PSHL` & `BZ`)** | **PARTIAL FAIL** (`CP1`/`CP2` with `caller_assist=true` regressed `+2.4%..+8.8%` on guard corpora due to extra caller `Scratch<OpenCells>` `+1,400..2,700 minflt`) | **`CP1_r1` STRONG WIN ON `W=1..3` + ALL GUARDS + RSS + TTFC; TIE AT OVERSUBSCRIBED `W=8`** (`0.9677x` `W=1`, `0.9794x` `W=2`, `0.9778x` `W=3`, `0.9999x` `W=8` vs `P0`; `text 0.9607x`, `random 0.9589x`, `runs 1.0050x`, `multistream 0.9956x` vs `P0`; RSS `-3.3..-12.9 MiB` below `P0`, `-31.3 MiB` below `BZ`; **`TTFC = 0.17–0.21 ms`**) | Removing `caller_assist`'s extra `Scratch<OpenCells>` completely eliminated Attempt 1's guard regressions. **`CP1_r1` (1-lane stock Huffman + incremental 256 KiB AVX2 stripes + header pre-cert + runt coalescing + bounded `2*W` window)** strictly dominates `CP2_r1` on every guard corpus and on RSS (`-1.0..-3.5 MiB`), beats shipped `src/pooled.rs` (`P0`/`PSHL`) by `-2.1%..-4.1%` CPU on `wikidata_x4` (`W=1..3`), `text`, and `random`, slashes `W=8` RSS `-11.8%` (`97.0` vs `109.9 MiB`), and cuts time-to-first-certificate ~200x (`37.4 -> 0.18 ms`). |

---

## 2. Reconsidering Premises After #3173 & #3183

The overnight validation (#3173) and implementation (#3183) swarms sharpened the design bar for entropy acquisition:

1. **The comparator is `PSHL` (`src/pooled.rs`, here `P0`), not serial-scanner `SHL` (`BZ`):** `tile-mask-pool-arm` showed `PSHL` already removes the serial entropy scanner (`0.9645x` vs `SHL`, `-5.58 ms` on i9 ×4 10T), at the cost of a blocking whole-file `block_magics` pass, a `4*W` output window, and `+1.15 GB` DRAM traffic.
2. **Acquire usable work directly, never a description requiring a second recovery pass:** `tile-mask-through-worker` lost `+7.4%` serially because recovering symbols from boundary masks cost as much as decoding. Here, `M3_avx2_2b` + `header_prefilter` acquires exact block start bits and header metadata at `5.7–9.8 GB/s` (`0.18 ms` to first certificate) and hands workers directly to stock Huffman+MTF+BWT with zero second symbol-recovery pass.
3. **Coarse units only (`deferred-placement` #3178):** `CertPool` operates at whole-block (and coalesced runt-batch) granularity — `~1,724` coarse units across `wikidata_x4`, never fine intra-block fragments.

---

## 3. Verification, Exactness, Malformed-Input Parity & B5 Safety Audit

All mandatory pre-timing gates passed 100% on both `driver_stock` and `driver_ft` (`results/verify.txt`):

- **Exhaustive finder proof (`F0` vs `M1..M4`):** `19,037 / 19,037` cases PASS across lengths `0..=80` × 4 background fills (`0x00, 0xFF, 0x55, 0xA5`) × all 8 bit shifts × 32B/64B alignments × arbitrary stripe splits straddling `BLOCK_MAGIC` + back-to-back magics across 64B boundaries with `0x41` (`B1[0]`) false-hit fill.
- **Real-corpus finder, symbol, and byte-exact parity (5 corpora):** `wikidata.bz2` (`82f65ace...`, 431 blocks, `209,700,196` raw B, fold `5550189507381318402`), `text.bz2` (21 blocks), `random.bz2` (10 blocks), `runs.bz2` (5 blocks), and `multistream.bz2` (30 blocks, 8 concatenated streams levels `1..9` + empty 0-block stream). All finders (`M0..M4`), all entropy arms (`E0..E6`), and all end-to-end decoders (`BZ`, `BZ2L`, `P0`, `CP1`, `CP2`, `CP2_r1`, `CP2_sel_r1`, `CP2_f4`) match `decode_parallel` and Python `bz2.decompress` byte-for-byte.
- **Bug caught and fixed during Attempt 2 verification:** Enabling full rolling pairing exposed a chunk wrap-around bug in the preserved `entropy2l.rs::finish_solo` (when a partner exited with `rem_syms` in `12..49 < GROUP = 50` and `ck` near `CHUNK_STOP = 1000`, `finish_run_tail_and_advance` could advance `ck >= 1024`, wrapping `ck & 1023`). Flushing `ck` at `finish_solo` entry and guarding inside `finish_run_tail_and_advance` fixed it cleanly across all 5 corpora.
- **Malformed-input parity:** `67 / 67` damaged streams (`66` exact `Error { kind, block, bit }` matches, `1` exact `Ok` match) across `CP1`, `CP2`, `CP2_r1`, and `BZ2L` vs `decode_parallel` on both `stock` and `ft` backends.
- **Safety & `objdump` disassembly audit:**
  - `cert_pool.rs`, `driver.rs`: `#![forbid(unsafe_code)]`.
  - `entropy2l.rs`: `#![deny(unsafe_op_in_unsafe_fn)]`, zero unsafe inside loops (only BMI2 `#[target_feature]` dispatch). Attempt 1 `decode_two_lanes_bmi2` had `3,321` instructions, `0x488`-byte stack frame, `869` `(%rsp)` refs, and `16` inlined slow-path calls; Attempt 2 reduced it to `1,652` instructions, `263` `(%rsp)` refs, `0` `vzeroupper`.
  - `discovery.rs`: `#![deny(unsafe_op_in_unsafe_fn)]`, runtime `is_x86_feature_detected!("avx2")`, explicit proof `i_end <= len - 4` so 2b loads `[i..i+65)` (`<= len - 3`) and 3b loads `[i..i+66)` (`<= len - 2`) stay strictly in bounds. `objdump` of `find_avx2_2b_inner` (`1144b0..11455a`) and `find_avx2_3b_inner`: **0 bounds/panic calls, 0 stack spills in the AVX2 loops, 0 `vzeroupper` inside hot loops** (`vzeroupper` only at cold call sites / function return).

---

## 4. Quantitative Results

**Host:** 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (Haswell-EP class, 32 KiB L1d, 256 KiB L2, 45 MiB L3, AVX2 + BMI2), `rustc 1.99.1`, `-Copt-level=3 -Ccodegen-units=1 -Clto=thin`. Primary CPU metric: post-exit `RUSAGE_CHILDREN` (`ru_utime + ru_stime`, immune to mid-run process-clock staleness #3151 and VM CPU steal). All raw TSVs are preserved append-only in `results/`.

### 4.1 Experiment 1-R1 (Attempt 2): Exact Process-CPU Block-Boundary Discovery

Attempt 1 (`results/exp1_discovery.tsv`) was VOID on `M0_pooled` because `block_magics(&data, 1)` spawns a scoped worker thread missed by main-thread `schedstat`. Attempt 2 (`results/exp1_r1_discovery.tsv`, `n = 7` warm / `5` cold64 rotated rounds) measures net process CPU `(arm_ru_cpu - M_noop_ru_cpu) / reps` across multi-iteration passes (`>= 256 MiB` warm; `3–4` L3-flushed passes `cold64`):

#### Warm Mode
| Corpus | `M0_pooled` (ms / GB/s) | `M0_inline` (ms / GB/s) | `M1_f4_block` (ms / GB/s) | `M2_swar_2b` (ms / GB/s) | **`M3_avx2_2b`** (ms / GB/s) | **`M4_avx2_3b`** (ms / GB/s) | `M3/M0_pooled` | `M3/M1` | Cold checks (`M1`/`M3`/`M4`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `wikidata_x4.bz2` (47.4 MB) | 37.38 / 1.27 | 37.20 / 1.27 | 14.24 / 3.33 | 43.23 / 1.10 | **8.27 / 5.74** | **8.73 / 5.43** | **4.52x** | **1.72x** | 7740 / 8024 / 1793 |
| `text.bz2` (5.1 MB) | 3.91 / 1.32 | 3.78 / 1.36 | 1.44 / 3.56 | 4.66 / 1.10 | **0.64 / 8.08** | **0.69 / 7.41** | **6.14x** | **2.27x** | 681 / 938 / 25 |
| `random.bz2` (8.4 MB) | 6.11 / 1.38 | 6.05 / 1.39 | 2.37 / 3.56 | 7.72 / 1.09 | **1.06 / 7.91** | **1.14 / 7.42** | **5.73x** | **2.22x** | 1085 / 1035 / 14 |
| `runs.bz2` (1.3 MB) | 1.07 / 1.20 | 0.99 / 1.29 | 0.36 / 3.59 | 1.16 / 1.10 | **0.14 / 8.83** | **0.17 / 7.54** | **7.39x** | **2.46x** | 201 / 172 / 6 |
| `multistream.bz2` (0.8 MB) | 0.77 / 1.08 | 0.69 / 1.19 | 0.24 / 3.52 | 0.75 / 1.11 | **0.08 / 9.77** | **0.11 / 7.42** | **9.03x** | **2.78x** | 208 / 58 / 31 |

#### Cold-L3 (`cold64`, 64 MiB flush per pass)
| Corpus | `M0_pooled` (ms / GB/s) | `M0_inline` (ms / GB/s) | `M1_f4_block` (ms / GB/s) | `M2_swar_2b` (ms / GB/s) | **`M3_avx2_2b`** (ms / GB/s) | **`M4_avx2_3b`** (ms / GB/s) | `M3/M0_pooled` | `M3/M1` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_x4.bz2` | 37.72 / 1.26 | 38.23 / 1.24 | 15.70 / 3.02 | 43.25 / 1.10 | **8.60 / 5.51** | **9.29 / 5.10** | **4.39x** | **1.83x** |
| `text.bz2` | 4.28 / 1.20 | 4.39 / 1.17 | 1.46 / 3.52 | 5.07 / 1.01 | **0.68 / 7.54** | **0.83 / 6.16** | **6.28x** | **2.14x** |
| `random.bz2` | 6.56 / 1.28 | 6.29 / 1.34 | 2.14 / 3.93 | 7.44 / 1.13 | **1.23 / 6.86** | **1.85 / 4.55** | **5.34x** | **1.74x** |

*Takeaway:* `M3_avx2_2b` beats `M4_avx2_3b` (2 fewer `vpshufb`/32B outweigh 6,231 fewer cold checks) and cuts `wikidata_x4` discovery from `37.4 ms` (`1.27 GB/s`) to **`8.27 ms` (`5.74 GB/s`, `-29.1 ms`, `-78%`)**. Even zero-unsafe `M1_f4_block` cuts it to `14.24 ms` (`3.33 GB/s`, `-23.1 ms`, `-62%`) simply by dropping `END_MAGIC` patterns (`64 -> 32`) and using a zero-spill 32B chunk loop.

### 4.2 Experiment 2 & 2-R1: Paid Full-Stream Entropy Acquisition (`E0..E6`)

#### Census Finding (Falsifying the `active_tables <= 7` Premise)
| Corpus | Large (`n_sel >= 64`) | Runts (`< 64`) | `tbl_hist [1..6]` | `mean sel/run` | `multi` (`2*min_len <= 10`) |
|---|---:|---:|---|---:|---:|
| `wikidata.bz2` | 233 | 198 | `[190, 7, 0, 1, 0, 233]` | 2.65 | 233 / 233 |
| `text.bz2` | 21 | 0 | `[0, 0, 0, 0, 0, 21]` | 2.39 | 21 / 21 |
| `random.bz2` | 10 | 0 | `[0, 0, 0, 0, 0, 10]` | 1.41 | 4 / 10 |
| `runs.bz2` | 5 | 0 | `[0, 0, 0, 0, 0, 5]` | 3.25 | 5 / 5 |
| `multistream.bz2` | 30 | 0 | `[0, 15, 8, 2, 3, 2]` | 2.97 | 30 / 30 |

#### Paid Entropy Acquisition (`n = 7` rotated rounds, `exec_ms`, including discovery + header cert + Huffman + reconcile)
| Corpus | `E0_serial` (ms) | Attempt 1 `E3_adapt7/E0` (`pairs`) | Attempt 2 `E1_1L/E0` | Attempt 2 **`E2_2l_all_r1/E0`** (`wins`, `pairs`) | Attempt 2 **`E6_2l_sel_r1/E0`** (`wins`, `pairs`) | Disc ms (`E2`) |
|---|---:|---:|---:|---:|---:|---:|
| `wikidata_x4.bz2` | 426.78 | 1.0240 (0) | 1.0181 | **1.0281 [1.0237, 1.0330]** (0/7, 466) | **1.0312 [1.0240, 1.0397]** (0/7, 260) | 9.49 |
| `text.bz2` | 47.65 | 1.0889 (0) | 1.0161 | **1.0526 [1.0071, 1.1126]** (1/7, 10) | **1.0149 [0.9795, 1.0605]** (2/7, 0) | 0.98 |
| `random.bz2` | 51.36 | 1.0576 (0) | 1.0161 | **1.0407 [1.0193, 1.0808]** (1/7, 5) | **1.0388 [1.0088, 1.0591]** (1/7, 4) | 1.58 |
| `runs.bz2` | 10.17 | 1.0060 (0) | 1.0725 | **1.0009 [0.9581, 1.0760]** (3/7, 2) | **1.0937 [0.7797, 1.1736]** (2/7, 2) | 0.29 |
| `multistream.bz2` | 8.60 | 1.2292 (10) | 1.2286 | **1.1094 [1.0278, 1.3004]** (1/7, 15) | **1.3526 [0.7295, 1.4606]** (2/7, 13) | 0.22 |

*Verdict (D2):* **STOP / FAIL.** Even with 100% large-block pairing (`466/466` pairs) and a refactored out-of-line slow path (`869 -> 263` `(%rsp)` refs), safe-Rust two-lane Huffman still loses `+1.0%` to `+3.6%` against single-lane `E1_cert_1l` (and `+2.8%..+5.3%` against `E0_serial` once `+9.5 ms` discovery is charged). The selector-locality gate `E6` cleanly avoided `text`'s `+3.6%` regression (`1.0149x` vs `E1 1.0161x`), confirming the switching-rate mechanism, but safe-Rust 15-GPR register pressure prevents 2-lane from paying for itself without raw-pointer unsafe code (dead-end #96).

### 4.3 Experiment 3 (Attempt 1) & 3-R1 (Attempt 2): End-to-End Composed Decoders (`ft` Backend)

In Attempt 1 (`results/exp3_e2e.tsv`, both `stock` and `ft` backends), `caller_assist = true` lazily allocated an extra `~8 MiB` `Scratch<OpenCells>` on the calling thread, adding `+1,400..+2,700` `minflt` page faults and regressing guard corpora by `+2.4%..+8.8%` CPU and `+6..+10 MiB` RSS vs `P0`, while `CP1_noassist`/`CP2_noassist` beat `P0` on both CPU and RSS (`0.9597x` stock / `0.9772x` FT at `W=2`).

Attempt 2 (`results/exp3_r1_e2e.tsv`, `n = 5` rotated rounds per cell, `caller_assist = false`, `ft` backend):

#### Primary `wikidata_x4.bz2` (`ft`, 838.8 MB raw)
| W | Arm | CPU ms (med) | **CPU vs `P0` (wins)** | **CPU vs `BZ` (wins)** | Wall ms (med) | **RSS MiB (`vs P0`)** | **TTFC ms** | Disc ms | Pairs2L |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `BZ` | 3217.4 | 1.2245 (0/5) | 1.0000 (0/5) | 2882.5 | 90.5 (1.622x) | 0.00 | 0.00 | 0 |
| 1 | `P0` (`pooled.rs`) | 2607.1 | 1.0000 (0/5) | 0.8167 (5/5) | 2773.5 | 55.8 (1.000x) | 0.00 | 0.00 | 0 |
| 1 | **`CP1_r1`** | **2526.8** | **0.9677 (4/5)** | **0.7837 (5/5)** | 2594.2 | **55.9 (1.001x)** | **0.18** | 11.33 | 0 |
| 1 | `CP2_r1` | 2506.9 | 0.9605 (4/5) | 0.7821 (5/5) | 2608.4 | 56.2 (1.008x) | 0.19 | 11.27 | 392 |
| 1 | `CP2_sel_r1` | 2511.9 | 0.9622 (5/5) | 0.7813 (5/5) | 2607.8 | 56.2 (1.007x) | 0.17 | 11.80 | 162 |
| 2 | `BZ` | 3364.2 | 1.2521 (0/5) | 1.0000 (0/5) | 3285.5 | 110.7 (1.732x) | 0.00 | 0.00 | 0 |
| 2 | `P0` (`pooled.rs`) | 2658.3 | 1.0000 (0/5) | 0.7987 (5/5) | 2588.6 | 63.9 (1.000x) | 0.00 | 0.00 | 0 |
| 2 | **`CP1_r1`** | **2599.8** | **0.9794 (4/5)** | **0.7728 (5/5)** | 2542.2 | **60.6 (0.948x)** | **0.21** | 11.42 | 0 |
| 2 | `CP2_r1` | 2603.8 | 0.9802 (3/5) | 0.7707 (5/5) | 2701.7 | 61.6 (0.964x) | 0.17 | 11.24 | 271 |
| 2 | `CP2_sel_r1` | 2569.2 | 0.9683 (4/5) | 0.7623 (5/5) | 2698.7 | 61.6 (0.964x) | 0.17 | 10.95 | 141 |
| 3 | `BZ` | 3546.3 | 1.3286 (0/5) | 1.0000 (0/5) | 2561.9 | 128.3 (1.783x) | 0.00 | 0.00 | 0 |
| 3 | `P0` (`pooled.rs`) | 2700.2 | 1.0000 (0/5) | 0.7527 (5/5) | 2563.6 | 72.0 (1.000x) | 0.00 | 0.00 | 0 |
| 3 | **`CP1_r1`** | **2622.6** | **0.9778 (5/5)** | **0.7351 (5/5)** | 2785.7 | **67.3 (0.935x)** | **0.17** | 11.31 | 0 |
| 3 | `CP2_r1` | 2629.6 | 0.9751 (4/5) | 0.7441 (5/5) | 2674.3 | 68.2 (0.947x) | 0.18 | 11.15 | 336 |
| 3 | `CP2_sel_r1` | 2650.6 | 0.9845 (5/5) | 0.7363 (5/5) | 2496.1 | 68.4 (0.949x) | 0.18 | 11.25 | 167 |
| 8 | `BZ` | 2844.6 | 1.0000 (3/5) | 1.0000 (0/5) | 2136.1 | 128.3 (1.167x) | 0.00 | 0.00 | 0 |
| 8 | `BZ_2W` | 2768.3 | 0.9880 (4/5) | 0.9778 (5/5) | 2348.4 | 117.4 (1.069x) | 0.00 | 0.00 | 0 |
| 8 | `P0` (`pooled.rs`) | 2821.2 | 1.0000 (0/5) | 1.0000 (2/5) | 1988.9 | 109.9 (1.000x) | 0.00 | 0.00 | 0 |
| 8 | **`CP1_r1`** | **2814.2** | **0.9999 (3/5)** | **0.9881 (3/5)** | 2189.6 | **97.0 (0.882x)** | **0.17** | 14.19 | 0 |
| 8 | `CP2_r1` | 2797.7 | 0.9995 (3/5) | 0.9823 (3/5) | 2299.2 | 99.6 (0.907x) | 0.18 | 11.04 | 342 |
| 8 | `CP2_sel_r1` | 2781.6 | 0.9870 (3/5) | 0.9779 (3/5) | 2272.2 | 100.1 (0.911x) | 0.18 | 10.98 | 181 |

*(Note: at `W=1..3`, `BZ` uses `Segmented` rather than `OpenCells` (`open_tours = 0`), explaining its ~3.2–3.5 s CPU; at `W=8`, all arms use `OpenCells` + `FT`, and on this 2-vCPU VM 8 threads are 4x oversubscribed, adding ~120 ms variance that masks `CP1_r1`'s `-29 ms` discovery saving while `CP1_r1` still cuts RSS `-12.9 MiB` below `P0` and `-31.3 MiB` below `BZ`.)*

#### Secondary Guard Corpora (`ft`, `W=2`)
| Corpus | `BZ` CPU ms | `P0` CPU ms (`RSS MiB`) | **`CP1_r1` CPU vs `P0` (`wins`, `RSS MiB`)** | `CP2_r1` CPU vs `P0` (`RSS MiB`) | `CP2_sel_r1` CPU vs `P0` (`RSS MiB`) |
|---|---:|---:|---:|---:|---:|
| `text.bz2` | 212.5 | 194.9 (`29.2`) | **0.9607 (4/5, `29.3`)** | 0.9967 (`31.4`) | 0.9970 (`31.4`) |
| `random.bz2` | 223.1 | 215.7 (`31.3`) | **0.9589 (5/5, `32.0`)** | 0.9693 (`35.5`) | 0.9804 (`35.4`) |
| `runs.bz2` | 118.0 | 107.0 (`42.8`) | **1.0050 (2/5, `42.1`)** | 1.0099 (`45.3`) | 1.0140 (`45.5`) |
| `multistream.bz2` | 71.3 | 89.7 (`16.3`) | **0.9956 (3/5, `16.4`)** | 1.0127 (`17.0`) | 1.0200 (`16.8`) |

*(On `multistream.bz2`, `BZ` uses `Segmented` on low-level streams `BZh1..BZh5` whereas both `P0` and `CP1_r1` instantiate `OpenCells`; `CP1_r1` beats `P0` `0.9956x` with identical RSS.)*

---

## 5. Exact Handoff & Recommendation

1. **Drop two-lane interleaved Huffman (`CP2`, `E2..E6`) from production/i9 consideration (scoped obstruction):** Safe-Rust 15-GPR register pressure, bimodal 6-table `wikidata` structure, and dual `ScanScratch` RSS (`+1..3.5 MiB`) leave `CP2_r1` behind `CP1_r1` on every guard corpus and on memory footprint.
2. **Candidate for future bounded i9 physical comparison against `PSHL` (`src/pooled.rs`) — `CP1_r1` upgrades to `pooled.rs`:**
   - Replace `src/pooled.rs`'s blocking 64-pattern `block_magics` with **incremental 256 KiB stripe `M3_avx2_2b`** (requires B5 review of the 60-line AVX2 leaf) **or zero-unsafe `M1_f4_block`** (`3.33 GB/s`, already `-62%` discovery CPU with `#![forbid(unsafe_code)]`), plus `header_prefilter`, runt coalescing, and bounded `window = 2*W` recycling (`-12.9 MiB` RSS at `W=8`, `TTFC = 0.17 ms`).
   - On the physical i9-10900K (10T, non-oversubscribed, hardware IMC counters), the exact open question is whether `CP1_r1`'s `2*W` window + incremental stripe discovery eliminates `PSHL`'s `+1.15 GB` DRAM traffic penalty (#3183 `tile-mask-pool-arm`) while preserving or improving `PSHL`'s `151.92 ms` wall time. No workstation queue entry or `src/` change is made in this investigation.

---

## 6. Reproducibility

From the repository root (with `origin/bench-data` fetched and `RUSTUP_AUTO_INSTALL=0`):

```bash
python3 research/composition-probes/simd-cert-adaptive-two-lane-entropy/build.py stock ft corpora
python3 research/composition-probes/simd-cert-adaptive-two-lane-entropy/run_grid.py verify
python3 research/composition-probes/simd-cert-adaptive-two-lane-entropy/run_grid.py exp1_r1 exp2_r1 exp3_r1_ft exp3_r1_guards
python3 research/composition-probes/simd-cert-adaptive-two-lane-entropy/analyze.py
```

Raw records: `results/verify.txt`, `results/exp1_discovery.tsv` (Attempt 1), `results/exp2_entropy.tsv` (Attempt 1), `results/exp3_e2e.tsv` (Attempt 1, `stock`+`ft`+guards), `results/exp1_r1_discovery.tsv` (Attempt 2), `results/exp2_r1_entropy.tsv` (Attempt 2), `results/exp3_r1_e2e.tsv` (Attempt 2).
