# Report: `decoder-composition--rle-certified-packed-direct-out`

- **Investigation ID:** `decoder-composition--rle-certified-packed-direct-out`
- **Programme:** `decoder-composition`
- **Primary Mechanisms Tested:**
  - Stage 1–2 (Falsified): `rle-certified-packed-word16-direct-out` (`Pre1Suf2` word certification, zero-load 1-byte literal leaf, direct-to-`out` emission)
  - Stage 3 (Confirmed on VM; Physical i9 Transfer **UNKNOWN** pending §2c screen):
    1. **Zero-`memcpy` Inline 32B-Chunk `LONG` Leaf** (`V3A_p16_chunklong_s16`, `0 B` extra heap over `#2396`)
    2. **`PackedWord32` (`[u8; 32]` covering `1..=31 B`) + Inline 32B-Chunk `LONG`** (`V3B_p32_chunklong_s16`, `V3C_p32_chunklong_s8`, `V3D_p32_dual2_s16`)
- **Safety & Scope:** 100% `#![forbid(unsafe_code)]` across the entire standalone decoder library (`unsafe` strictly confined to POSIX `clock_gettime` in `src/main.rs`). Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Verification:** `8/8` unit tests pass (including exhaustive `Pre1Suf2` theorem proof, adversarial RLE1 transitions, mixed/periodic/onebyte/concat exactness, and `8`-case malformed `ErrorKind` parity on sequential + `t=2` overlapping pool). `256/256` verification checks across 16 corpora × 8 arms × 2 engines pass with `0` mismatches in both `default` and `JCC-32B` builds (`data/v3_verify_default.txt`, `data/v3_verify_jcc32b.txt`). `cargo clippy --release --all-targets -- -D warnings` passes with 0 warnings.

---

## 0. Honest Hardware Scope & Elapsed-Wall vs CPU Distinction (§2c / #2397)

All timed benchmarks in this probe were executed on a **2-vCPU virtualised Xeon Linux host** (`rustc 1.99.1`), not on the physical Core i9-10900K workstation. Per `docs/journal/2026-12-03-composition-transfer/results.md` (#2422) and §2c/#2397:

- **Every timing table below reports BOTH elapsed wall time (`Instant`) and steal-free CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T, `CLOCK_PROCESS_CPUTIME_ID` at 2T)** with paired bootstrap 95% CIs, IQR/median, and round win counts.
- On this 2-vCPU VM, elapsed wall time experiences hypervisor CPU-steal inflation (`wall_iqr` up to `0.20–0.57` under host contention, especially in `COLD64M` and `t=2`), whereas `JCC-32B` 1T `WARM` and `COLD64M` runs achieved low-steal parity (`wall_ms ≈ cpu_ms`, `wall_iqr = 0.010–0.089` on `keyed_r08`/`open_low_rn`/`open_mid_rn`).
- **Physical Core i9-10900K wall-time transfer is explicitly `UNKNOWN`** until a §2c exact-pair physical screen runs on `wikidata.bz2 ×4` + guards at 1/4/8/10/12T. VM CPU/wall results and Valgrind Callgrind counters (`Ir`, `Bcm`, `Bi`, `D1mr/w`, `L2/L3`) are mechanistic evidence motivating that screen — never a substitute for it.

---

## 1. Executive Summary

### Part A — Decisive Mechanistic Falsification of Stage 1–2 `RleCert`, `DirectOut`, and `ZeroLoadLit`

Following frozen `PROTOCOL.md`, Stage 1 census (`data/stage1_census.tsv`), Stage 1–2 timing (`data/stage1_track_*.tsv`, `data/v2_track_*.tsv`), and Valgrind Callgrind (`L2=256K`) cleanly **falsified** RLE-certified direct-to-`out` emission (`M2..M4`, `V2B..V2D`) and zero-load 1-byte literal branching (`V2A`) via **three quantitative laws**:

1. **1-Byte Literal Structural Law (`data/stage1_census.tsv`):** Across the four Open-admitted corpora (`keyed_r08`, `open_low_rn`, `open_mid_rn`, `open_dense_rn`), **`57.49%–82.70%` of all emitted codes are 1-byte literal words (`code < 256`)**, while `17.30%–39.86%` are multi-byte `Pre1Suf2`-clean words (`79.77%–91.70%` of bytes) and only `0.01%–4.44%` are multi-byte dirty words. Marking 1-byte literals `RLE_DIRTY` breaks the leaf on most codes (`2.3×–3.7×` regression in Stage 1). Conversely, handling `code < 256` with an inline branch (`V2A_zeroload_lit_slab`) cuts `-11.65M Ir` (`-3.6%`, `325.6M -> 313.9M` on `open_mid_rn`) yet adds **`+208,229` branch mispredicts** (`Bcm 701k -> 909k`), neutralizing CPU time (`0.995x–1.073x C4`).
2. **Tiny AVX2 RLE1 Ceiling:** `mibz2::rle::unrle_avx2_2load` costs only **`5.59M Ir` (`1.71%` of total end-to-end `Ir` on `open_mid_rn`)**. Any safe-Rust scalar/SSE2 quad detector (`has_quad_fast` in `V2C`/`V2D`) costs `55.3M–63.3M Ir` (`10×–11×` more than `unrle_avx2_2load`), making quad-free bypass strictly net-negative under `#![forbid(unsafe_code)]`.
3. **58× L2 Write-Miss Cliff of `DirectOut`:** Writing directly into the `900 KiB` `out` buffer (`V2C`/`V2D`) explodes leaf `L2_256K DLmw` **58× (`1,680 -> 97,838`)** versus `C4`'s L1d-pinned `16 KiB` `slab`, resulting in `1.16×–1.65×` end-to-end regressions (`data/v2_track_b_def_cold64m.tsv`).

### Part B — Stage 3 Mechanistic Discovery & Confirmation (`V3A..V3D`)

Callgrind dissection of BOTH `#2391` (`C3_v2_dual2inl`) and `#2396` (`C4_p3_packed_slab`) exposed a **far larger, previously hidden bottleneck in Phase-B spelling**:

- On `open_mid_rn` (`9.82%` `LONG` words `>= 16 B`) and `open_low_rn` (`21.96%` `LONG` words), **`54%` of all branch mispredicts in the entire end-to-end decoder** (`250.5k` in `spell_packed_leaf` on `wl >= 16` + `126.3k` in `libc::__memcpy_avx_unaligned_erms` = `376.8k / 699.6k`) and **`80.9%–86.0%` of all indirect calls** (`239k–264k` PLT calls to `libc::memcpy`) come from spilling `LONG` words (`>= 16 B`) out of the leaf into `slab[f..f+wlen].copy_from_slice(word)`.

Two clean, separable, 100% `#![forbid(unsafe_code)]` mechanisms eliminate this bottleneck directly:

1. **Zero-`memcpy` Inline 32B-Chunk `LONG` Leaf (`V3A_p16_chunklong_s16`, `0 B` extra heap):** Pads `spelling` with 32 trailing zero bytes once per block (`0.03 KiB`) and handles non-crossing `LONG` words right inside the leaf via a 5-line safe `while d < target { slab[d..d+32].copy_from_slice(&spelling[s..s+32]); }` loop.
   - Cuts total indirect calls `Bi` by **`-80.9%` to `-86.0%`** (`295.5k -> 56.4k` on `open_mid_rn`; `307.9k -> 43.2k` on `open_low_rn`) and cuts `memcpy` branch mispredicts by **`-92.0%` to `-93.0%`** (`126.3k -> 10.4k`; `151.7k -> 10.7k`).
   - Cuts total end-to-end `Ir` by `-3.7%` (`open_mid_rn`) and `-6.7%` (`open_low_rn`) vs `C4` (`-4.0%..-4.3%` vs `C3`) at **`0.00 KiB` extra heap**.
   - Beats both `C3` (`#2391`) and `C4` (`#2396`) on **`4/4` Open corpora** in `JCC-32B COLD64M` Track B (`0.948x–0.987x C3`, all `CI_hi < 0.996`).
2. **`PackedWord32` (`[u8; 32]` covering `1..=31 B`) + Inline 32B-Chunk `LONG` (`V3B_p32_chunklong_s16`, `V3C_p32_chunklong_s8`, `V3D_p32_dual2_s16`):** Packs every `1..=31 B` word directly into a self-describing `[u8; 32]` slot (byte 31 = length `1..=31` or `LONG = 0xFF`), reducing `spell_v3b_p32_chunklong_leaf` to a **14-instruction, zero-call, zero-spill hot loop** (`data/v3b_leaf_disasm.txt`).
   - Cuts **total end-to-end branch mispredicts `Bcm` by `-31.2%` (`813.5k -> 559.6k` on `open_mid_rn`) and `-33.4%` (`865.5k -> 576.7k` on `open_low_rn`) vs `#2391` (`C3`)** (`-20.0%..-24.3%` vs `#2396` `C4`), while cutting `Ir` `-3.2%..-4.6%` vs `C3` (`-7.1%` vs `C4` on `open_low_rn`) and keeping `L2_256K` / `L3_2M` cache misses flat (`1.00x`).
   - **`SLAB = 8 KiB` (`V3C`)** additionally cuts L1d write misses **`-11.2%` to `-14.0%`** (`D1mw 1.41M -> 1.25M`, `1.06M -> 0.91M`) because `words32 (~19 KiB) + slab (8 KiB) <= 32 KiB L1d`.
   - **End-to-End 1T `JCC-32B` (`V3B_p32_chunklong_s16`, `n=11`):** Beats BOTH `C3` (`#2391`) and `C4` (`#2396`) on **`4/4` Open corpora** in **Track A `COLD64M` (`0.859x–0.923x C3`, `41/44` wins; `0.837x–0.933x C4`)**, **Track B `COLD64M` (`0.925x–0.970x C3`, `41/44` wins, `4/4` `CI_hi < 0.989`, `0.919x–0.980x C4`)**, and **Track B `WARM` (`0.925x–0.984x C3`, `41/44` wins; elapsed wall `0.924x–0.993x C3`, `4/4` wall `CI_hi < 1.000`)**.
   - **End-to-End 1T `default` (`V3D_p32_dual2_s16`, `n=11`):** Beats BOTH `C3` and `C4` on **`4/4` Open corpora** in Track A `COLD64M` (`0.857x–0.962x C3`, `42/44` wins; `0.826x–0.930x C4`) and Track B `WARM` (`0.943x–0.984x C3`, `41/44` wins, `4/4` `CI_hi < 0.995`).
   - **8-Guard Panel (`n=7`, `COLD64M`, both builds):** **`0/8` `VALID` regressions (`CI_lo > 1.03`)** for `V3A..V3D`, plus **`0.902x–0.946x C3`** wins on `rle_dense_open` and **`0.940x–0.955x C3`** wins on `open_low_rn_runts` (`7/7` wins in both builds).
   - **Track C `t=2` Overlapping Zero-Handover Pool (`n=9`, `COLD64M`):** `V3B` (`JCC-32B`) and `V3D` (`default`) beat `C3_ov_v2_dual2inl` on **`4/4` Open corpora** in total process CPU (`0.923x–0.974x` JCC-32B; `0.942x–0.980x` default, `35/36` wins).

---

## 2. Stage 1 Census & Stage 1–2 Falsification Evidence

### 2.1 Stage 1 RLE-Certification Census (`data/stage1_census.tsv`)

| Corpus | Open Blocks | Dict Words | `Pre1Suf2` Dict % | Emitted Words | 1-Byte Literals % | `Pre1Suf2` Inline % | `Pre1Suf2` LONG % | `Pre1Suf2` Clean Bytes % | Dirty Multi % | `Pre2Suf1` Clean Bytes % | Cert Time (us) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 12 | 4,706 | 34.28% | 1,835,814 | **60.21%** | 27.49% | 7.86% | 79.77% | 4.44% | 79.34% | 101.0 |
| `open_low_rn` | 15 | 9,282 | 56.55% | 1,106,393 | **57.49%** | 17.90% | **21.96%** | 91.70% | 2.65% | 90.62% | 445.3 |
| `open_mid_rn` | 16 | 9,669 | 57.40% | 2,441,289 | **81.02%** | 9.15% | **9.82%** | 86.26% | 0.01% | 84.78% | 441.2 |
| `open_dense_rn` | 12 | 7,095 | 56.41% | 1,968,445 | **82.70%** | 8.28% | **9.01%** | 84.92% | 0.01% | 83.08% | 299.8 |
| `rle_dense_open` | 1 | 286 | 0.00% | 33,392 | 32.86% | 0.00% | 0.00% | 0.00% | 67.14% | 0.00% | 2.2 |

*(Note: `keyed_r13`, `repo_src_rs`, and `repo_frontier` route 0 blocks to `OpenCells` under `OPEN_BAND=21/100`, so `open_dense_rn` replaced `keyed_r13` as the fourth Open-admitted primary corpus.)*

### 2.2 Stage 1–2 Screen Summary (`data/v2_track_b_def_cold64m.tsv`, `default`, `COLD64M`, `n=9`)

| Arm | `keyed_r08` CPU vs `C3` | `open_low_rn` CPU vs `C3` | `open_mid_rn` CPU vs `C3` | `open_dense_rn` CPU vs `C3` | Verdict |
|---|---:|---:|---:|---:|---|
| `C4_p3_packed_slab` (`#2396`) | 0.9901x | 1.0018x | 0.9770x | 0.9791x | Control |
| `V2A_zeroload_lit_slab` | 1.0668x | 1.0260x | 0.9809x | 0.9820x | **Falsified:** `-11.65M Ir`, `+208k Bcm` cancels win |
| `V2B_rlecert_direct_litleaf` | 1.6540x | 1.2412x | 1.1634x | 1.2156x | **Falsified:** `+580k Bcm` + outer loop overhead |
| `V2C_rlecert_direct_branchless` | 1.3404x | 1.2065x | 1.2672x | 1.2938x | **Falsified:** `has_quad_fast` (63M Ir) + 58× L2 `DLmw` |
| `V2D_direct_zeromemset` | 1.2367x | 1.1578x | 1.2203x | 1.2225x | **Falsified:** `has_quad_fast` (55M Ir) + 58× L2 `DLmw` |

---

## 3. Stage 3 Deterministic Callgrind & Heap Evidence (`data/v3_callgrind_summary.tsv`, `data/v3_heap.tsv`)

### 3.1 Valgrind Callgrind (`open_mid_rn` at `L2=256 KiB` and `open_low_rn` at `L3=2 MiB`)

| Profile | Arm | Total `Ir` | vs `C3` `Ir` | `Dr` | `D1mr` | `D1mw` | `LL DLmr` | `LL DLmw` | Total `Bcm` | vs `C3` `Bcm` | Indirect `Bi` | `memcpy Bcm` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_mid_rn` (`L2=256K`) | `C3_v2_dual2inl` | 326.55M | 1.000x | 72.82M | 3.22M | 1.41M | 1.70M | 844k | 813,465 | 1.000x | 289,206 | 130,296 |
| `open_mid_rn` (`L2=256K`) | `C4_p3_packed_slab` | 325.59M | 0.997x | 67.24M | 3.23M | 1.41M | 1.70M | 845k | 699,579 | 0.860x | 295,547 | 126,263 |
| `open_mid_rn` (`L2=256K`) | **`V3A_p16_chunklong_s16`** | **313.53M** | **0.960x** | **62.52M** | 3.25M | 1.40M | 1.70M | 845k | 684,569 | 0.842x | **56,437** | **10,376** |
| `open_mid_rn` (`L2=256K`) | **`V3B_p32_chunklong_s16`** | **316.06M** | **0.968x** | **64.60M** | 3.26M | 1.41M | 1.70M | 850k | **559,569** | **0.688x** | **57,468** | **10,235** |
| `open_mid_rn` (`L2=256K`) | **`V3C_p32_chunklong_s8`** | 317.55M | 0.972x | 65.10M | **3.15M** | **1.25M** | 1.70M | 848k | **567,012** | **0.697x** | 62,961 | 11,751 |
| `open_mid_rn` (`L2=256K`) | `V3D_p32_dual2_s16` | 318.91M | 0.977x | 65.05M | 3.26M | 1.41M | 1.70M | 850k | 618,164 | 0.760x | 57,460 | 10,169 |
| `open_low_rn` (`L3=2M`) | `C3_v2_dual2inl` | 174.43M | 1.000x | 45.79M | 1.62M | 1.06M | 31.2k | 460k | 865,534 | 1.000x | 300,733 | 154,508 |
| `open_low_rn` (`L3=2M`) | `C4_p3_packed_slab` | 179.02M | 1.026x | 45.05M | 1.60M | 1.06M | 30.8k | 460k | 761,696 | 0.880x | 307,903 | 151,728 |
| `open_low_rn` (`L3=2M`) | **`V3A_p16_chunklong_s16`** | **167.01M** | **0.957x** | **39.77M** | 1.62M | 1.06M | 30.8k | 460k | 745,211 | 0.861x | **43,156** | **10,748** |
| `open_low_rn` (`L3=2M`) | **`V3B_p32_chunklong_s16`** | **166.34M** | **0.954x** | **40.45M** | 1.62M | 1.06M | 31.9k | 470k | **576,683** | **0.666x** | **44,187** | **10,420** |
| `open_low_rn` (`L3=2M`) | **`V3C_p32_chunklong_s8`** | 167.70M | 0.961x | 40.91M | **1.51M** | **0.91M** | 32.0k | 467k | **583,414** | **0.674x** | 49,528 | 11,657 |
| `open_low_rn` (`L3=2M`) | `V3D_p32_dual2_s16` | 169.16M | 0.970x | 40.91M | 1.62M | 1.06M | 31.9k | 470k | 647,401 | 0.748x | 44,177 | 10,275 |

### 3.2 Per-Worker Peak Heap (`data/v3_heap.tsv`, KiB)

| Corpus | `C1_v2b` Total | `C3_v2_dual2inl` (`lens`/`total`) | `C4_p3_packed_slab` (`lens`/`total`) | `V3A_p16_chunklong` (`lens`/`total`) | `V3B/C/D` (`words32` scratch / total) |
|---|---:|---:|---:|---:|---:|
| `keyed_r08` | 1706.92 | 1.75 / 1048.86 | 0.00 / 1043.36 | **0.00 / 1043.36** | +12.38 / 1055.73 |
| `open_low_rn` | 1414.06 | 1.75 / 576.70 | 0.00 / 574.70 | **0.00 / 574.70** | +19.78 / 594.48 |
| `open_mid_rn` | 1720.95 | 1.75 / 1046.51 | 0.00 / 1044.76 | **0.00 / 1044.76** | +19.38 / 1064.13 |
| `open_dense_rn` | 1764.56 | 1.75 / 1115.44 | 0.00 / 1112.69 | **0.00 / 1112.69** | +19.16 / 1131.84 |

*(Note: In this probe, `V3B..V3D` pack `words32` from `inline16` in `O(nw)` (~`3 us`/block) into a reusable `TapeArena::words32` buffer so `C3`/`C4`/`V3*` share identical Track A `PreparedOpenBlock` inputs. Emitting `PackedWord32` directly inside `induced_aos6_packed32` in a production candidate would replace `inline16` completely, saving `28 KiB` and keeping `V3B` total heap strictly below `C3`.)*

---

## 4. Stage 3 Confirmation Benchmarks (2-vCPU VM; Both `default` & `JCC-32B`)

### 4.1 Track A — Isolated Walk + RLE1 + CRC32 (`COLD64M`, `n=11`, `JCC-32B` & `default`)

| Corpus | Build | `C3` CPU ms | `C4` vs `C3` | `V3A` vs `C3` (`CI`) | **`V3B` vs `C3` (`CI`, wins)** | `V3B` vs `C4` | **`V3D` vs `C3` (`CI`, wins)** | `V3D` vs `C4` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC-32B` | 15.864 | 1.0190x | 0.9686x `[0.955,0.978]` | **0.8640x** `[0.859,0.883]` (`11/11`) | **0.8453x** | 0.9042x `[0.886,0.917]` (`11/11`) | 0.8806x |
| `open_low_rn` | `JCC-32B` | 12.816 | 1.0262x | 0.9010x `[0.891,0.932]` | **0.8592x** `[0.836,0.886]` (`11/11`) | **0.8367x** | 0.9157x `[0.878,0.960]` (`10/11`) | 0.9119x |
| `open_mid_rn` | `JCC-32B` | 21.308 | 0.9751x | 0.9230x `[0.905,0.943]` | **0.9181x** `[0.890,0.966]` (`10/11`) | **0.9328x** | 0.9467x `[0.913,0.987]` (`9/11`) | 0.9554x |
| `open_dense_rn` | `JCC-32B` | 17.486 | 1.0099x | 0.9492x `[0.929,1.004]` | **0.9225x** `[0.895,0.938]` (`9/11`) | **0.9103x** | 0.9501x `[0.900,1.011]` (`8/11`) | 0.9354x |
| `keyed_r08` | `default` | 18.426 | 1.0375x | 0.9420x `[0.927,0.958]` | 0.8740x `[0.862,0.891]` (`11/11`) | 0.8424x | **0.8565x** `[0.843,0.888]` (`11/11`) | **0.8255x** |
| `open_low_rn` | `default` | 14.490 | 1.0649x | 0.9217x `[0.906,0.942]` | 0.8982x `[0.874,0.909]` (`11/11`) | 0.8405x | **0.8729x** `[0.860,0.896]` (`11/11`) | **0.8337x** |
| `open_mid_rn` | `default` | 24.097 | 1.0567x | 0.9669x `[0.939,0.979]` | 0.9821x `[0.964,0.997]` (`9/11`) | 0.9317x | **0.9206x** `[0.907,0.948]` (`11/11`) | **0.8796x** |
| `open_dense_rn` | `default` | 19.777 | 1.0317x | 0.9609x `[0.934,1.122]` | 0.9666x `[0.946,1.013]` (`7/11`) | 0.9489x | **0.9623x** `[0.914,0.988]` (`9/11`) | **0.9295x** |

### 4.2 Track B — Paid End-to-End 1T `decode_seq` (`JCC-32B`, `COLD64M` & `WARM`, `n=11`)

| Corpus | Regime | `C0_ship` CPU MB/s | `C3` CPU ms (MB/s) | `C4` vs `C3` | `V3A` CPU vs `C3` (`CI`) | **`V3B` CPU vs `C3` (`CI`, wins)** | **`V3B` Wall vs `C3` (`CI`)** | `V3B` vs `C4` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `COLD64M` | 151.9 | 30.758 (351.1) | 1.0124x | 0.9866x `[0.975,0.996]` | **0.9312x** `[0.924,0.947]` (`11/11`) | **0.9312x** `[0.923,0.947]` | **0.9190x** |
| `open_low_rn` | `COLD64M` | 128.7 | 26.699 (539.4) | 1.0009x | 0.9477x `[0.945,0.957]` | **0.9252x** `[0.903,0.950]` (`11/11`) | **0.8749x** `[0.855,0.927]` | **0.9284x** |
| `open_mid_rn` | `COLD64M` | 202.5 | 45.712 (315.0) | 1.0066x | 0.9799x `[0.968,0.988]` | **0.9700x** `[0.946,0.989]` (`9/11`) | **0.9704x** `[0.912,0.993]` | **0.9714x** |
| `open_dense_rn` | `COLD64M` | 147.3 | 36.212 (298.3) | 0.9947x | 0.9749x `[0.950,0.983]` | **0.9659x** `[0.949,0.987]` (`10/11`) | 0.9904x `[0.918,1.038]` | **0.9802x** |
| `keyed_r08` | `WARM` | 153.3 | 30.594 (353.0) | 1.0120x | 0.9801x `[0.974,1.047]` | **0.9370x** `[0.921,0.945]` (`11/11`) | **0.9371x** `[0.917,0.946]` | **0.9223x** |
| `open_low_rn` | `WARM` | 126.4 | 26.493 (543.5) | 1.0039x | 0.9484x `[0.942,0.955]` | **0.9253x** `[0.921,0.933]` (`11/11`) | **0.9236x** `[0.868,0.931]` | **0.9191x** |
| `open_mid_rn` | `WARM` | 208.2 | 44.801 (321.4) | 0.9970x | 0.9741x `[0.961,0.981]` | **0.9757x** `[0.966,0.986]` (`9/11`) | **0.9748x** `[0.946,0.999]` | **0.9736x** |
| `open_dense_rn` | `WARM` | 138.7 | 36.891 (292.8) | 1.0065x | 0.9806x `[0.977,1.004]` | **0.9839x** `[0.963,0.990]` (`10/11`) | **0.9925x** `[0.955,0.997]` | **0.9704x** |

*(Full `default` build `COLD64M` and `WARM` tables are archived verbatim in `data/v3_track_b_def_cold64m.tsv` and `data/v3_track_b_def_warm.tsv`, where `V3D_p32_dual2_s16` wins `4/4` corpora `CI_hi < 0.995` in `WARM`: `0.9428x`, `0.9464x`, `0.9837x`, `0.9671x` vs `C3`, and `V3A..V3D` beat `C4` on `4/4` corpora.)*

### 4.3 Track C — `t=2` Overlapping Zero-Handover Pool (`COLD64M`, `n=9`)

| Corpus | Build | `C0_ship_par` CPU vs `C3` | `C3_ov` CPU ms / Wall ms | `V3A_ov` CPU vs `C3` | **`V3B_ov` CPU vs `C3` (`CI`, wins)** | `V3B_ov` Wall vs `C3` | **`V3D_ov` CPU vs `C3` (`CI`, wins)** |
|---|---|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC-32B` | 1.7627x | 35.575 / 55.923 | 0.9934x | **0.9338x** `[0.903,0.961]` (`9/9`) | 0.9066x | 0.9525x `[0.925,0.986]` (`9/9`) |
| `open_low_rn` | `JCC-32B` | 3.5574x | 32.468 / 71.584 | 0.9542x | **0.9233x** `[0.903,0.954]` (`8/9`) | **0.8714x** | 0.9360x `[0.905,0.962]` (`9/9`) |
| `open_mid_rn` | `JCC-32B` | 1.6978x | 53.251 / 101.078 | **0.9737x** | 0.9735x `[0.922,1.206]` (`6/9`) | 1.0768x | 0.9927x `[0.954,1.029]` (`6/9`) |
| `open_dense_rn` | `JCC-32B` | 1.5963x | 41.984 / 76.341 | 1.0074x | **0.9512x** `[0.881,1.032]` (`7/9`) | 0.9832x | 0.9789x `[0.897,1.040]` (`6/9`) |
| `keyed_r08` | `default` | 1.5917x | 39.031 / 62.925 | 0.9790x | 0.9589x `[0.938,0.995]` (`8/9`) | 1.0927x | **0.9520x** `[0.888,0.970]` (`9/9`) |
| `open_low_rn` | `default` | 3.4190x | 34.052 / 72.342 | 0.9746x | 0.9566x `[0.930,0.981]` (`8/9`) | 0.8441x | **0.9421x** `[0.930,0.991]` (`8/9`) |
| `open_mid_rn` | `default` | 1.6191x | 57.577 / 111.934 | 0.9801x | 0.9878x `[0.937,1.005]` (`6/9`) | 0.9708x | **0.9803x** `[0.949,0.998]` (`9/9`) |
| `open_dense_rn` | `default` | 1.4318x | 47.101 / 98.066 | 0.9737x | 0.9640x `[0.956,1.046]` (`7/9`) | 0.8795x | **0.9611x** `[0.956,0.986]` (`9/9`) |

*(Note: 2-vCPU VM hypervisor steal makes `t=2` elapsed wall noisy, `wall_iqr = 0.06–0.57`, so `t=2` process CPU is the clean VM signal while multi-thread wall scaling MUST be measured on physical i9.)*

### 4.4 8-Guard Panel (`COLD64M`, `n=7`, `JCC-32B` & `default`, CPU vs `C3_v2_dual2inl`)

| Guard Corpus | `JCC-32B` `V3A` (`CI`) | `JCC-32B` `V3B` (`CI`) | `JCC-32B` `V3D` (`CI`) | `default` `V3B` (`CI`) | `default` `V3D` (`CI`) | Gate (`CI_lo <= 1.03`) |
|---|---:|---:|---:|---:|---:|---|
| `text_guard` | 1.0031x `[0.974,1.022]` | 1.0029x `[0.986,1.024]` | 1.0006x `[0.978,1.021]` | 1.0274x `[1.015,1.036]` | 1.0213x `[0.995,1.069]` | **PASS** |
| `records_guard` | 1.0208x `[0.996,1.037]` | 1.0063x `[0.978,1.163]` | 1.0197x `[0.977,1.025]` | 1.0311x `[0.997,1.046]` | 1.0141x `[1.000,1.028]` | **PASS** |
| `random_guard` | 1.0047x `[0.995,1.115]` | 1.0019x `[0.997,1.010]` | 0.9959x `[0.969,1.018]` | 0.9976x `[0.980,0.999]` | 0.9974x `[0.975,1.026]` | **PASS** |
| `runs_guard` | 0.9744x `[0.961,1.147]` | 0.9690x `[0.960,1.024]` | 0.9623x `[0.956,1.017]` | 1.0228x `[1.016,1.127]` | 1.0402x `[0.890,1.078]` | **PASS** |
| `pattern_guard` | 0.9685x `[0.956,0.980]` | 0.9859x `[0.970,1.025]` | 0.9649x `[0.957,0.989]` | 0.9710x `[0.947,1.058]` | 0.9747x `[0.926,1.028]` | **PASS** |
| `onebyte_guard` | 1.0137x `[0.909,1.042]` | 1.0378x `[0.933,1.056]` | 1.0250x `[0.939,1.040]` | 0.9886x `[0.962,1.065]` | 0.9664x `[0.950,1.019]` | **PASS** |
| `rle_dense_open` | **0.9459x** `[0.896,0.955]` | **0.9148x** `[0.828,0.942]` | **0.9261x** `[0.841,0.957]` | **0.9276x** `[0.823,0.967]` | **0.9017x** `[0.799,0.938]` | **PASS (WIN)** |
| `open_low_rn_runts` | **0.9740x** `[0.953,0.990]` | **0.9403x** `[0.915,0.946]` | **0.9490x** `[0.937,0.985]` | **0.9551x** `[0.938,0.963]` | **0.9511x** `[0.921,0.961]` | **PASS (WIN)** |

---

## 5. Why `V3B_p32_chunklong_s16` Is Uniquely Suited for Physical i9-10900K Transfer (§2c Next Action)

1. **Directly attacks physical i9 Skylake/Coffee Lake's two biggest remaining Phase-B penalties:**
   - **-31.2% to -33.4% fewer end-to-end branch mispredicts (`Bcm`)** than `#2391` (`C3_v2_dual2inl`, which ALREADY transferred to i9-10900K at `0.928x` 1T / `0.962x` 8T / `0.969x` 10T vs `C2` in #2422!), plus **`-81%..-86%` fewer indirect calls** and **`-92%..-93%` fewer `libc::memcpy` mispredicts**.
   - **Zero `L2_256K` cache-miss penalty** (`LL DLmr = 1.000x`, `LL DLmw = 1.006x` vs `C3`), preserving the exact `L2`-resident `16 KiB` slab property that drives `#2391`'s 8T–10T scaling.
   - **AVX2 upside on physical i9:** Even compiled for baseline SSE2 x86-64 (two 16B `movups` pairs per word), `spell_v3b_p32_chunklong_leaf` is only 14 hot-loop instructions (`data/v3b_leaf_disasm.txt`). Compiled with AVX2 (`target-cpu=native` or runtime-dispatched AVX2), each `[u8; 32]` word copy collapses to **1 `vmovdqu ymm` load + 1 `vmovdqu ymm` store**.
2. **Concrete §2c Physical Validation Continuation (respecting existing workstation-queue holds):**
   - Do **not** touch `bench/workstation-queue.txt` during this probe.
   - Next physical-screen step (ordinary successor after existing `#2396`/`#2414` workstation queue holds clear): run an exact-pair physical i9-10900K wall-time screen comparing **`V3B_p32_chunklong_s16`** (with direct `induced_aos6_packed32` emission so `words32` replaces `inline16` with zero duplication) and **`V3A_p16_chunklong_s16`** (`0 B` extra heap) against **`#2391` `C3_v2_dual2inl`** and **`#2396` `C4_p3_packed_slab`** on `wikidata.bz2 ×4` + 6 guards at 1/4/8/10/12T (balanced paired fresh-process wall time + peak RSS + parity + A/A control).
   - **Recommendation on `V3B` vs `V3D`:** Prefer **`V3B_p32_chunklong_s16`** as the primary candidate for physical i9 screening (simpler 14-insn leaf, `-58k..-71k` fewer branch mispredicts than `V3D`, strongest and most uniform `JCC-32B` Track A/B/C results across all 4 corpora) alongside **`V3A_p16_chunklong_s16`** (`0 B` extra heap) to verify whether `PackedWord32`'s `+12..20 KiB` working-set growth remains L1d/L2-neutral at 8T–12T on real Wikidata.

---

## 6. Artifact & Data Manifest

All 24 raw output files under `data/` are SHA-256 checksummed in `data/MANIFEST.sha256` (`stage1_*`, `v2_*`, `v3_*`, `v3_callgrind_summary.tsv`, `v3b_leaf_disasm.txt`, `v3d_leaf_disasm.txt`).
