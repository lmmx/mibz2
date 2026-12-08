# Investigation Report: `decoder-composition--rle2-collapsed-huff-mtf-compose`

- **Investigation ID:** `decoder-composition--rle2-collapsed-huff-mtf-compose`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base `origin/master`:** `751d69dac94c33e12ef3c9896687599262cd2848`
- **Frozen Protocol:** [`PROTOCOL.md`](PROTOCOL.md) (commit `3c8b04ce71b0bf3310745158d5d513ff886a1484`, SHA-256 `0d339306caaf1e4de86df5fcd0baf6e07cfe6efde42069dcb7e342dda0c94810`)
- **Mechanisms tested:**
  - **M1 (`rle2-collapsed-multisym-huff`):** `#![forbid(unsafe_code)]` `4 KiB/table` (`LUT_BITS = 10`) RLE2-collapsing multi-symbol Huffman decoder folding up to 8 consecutive `RUNA`/`RUNB` digits (+ optional trailing literal) or 1–3 literals per lookup across 50-symbol group boundaries with `0 B` `Patches` (`src/rle2_huff.rs`).
  - **M2 (`zero-rle2-branch-u128-mtf-compose`):** `#![forbid(unsafe_code)]` zero-RLE2-branch maximal-run MTF consumer (`Stage 1`: `u128` `front16`/`front32`; `V2 rescue`: single-GPR `u64` `f0` + `[u64; 32]` word-shift `WordMtf` + branchless 8B run-splat) directly feeding `#2391`'s `V2_a32_k12_{dual2inl,inllong}` and zero-`maximal` direct-OutQ emission (`V3`) (`src/u128_mtf.rs`, `src/pipeline.rs`, `src/pool.rs`).
- **Frozen Verdict:** **SCOPED OBSTRUCTION / STOP** (Rule 0 **PASS**; Rules 1, 2, and 3 **FAIL** against matched unsafe BMI2+AVX2 `C1_v2_base` even after bounded mechanistic V2 rescue). **No §2c physical i9 validation run is requested.**

---

## 1. Executive Summary & Quantitative Discovery

Physical i9-10900K results in `#2422` (`docs/journal/2026-12-03-composition-transfer/results.md`) showed that once `#2391`'s `V2_a32_k12_{inllong,dual2inl}` slab-SIMD Open backend and `#2392`'s direct AVX2 MTF into Forward remove backend write traffic, the front-end `Huffman + MTF + Pass1` (`scan_p1`) becomes the dominant remaining cost (`41%–56%` of Open `Ir`, `50%–65%` of Non-Open `Ir`). We tested whether the exact bzip2 maximal-run structural bijection (`(mtf_idx = s - 1, R)` 1-to-1 with maximal BWT runs, zero `c == prev_c` merge, zero `Patches`, zero `RUNA`/`RUNB` in MTF) implemented in 100% safe `#![forbid(unsafe_code)]` Rust could beat `#2391`'s matched unsafe BMI2+AVX2 front-end (`C1_v2_base`).

**What succeeded mechanistically:**
1. **Exactness & safety (Rule 0 PASS):** 100% `#![forbid(unsafe_code)]` across the entire decoder library; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `5/5` release unit tests (including `alpha == 258`/literal 256, multi-stream/false magic, Open+chimeric+RLE1 boundaries, and `14/14` malformed `ErrorKind` parity on 1T & 2T), and `416/416` corpus parity checks (`13 corpora × 8 arms × 2 clocks × 2 builds`, `0` mismatches) passed on both `default` and `JCC-32B` `--release --locked` binaries.
2. **Cache & heap discipline:** Worker heap is `1.000x` (`0.0 KiB` overhead) vs `C1_v2_base` across all `13/13` corpora. Lead arm `V3_m1_m2_direct_outq` reduces `L3_2M DLmw` on `8/8` Callgrind corpora (including **`-10.0%` on `text`**, `1,363.5k -> 1,227.3k`, and `-1.0%..-2.3%` on primary Open) and `L2_256K DLmr`/`DLmw` on `5/5` corpora (`-7.3%` L2 `DLmw` on `text`).
3. **Zero-`maximal` direct-OutQ isolation (`V3` vs `V1`):** Bypassing `v2.maximal: Vec<u32>` saves `-8.16M Ir` on `keyed_r13` (`302.35M -> 294.19M`), `-11.11M Ir` on `open_mid_rn` (`460.19M -> 449.08M`), and `0.3–1.8 ms` 1T CPU across Open corpora.
4. **Validated RLE2 branch elimination (`text` `Bcm` ladder):** Stage 1 (`u128` `k < 16` fast path, zero `RUNA`/`RUNB` branches) cut `text` conditional branch mispredictions **`Bcm` by `-38.8%` (`1,300.0k -> 796.2k`, `-504k` mispredicts)** vs `C1_v2_base`!

**Why `#![forbid(unsafe_code)]` M1+M2 hits a fundamental Scoped Obstruction vs unsafe BMI2+AVX2 `C1_v2_base`:**
1. **The Safe-Scalar MTF Conservation Law (Ir vs `Bcm` floor):**
   - On baseline x86-64 without `unsafe` AVX2 intrinsics (`vpshufb`/`vpalignr` covering `k < 32` in 2–4 SIMD insns), covering `k < 16` in Stage 1 required `u128` GPR pairs, which achieved `-38.8%` `text` `Bcm` (`796.2k`) ONLY at the cost of **`+145M Ir`** (`492M` vs `347.5M`).
   - Shrinking the fast path in V2 to a single-register `u64` (`k < 8`) backed by inline `[u64; 32]` word-shifts (`WordMtf::mtf_ge8`, `97 insns / 0 calls`) saved `~102M Ir` on `text` (`492M -> 389.9M`) and cut `text` 1T CPU from `88.9 ms` to `84.0 ms` (`-11.6%` vs `A1` `[u8; 256]`), **but** reintroduced `916k` `k < 8` branch mispredicts on `text` (`796.2k -> 1,712.4k Bcm`) and remained `2.19x–2.55x` higher MTF `Ir` on Open (`99.8M` vs `39.1M Ir` on `open_mid_rn`).
   - On high-entropy guards (`records`/`random`, `k` uniform in `0..255`), `WordMtf`'s variable-length `[u64; 32]` shift loop (`while i > 0`) suffers a branch mispredict on almost every loop exit, exploding `records` `Bcm` from `2,454.0k` to **`11,741.5k` (`+9.29M` mispredicts)** and total `Ir` from `724.9M` to **`1,256.6M` (`+531.7M Ir`)**, yielding `1.82x–2.06x` 1T CPU regressions.
2. **10-bit `4 KiB` LUT (`LUT_BITS = 10`) vs `fused_huff`'s 12-bit + BMI2 LUT (`LUT_BITS = 12`):**
   - Even after V2 shrank `read_item_rle2` from `6,512 insns / 2,044 %rsp` spills to `1,683 insns / 424 %rsp` (`decode_run_multi` `695 insns`, `decode_run_single` `511 insns`), `LUT_BITS = 10` spills 11–12 bit codes into `sub_lut` on wide-alphabet corpora (`records` `decode_run_single` `141.6M Ir` vs `fused_huff` `106.6M Ir`), and per-lookup RLE2 unpacking instructions outweigh lookup-count savings on Open blocks.

**Transferable programme guidance:** Do **not** pursue safe-scalar (`u128`/`[u64; 32]`) MTF replacements for AVX2 `V2MaximalSink` or `LUT_BITS = 10` Huffman tables on wide-alphabet blocks. If future work revisits the RLE2-collapsing bijection to capture the validated **`-38.8%` `text` `Bcm` and `-10.0%` `text` `DLmw`** win, it **must** compose with AVX2 (`k < 32` branchless shift + 32-byte `vpalignr` tail) and a `12-bit` (or adaptive `10/12-bit`) LUT — not safe scalar GPR MTF.

---

## 2. Build & Verification Provenance (Rule 0 — PASS)

- **Toolchain:** `rustc 1.99.1`, `cargo 1.99.1`, `--release --locked` (`Cargo.lock` committed).
- **Binary SHA-256 (`data/v2_binaries.sha256`):**
  - `default`: `b3d1954e9df63edfa4274ed896e3b1c76a6db91222c6d66c2089e58e8d3333d7`
  - `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch-fused+jcc+jmp`): `c81747a0203c1f10750e0bf767e94254ac8c91b3e1876762eea95d74039b508a`
- **Verification:** `data/v2_verify_default.txt` and `data/v2_verify_jcc32.txt` are byte-identical (`VERIFY_PASS: 0 mismatches across 13 corpora (208 checks)` each; `416/416` checks total).
- **Unit tests:** `5/5` passed (`exact_empty_onebyte_and_runs`, `exact_alpha258_all_256_bytes_and_literal_256`, `exact_open_and_chimeric_and_rle1_boundaries`, `exact_multistream_and_planted_false_magic`, `exact_malformed_input_errorkind_parity` covering `14/14` `ErrorKind` variants at 1T & 2T).

---

## 3. Stage 1 -> V2 Rescue Causal Dissection (`objdump` & Callgrind)

### 3.1 Codegen Compactness (`data/v2_objdump.tsv`)

| Function | Stage 1 insns / `%rsp` | V2 insns / `%rsp` | `calls` | `vzeroupper` |
|---|---:|---:|---:|---:|
| `read_item_rle2::<Rle2OpenSink>` | `6,512` / `2,044` | `1,683` / `424` | `34` | `0` |
| `Rle2Huff::decode_run_multi` | *(inlined)* | `695` / `166` | `18` | `0` |
| `Rle2Huff::decode_run_single` | *(inlined)* | `511` / `109` | `11` | `0` |
| `Rle2OpenSink::flush_direct_open_pass1` | `3,293` / `465` | `1,441` / `190` | `59` | `0` |
| `Rle2OpenSink::flush_to_maximal_vec` | *(inlined)* | `456` / `76` | `13` | `0` |
| `WordMtf::mtf_ge8` | *(glibc `memmove`)* | `97` / `0` | `0` | `0` |
| `C1` `decode_runs_bmi2` (control) | `3,064` / `1,150` | `3,064` / `1,150` | `49` | `0` |
| `C1` `V2MaximalSink::flush_chunk_avx2` (control) | `1,504` / `128` | `1,504` / `128` | `23` | `22` |

### 3.2 Deterministic Valgrind Callgrind (`data/v2_callgrind_all.tsv`, `D1=32K / L3=2M`)

| Corpus | `C1` `Ir` (M) | `V3` `Ir` (M) | `Ir` Ratio | `C1` `Bcm` (k) | `V3` `Bcm` (k) | `Bcm` Ratio | `C1` `DLmw` (k) | `V3` `DLmw` (k) | `DLmw` Ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 141.21 | 154.49 | `1.094x` | 467.3 | 558.8 | `1.196x` | 300.3 | 293.5 | `0.977x` |
| `keyed_r13` | 253.60 | 294.19 | `1.160x` | 517.2 | 922.6 | `1.784x` | 457.0 | 450.4 | `0.986x` |
| `open_low_rn` | 217.93 | 250.85 | `1.151x` | 884.1 | 1,369.2 | `1.549x` | 454.7 | 447.3 | `0.984x` |
| `open_mid_rn` | 362.44 | 449.08 | `1.239x` | 810.0 | 2,324.0 | `2.869x` | 629.4 | 623.4 | `0.990x` |
| `text` | 347.46 | 389.87 | `1.122x` | 1,300.0 | 1,712.4* | `1.317x` | 1,363.5 | 1,227.3 | **`0.900x`** |
| `records` | 724.93 | 1,256.63 | `1.733x` | 2,454.0 | 11,741.5 | `4.785x` | 933.7 | 932.1 | `0.998x` |
| `random` | 751.38 | 1,307.43 | `1.740x` | 2,268.6 | 12,217.9 | `5.386x` | 935.2 | 933.7 | `0.998x` |
| `runs` | 64.05 | 76.11 | `1.188x` | 217.0 | 444.6 | `2.049x` | 329.2 | 326.1 | `0.991x` |

*Note on `text` `Bcm` ladder across implementations:* `A1` (`[u8; 256]`): `2,327.1k` (`409.3M Ir`) -> V2 `V3` (`u64` `k < 8`): `1,712.4k` (`389.9M Ir`) -> `C1_v2_base` (AVX2 `k < 32` + RLE2 branches): `1,300.0k` (`347.5M Ir`) -> Stage 1 `V3` (`u128` `k < 16`, zero RLE2 branches): **`796.2k` (`-38.8%` vs `C1`)**, at `~492M Ir`.

**L2=256K Callgrind (`data/v2_callgrind_all.tsv`):** `V3` beats `C1_v2_base` on `5/5` corpora for both `DLmr` (`0.983x–0.999x`) and `DLmw` (`0.927x–0.995x`), cutting `text` L2 `DLmr` `8,892.2k -> 8,742.4k` (`-1.7%`) and L2 `DLmw` `1,454.0k -> 1,347.5k` (`-7.3%`).

**Ablation isolation (`L3_2M` `Ir`):**
- `keyed_r13`: `A1` `324.23M` -> `V1` (`WordMtf`) `302.35M` (`-21.88M`) -> `V3` (direct OutQ) `294.19M` (`-8.16M`) vs `C1` `253.60M`.
- `open_mid_rn`: `A1` `486.03M` -> `V1` `460.19M` (`-25.84M`) -> `V3` `449.08M` (`-11.11M`) vs `C1` `362.44M`.
- `text`: `A1` `409.29M` -> `V1`/`V3` `389.87M` (`-19.42M`, `-614.7k Bcm`) vs `C1` `347.46M`.

---

## 4. Dual-Build Confirmation Benchmarks (Wall vs CPU Strictly Separated)

> **Measurement note:** All timed numbers below were collected on a 2-vCPU cloud Xeon VM (`CLOCK_THREAD_CPUTIME_ID` at 1T pinned to CPU 0; `CLOCK_PROCESS_CPUTIME_ID` at 2T; `CLOCK_MONOTONIC` elapsed wall). VM CPU MB/s and VM wall MB/s are reported separately; no VM CPU figure is equated to physical i9 wall speedup.

### 4.1 1T Primary & Mixed Corpora — `JCC-32B COLD64M` (`n=11`, `data/v2_1t_jcc_cold64m.tsv`)

| Corpus | `C0_ship` CPU ms | `C1_v2_base` CPU ms (CPU MB/s) | `V1` CPU ratio `[95% CI]` | `V3` CPU ms (CPU MB/s) | `V3` CPU ratio `[95% CI]` (wins) | `V3` Wall ms (wall MB/s) | `V3` Wall ratio `[95% CI]` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 32.675 | 14.256 (882.6) | `1.1005 [1.039,1.129]` | 15.557 (808.8) | `1.0982 [1.044,1.117]` (0/11) | 15.585 (807.4) | `1.0989 [1.030,1.119]` |
| `keyed_r13` | 55.233 | 27.249 (461.8) | `1.2875 [1.273,1.302]` | 34.484 (364.9) | `1.2585 [1.248,1.262]` (0/11) | 34.494 (364.8) | `1.2598 [1.096,1.264]` |
| `open_low_rn` | 98.516 | 26.299 (547.6) | `1.3140 [1.282,1.346]` | 33.678 (427.6) | `1.2932 [1.282,1.354]` (0/11) | 37.466 (384.4) | `1.4357 [1.287,2.127]` |
| `open_mid_rn` | 70.873 | 43.969 (327.5) | `1.5507 [1.521,1.597]` | 68.447 (210.4) | `1.5469 [1.510,2.014]` (0/11) | 71.706 (200.8) | `1.5810 [1.529,2.429]` |
| `text` | 50.166 | 62.136 (135.0) | `1.1446 [1.123,1.165]` | 71.596 (117.2) | `1.1525 [1.135,1.179]` (0/11) | 71.741 (116.9) | `1.1530 [1.147,1.226]` |
| `mixed_open_text` | 105.928 | 92.611 (226.4) | `1.1795 [1.126,1.191]` | 106.879 (196.2) | `1.1763 [1.160,1.225]` (0/11) | 107.653 (194.8) | `1.1771 [1.154,1.266]` |

**`default` build `COLD64M` (`n=11`, `data/v2_1t_def_cold64m.tsv`)** reproduces the exact same ordering (`V3` vs `C1_v2_base` CPU ratios, all `0/11` wins): `keyed_r08` `1.1440 [1.126,1.189]`, `keyed_r13` `1.3012 [1.284,1.321]`, `open_low_rn` `1.3343 [1.324,1.347]`, `open_mid_rn` `1.5941 [1.589,1.620]`, `text` `1.1279 [1.079,1.151]`, `mixed_open_text` `1.1915 [1.171,1.217]`. **`WARM` (`n=11`)** is virtually identical on both builds (`JCC-32B`: `keyed_r08` `1.0836`, `keyed_r13` `1.2523`, `open_low_rn` `1.2878`, `open_mid_rn` `1.5327`, `text` `1.1309`, `mixed_open_text` `1.1654`; `default`: `1.1411`, `1.2986`, `1.3247`, `1.6259`, `1.1210`, `1.1652`).

### 4.2 8-Corpus Guard Panel — `COLD64M` (`n=7`, `V3_m1_m2_direct_outq` vs `C1_v2_base`)

| Guard Corpus | `JCC-32B` CPU Ratio `[95% CI]` (cIQR) | `default` CPU Ratio `[95% CI]` (cIQR) | Gate (`CI_lo > 1.030`) |
|---|---:|---:|---|
| `text` | `1.1185 [1.029,1.163]` (0.077) | `1.1436 [1.113,1.216]` (0.028) | **REGRESS** (`default` VALID) |
| `records` | `1.8238 [1.819,1.874]` (0.031) | `2.0535 [2.011,2.089]` (0.106) | **REGRESS** (`JCC-32B` VALID) |
| `random` | `1.8431 [1.801,1.909]` (0.028) | `2.0588 [2.033,2.100]` (0.010) | **REGRESS** (2/2 VALID) |
| `runs` | `1.3114 [1.251,1.349]` (0.036) | `1.3597 [1.339,1.400]` (0.025) | **REGRESS** (2/2 VALID) |
| `pattern` | `1.0518 [0.986,1.059]` (0.061) | `1.0204 [1.018,1.043]` (0.031) | PASS |
| `onebyte` | `0.8730 [0.796,0.927]` (0.216) | `0.9572 [0.817,0.984]` (0.163) | PASS (win) |
| `open_low_rn_runts` | `1.2894 [1.253,1.294]` (0.014) | `1.3291 [1.290,1.394]` (0.035) | **REGRESS** (2/2 VALID) |
| `rle_dense_open` | `0.9881 [0.906,1.014]` (0.063) | `0.9846 [0.949,0.990]` (0.043) | PASS (win) |

*Result:* `8/16` cells are `VALID` regressions (`CI_lo > 1.030`); Rule 3 **FAILS** decisively (`onebyte` and `rle_dense_open` win because they have near-zero MTF depth, confirming the MTF-depth causal model).

### 4.3 2T Parallel Confirmation — `COLD64M` (`n=9`, `SafeF4` Zero-Handover Pool)

| Corpus | `JCC-32B` `C1` CPU / Wall (ms) | `JCC-32B` `V3` CPU / Wall (ms) | `JCC-32B` `V3` CPU Ratio `[CI]` | `JCC-32B` `V3` Wall Ratio `[CI]` | `default` `V3` CPU Ratio `[CI]` |
|---|---:|---:|---:|---:|---:|
| `keyed_r08` | 16.436 / 14.109 | 18.127 / 14.505 | `1.1041 [1.063,1.157]` | `1.0937 [0.909,1.204]` | `1.1451 [1.089,1.162]` |
| `keyed_r13` | 30.741 / 29.861 | 39.120 / 39.431 | `1.2911 [1.243,1.322]` | `1.4556 [1.304,1.757]` | `1.2802 [1.227,1.302]` |
| `open_low_rn` | 30.616 / 29.157 | 38.518 / 37.498 | `1.2751 [1.220,1.355]` | `1.2224 [1.163,1.388]` | `1.3055 [1.281,1.333]` |
| `open_mid_rn` | 48.299 / 30.726 | 73.585 / 46.020 | `1.5099 [1.474,1.536]` | `1.5380 [1.298,1.624]` | `1.5421 [1.514,1.633]` |
| `text` | 69.262 / 45.811 | 79.610 / 51.647 | `1.1210 [1.111,1.166]` | `1.0900 [0.983,1.175]` | `1.1567 [1.104,1.168]` |
| `mixed_open_text` | 96.932 / 50.992 | 115.849 / 62.537 | `1.1963 [1.155,1.216]` | `1.2022 [1.162,1.267]` | `1.1637 [1.129,1.188]` |

---

## 5. Frozen Decision Rule Evaluation & §2c/#2397 Disposition

| Rule | Criterion (`PROTOCOL.md` §4) | Observed Outcome | Status |
|---|---|---|---|
| **Rule 0** | `#![forbid(unsafe_code)]`, clippy `-D warnings`, unit tests, `13/13` malformed parity, `0` corpus mismatches × 2 builds | `0` unsafe in decoder lib, `5/5` tests (`14/14` malformed), `416/416` corpus checks (`0` mismatches) | **PASS** |
| **Rule 1** | Cut `scan_p1` `Ir >= 10%` on `>= 3/4` Open, `text Bcm >= 15%`, `L3 DLmr/DLmw <= 1.02x`, heap `<= 1.02x` | Heap `1.000x` & `L3 DLmw <= 0.998x` (`-10.0%` on `text`) PASS; `Ir` `+9.4%..+23.9%` on Open & V2 `text Bcm` `+31.7%` (Stage 1 `-38.8%` at `+41% Ir`) FAIL | **FAIL** |
| **Rule 2** | Beat `C1_v2_base` disjointly (`CI_hi < 1.000`) on `>= 3/4` Open & `text <= 0.960` in `JCC-32B COLD64M`, 2T `<= 1.00x` | `0/4` Open wins (`1.098x–1.547x`), `text` `1.153x`, 2T `1.104x–1.510x` | **FAIL** |
| **Rule 3** | `0/16` `VALID` guard cells with `CI_lo > 1.030` | `8/16` `VALID` regressions (`records` `1.82x–2.05x`, `random` `1.84x–2.06x`, `runs` `1.31x–1.36x`, `open_low_rn_runts` `1.29x–1.33x`, `text` `1.14x`) | **FAIL** |

**Final Verdict:** **SCOPED OBSTRUCTION / STOP.** Under §2c / `#2397` discipline, because the mechanism loses decisively on deterministic `Ir`, `Bcm`, and both `default` and `JCC-32B` 1T/2T benchmarks against matched `C1_v2_base`, no physical i9 workstation screen is warranted or requested. All raw TSVs, verification logs, binary hashes, and `data/MANIFEST.sha256` are preserved append-only in this probe directory.
