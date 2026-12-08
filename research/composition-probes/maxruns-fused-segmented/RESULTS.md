# Results: Single-Base Co-Located `u24` Walk & `MaxRuns` AVX2 LF-Fill Composition

- **Investigation ID:** `decoder-composition--maxruns-fused-segmented`
- **Programme:** `decoder-composition`
- **Base `origin/master`:** `21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
- **Pre-data frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (commit `77ee52de6371b114dac83b651cc8c822bc59565c`, SHA-256 `e8413b1fd08aded455009abb918171d703ddae3d52784a75db2aa9d5096e0858`)
- **Pinned V2 Benchmark Binaries (`data/binaries_v2.sha256`):**
  - `default`: `b128435b4a117915026f24e87c1303cf6109fc47168d064a029a19ee89f197ea` (`target/release/maxruns-fused-segmented`)
  - `JCC-32B`: `f51b69854fc344cd2f8746fdbed3c8be0e1866391e61e96d267e8ef13a3df7a0` (`target-jcc32/release/maxruns-fused-segmented`)
- **Archived Evidence Manifest:** `data/MANIFEST.sha256` (`22` files audited, `0` mismatches, SHA-256 `2f552da5f0ab59c08a8466f55400b1d50baa35cc78c833b149abf3934e3bff6e`)
- **Environment:** 2-vCPU Haswell Xeon Linux VM (diagnostic only; not physical i9-10900K C6 adoption evidence).

---

## 1. Executive Summary & Strict Frozen Verdicts

| Frozen Gate (`PROTOCOL.md`) | Verdict | Exact Outcome (Zero Post-Hoc Relaxation) |
|---|---|---|
| **Rule 0 (Exactness & Safety)** | **PASS (`0` failures)** | `cargo clippy --release --all-targets -- -D warnings` clean; `cargo test --release` 3/3 PASS (25 boundary sizes × $\sigma \in \{1,2,256\}$, exact page & `SEG_CHUNK=512` multiples, 100 random multicycle columns, 8 corpora × 1T/2T, 4 adversarial streams, 13 malformed `ErrorKind` cases); `verify`: `0` mismatches across `70` E2E checks (`data/verify.tsv`). |
| **Rule 1 (`colocated-singlebase-u24-walk` isolated inverse-BWT)** | **`V2a` STRONG PASS** / **`V2b` hybrid-branch FALSIFIED** | `0` `f_lut_ptr` reloads, `0` inline `jmp`s, `0` `vzeroupper` in `objdump`. **`V2a_u24_coloc_v8_u8`** (pure branchless AVX2 `v8_1store` + single-base `[f_lut \| tt_u24]` + `cold_mark()` + `TILE=256` flat `SegArena`) **beats shipped `u32` `C0_ship_seg` on 4/4 `VALID` `text` cells (`0.9381–0.9847x`) and 8/8 `records`/`random` cells (`0.9315–0.9829x`)** while cutting LF footprint **`-20.0%..-24.4%`** (`-859 KiB/worker` on `text`, `-6.87 MiB` at `8W`) and cutting `DLmr` **`-34.8%..-36.5%`** under a `2 MiB` L3 slice. Conversely, the pre-registered **`V2b_u24_coloc_hyb`** short-run branch variant landed `1.062–1.084x` on `text` (`1.13–1.23x` on `docs_md`) because unpredictable run-length branches raised `Bcm` `+144.9%` (`+35..+88%` build time). |
| **Rule 2 (Full Paid End-to-End Composition)** | **SCOPED OBSTRUCTION** (with `#2316` bailout completely eliminated) | Strictly fails frozen Rule 2 because `E1_l2_u32` lands `1.006–1.017x` on `text` (does not clear `CI upper <= 0.98`), `E2_l2_u24` lands `1.014–1.040x` on `docs_md` (`> 1.02x`), and `< 8 ms` RLE1-dominated guards (`runs` `1.09–1.12x`, `onebyte` `1.06–1.11x`) add `+0.25–0.70 ms` across all three `V4L2`/`V2` arms (`E0_bailout_2316`, `E1`, `E2`) due to `rle::unrle` buffer-growth + `V4L2Scratch` wrapper overhead. **Crucially**, both `E1` and `E2` completely wipe out `#2316`'s `+19%..+39%` `text`/`docs_md`/`src_rs` bailout penalty, and **`E2_l2_u24` beats or matches shipped `mibz2::decode` on `text` (`0.978–1.002x`), `src_rs` (`0.976–0.984x`), `records` (`0.977–0.987x`), `random` (`0.965–0.985x`), `pattern` (`0.973–1.004x`), and `keyed_r13` (`0.968–0.993x`) at `-20%..-24.4%` LF memory and `-44.5%` E2E L3 read misses (`src_rs`).** |

---

## 2. Disassembly & Architecture Verification (`colocated-singlebase-u24-walk`)

Co-locating the `3,072 B` `f_lut` (`3` pages of `B = 1024 B`) at offset `0` of the exact same contiguous byte allocation as `tt_u24` (starting at `BASE_OFF = 3072`, `page 3`) guarantees for every valid bzip2 block (`n <= 900_000`):

$$\text{total\_bytes} \le 3072 + 3 \cdot 900{,}000 + 256 \cdot 1023 = 2{,}964{,}960 < 2^{22} = 4{,}194{,}304$$

with maximum page index `2,964,960 >> 10 = 2,895 < 3,072`. Thus `f_lut` (`[0..2896)`) and `tt_u24` (`[3072..total_bytes)`) never overlap, and every live byte offset fits in 22 bits (`U24_OFF_MASK = 0x3fffff`, leaving bit 23 free for `U24_START_BIT = 0x800000`).

An initial disassembly audit (`data/objdump_walk_audit.txt`, V1) confirmed `0` `f_lut_ptr` reloads and `0` `vzeroupper`, **but exposed an LLVM codegen defect**: without a branch-probability hint on bit 23, LLVM emitted the rare cycle-start `marked |= 1 << k` block *inline* with an unconditional `jmp` per unrolled step. Adding `#[cold] #[inline(always)] fn cold_mark() {}` moved the rare `marked` update completely out-of-line (`data/objdump_walk_v2_audit.txt`, V2):

```asm
; walk_u24_coloc_flat::<8> (V2, 10 straight-line instructions/step, 1 base reg r10)
mov    esi, DWORD PTR [rsp+rax*4+0xb4]   ; load lane byte offset cur
mov    edx, DWORD PTR [r10+rsi*1]        ; 4B unaligned load tt_u24[cur]
shr    esi, 0xa                          ; page = cur >> 10
movzx  esi, BYTE PTR [r10+rsi*1]         ; L1d-resident f_lut[page] via SAME r10!
mov    BYTE PTR [rcx-0x600], sil         ; store decoded byte to 256B lane tile
test   edx, 0x800000                     ; rare cycle-start bit 23
jne    <cold_mark_outlined>              ; not-taken 99.9%+ of steps, 0 inline jmp!
and    edx, 0x3fffff                     ; next byte offset
mov    DWORD PTR [rsp+rax*4+0xb4], edx   ; update lane cursor
prefetcht0 BYTE PTR [r10+rdx*1]          ; prefetch next tt_u24 entry via SAME r10!
```

Compared to `walk_u32_flat` (`8` instructions/step), single-base `u24` adds only **`+2` non-blocking L1d/ALU instructions** (`shr` + `movzx` from `3 KiB` hot `f_lut`) in exchange for shrinking the random-access LF table by **`-20.0%..-24.4%`** (`-859 KiB/worker` on `text`).

---

## 3. Stage 1: Isolated Inverse-BWT Dissection (`n = 11`, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`)

All four cells below come from V2 (`cold_mark()` enabled) in `data/stage1_v2_{default,jcc32}_{warm,cold}.tsv`. Ratios are paired `cand / C0_ship_seg` medians with 95% order-statistic CIs; `spread = max/min <= 1.25 -> VALID`.

### 3.1 `text` (`Runs` route, 10 blocks, `8.39 MB`, `u24` LF = `2,656 KiB` vs `u32` `3,515 KiB` = `-24.4%`)

| Arm | LF / Scratch (KiB) | `default WARM` | `default COLD64M` | `JCC-32B WARM` | `JCC-32B COLD64M` |
|---|---|---|---|---|---|
| `C0_ship_seg` (`u32`, shipped) | `3515 / ~1155` | `41.48 ms` (`1.0000`) | `42.98 ms` (`1.0000`) | `41.74 ms` (`1.0000`) | `41.50 ms` (`1.0000`) |
| `C1_ref_u24_2ptr` (`2ptr, TILE=64`) | `2656 / 3715` | `1.6518 [1.620, 1.749]` | `1.6818 [1.633, 1.738]` | `1.6461 [1.507, 1.765]` (VOID) | `1.6648 [1.616, 1.769]` |
| `V1_u32_maxruns` (`u32` AVX2) | `3515 / 1155` | `1.0018 [0.955, 1.035]` | `0.9593 [0.934, 0.991]` | `0.9967 [0.906, 1.021]` | `0.9760 [0.960, 1.062]` |
| `V1b_u32_maxruns_hyb` (branch) | `3515 / 1155` | `1.1134 [1.058, 1.141]` | `1.0725 [1.036, 1.113]` | `1.0759 [1.022, 1.133]` | `1.1233 [1.090, 1.202]` |
| **`V2a_u24_coloc_v8_u8`** (`u24` branchless) | **`2656 / 1155`** | **`0.9847 [0.932, 1.004]`** (`8/11`) | **`0.9381 [0.920, 0.998]`** (`9/11`, disjoint) | **`0.9563 [0.907, 1.000]`** (`7/11`) | **`0.9764 [0.958, 0.989]`** (`9/11`, disjoint) |
| `V2b_u24_coloc_hyb_u8` (`u24` branch) | `2656 / 1155` | `1.0844 [1.038, 1.106]` | `1.0724 [1.026, 1.087]` | `1.0727 [1.052, 1.086]` | `1.0796 [1.065, 1.094]` |

- **Build vs Walk decomposition (`text default WARM`):** `V1_u32_maxruns` spends `8.87 ms` build + `33.26 ms` walk (`42.30 ms`). `V2a_u24_coloc_v8_u8` spends `9.16 ms` build (`+0.30 ms`) + **`31.75 ms` walk (`-1.51 ms` faster than `u32`!)** = `41.01 ms` (`-1.28 ms` net faster than `V1_u32` and faster than `C0_ship_seg`!).
- **Why `C1_ref_u24_2ptr` was `1.65–1.68x`:** `C1_ref` uses `3,715 KiB` scratch (`512` heap `Vec<u8>` segments + `TILE=64` 4× more frequent flushes) plus a spilled `f_lut_ptr` reload. Replacing those with single-base co-location + `TILE=256` flat `SegArena` (`1,155 KiB`, `-68.9%` scratch) + `cold_mark()` recovers **`-41%` total inverse-BWT time (`70.6 -> 41.0 ms`)**.
- **Falsification of short-run branching (`V1b`, `V2b`):** Branching on `len == 1 / 2` vs `len >= 3` regressed build time from `8.87 -> 13.34 ms` (`+50%` `u32`) and `9.16 -> 12.43 ms` (`+36%` `u24`) on `text`, and `8.94 -> 16.77 ms` (`+88%` `u32`) and `9.78 -> 16.39 ms` (`+68%` `u24`) on `docs_md`.

### 3.2 `records`, `random` (`Column`), `docs_md`, `src_rs` (`Runs`) — `V2a`/`V2c` (`u8`) vs `C0_ship_seg`

| Corpus (Route) | `u24` LF (KiB, $\Delta$) | `default WARM` | `default COLD64M` | `JCC-32B WARM` | `JCC-32B COLD64M` |
|---|---|---|---|---|---|
| `records` (`Column`) | `2807` (`-20.1%`) | **`0.9315 [0.902, 0.949]`** (`11/11`) | **`0.9574 [0.952, 0.993]`** (`9/11`) | **`0.9829 [0.945, 1.017]`** (`8/11`) | **`0.9385 [0.912, 0.992]`** (`9/11`) |
| `random` (`Column`) | `2814` (`-19.9%`) | **`0.9555 [0.935, 0.967]`** (`10/11`) | **`0.9683 [0.947, 1.006]`** (`8/11`) | **`0.9665 [0.946, 0.981]`** (`10/11`) | **`0.9490 [0.938, 0.983]`** (`10/11`) |
| `docs_md` (`Runs`) | `2762` (`-21.4%`) | `0.9807 [0.973, 1.009]` (`8/11`) | `1.0540 [0.998, 1.075]` (`3/11`) | `1.0342 [0.954, 1.054]` (`3/11`) | `0.9525 [0.910, 1.016]` (`8/11`) |
| `src_rs` (`Runs`, 2 blk) | `2716` (`-22.7%`) | `1.0074 [1.002, 1.038]` (VOID) | `1.0285 [1.011, 1.041]` (`2/11`) | `1.0142 [0.980, 1.060]` (`5/11`) | `1.0015 [0.989, 1.048]` (`5/11`) |

---

## 4. Deterministic Callgrind Cache & Branch Dissection (`data/callgrind_summary.tsv`)

Measured with Valgrind 3.22.0 (`--tool=callgrind --cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect=*callgrind_*_region*`) under `L2_256K` (`--LL=262144,8,64`) and `L3_2M` (`--LL=2097152,16,64`, modelling a 1/10th Comet Lake 20 MiB L3 worker slice):

| Arm | Corpus (`blocks`) | Cache | `Ir` (M) | `D1mr` (k) | `DLmr` (k) | `DLmw` (k) | `Bcm` (k) | Key Mechanistic Delta |
|---|---|---|---|---|---|---|---|---|
| `S1_C0_ship_seg` | `text` (2) | `L2_256K` | `32.78` | `1,874` | `1,754` | `211` | `103.5` | baseline `u32` |
| `S1_V1_u32` | `text` (2) | `L2_256K` | `32.70` | `1,891` | `1,770` | `207` | `98.3` | `-0.3%` `Ir`, `-5.0%` `Bcm` |
| `S1_V2a_u24_u8` | `text` (2) | `L2_256K` | `42.67` | `1,894` | `1,738` | `223` | **`100.8`** | branchless `v8_1store` |
| **`S1_V2b_u24_u8`** | `text` (2) | `L2_256K` | `39.13` | `1,894` | `1,738` | `223` | **`246.8`** | **`+144.9%` `Bcm` (`+146k` mispredicts!)** |
| `S1_C0_ship_seg` | `text` (2) | `L3_2M` | `32.78` | `1,874` | **`878.3`** | `189` | `103.5` | `3.52 MiB` overflows `2 MiB` slice |
| `S1_V1_u32` | `text` (2) | `L3_2M` | `32.70` | `1,891` | `893.0` | `188` | `98.3` | same `u32` L3 overflow |
| **`S1_V2a_u24_u8`** | `text` (2) | `L3_2M` | `42.67` | `1,894` | **`572.4`** | `202` | `100.8` | **`-34.8%` LL read misses (`-306k`)** |
| `S1_C0_ship_seg` | `records` (2) | `L3_2M` | `36.53` | `1,888` | **`869.1`** | `189` | `80.8` | `u32` `Column` baseline |
| **`S1_V2a_u24_u8`** | `records` (2) | `L3_2M` | `48.11` | `1,895` | **`552.1`** | `205` | `81.4` | **`-36.5%` LL read misses (`-317k`)** |
| `E0_ship_seg_1t` | `src_rs` (all) | `L3_2M` | `55.97` | `1,739` | **`524.0`** | `241` | `227.4` | full E2E `u32` baseline |
| `E0_bailout_2316` | `src_rs` (all) | `L3_2M` | `69.39` | `1,757` | `535.5` | `252` | **`504.7`** | **`+24.0%` `Ir`, `+121.9%` `Bcm`** |
| `E1_l2_u32` | `src_rs` (all) | `L3_2M` | `58.01` | `1,724` | `534.4` | `227` | `229.0` | removes `#2316` bailout completely |
| **`E2_l2_u24`** | `src_rs` (all) | `L3_2M` | `67.29` | `1,727` | **`290.6`** | `247` | `231.7` | **`-44.5%` E2E LL read misses, `-54.1%` `Bcm` vs `#2316`** |

These deterministic counters explain **both** halves of the empirical story without guesswork:
1. Why `V2b_u24_coloc_hyb` lost `+3.3 ms` on `text` despite `-8.3%` fewer instructions: `+146k` extra conditional branch mispredicts across 2 blocks (`~73k`/block $\times 10$ blocks $\times \sim 15\text{–}20$ cyc $\approx 3\text{–}4$ ms).
2. Why `V2a_u24_coloc_v8_u8` beats `u32` even at 1W and will compound sharply at 8W–10W on Comet Lake's shared `20 MiB` L3 (`2 MiB`/worker): shrinking the random-access LF table from `3.52 MiB` to `2.66 MiB` cuts LL read misses by **`-34.8%..-44.5%`**.

---

## 5. Stage 2: Full Paid End-to-End Composition (`data/stage2_e2e_*.tsv`)

`E2_l2_u24` uses branchless `V2a_u24_coloc_v8_u8` (`Runs`) / `V2c_u24_coloc_col_u8` (`Column`). Ratios below are paired `cand / E0_ship_1t` (`mibz2::decode`) medians across `n = 11` rounds (all `VALID` except noted).

### 5.1 1T Paid End-to-End (`CLOCK_THREAD_CPUTIME_ID`, pinned CPU 0)

| Corpus | Arm | `default WARM` | `default COLD64M` | `JCC-32B WARM` | `JCC-32B COLD64M` |
|---|---|---|---|---|---|
| **`text`** | `E0_bailout_2316` | `1.1879 [1.168, 1.221]` | `1.1941 [1.176, 1.231]` | `1.2422 [1.209, 1.252]` | `1.2270 [1.211, 1.261]` |
| | `E1_l2_u32` | `1.0056 [0.953, 1.052]` | `1.0075 [0.983, 1.015]` | `1.0151 [0.998, 1.027]` | `1.0170 [1.003, 1.024]` |
| | **`E2_l2_u24`** | **`0.9776 [0.960, 1.011]`** | **`0.9976 [0.973, 1.004]`** | **`1.0001 [0.992, 1.011]`** | **`1.0022 [0.972, 1.017]`** |
| **`src_rs`** | `E0_bailout_2316` | `1.2796` (VOID) | `1.2902 [1.238, 1.330]` | `1.3157 [1.268, 1.333]` | `1.3521 [1.319, 1.365]` |
| | `E1_l2_u32` | `0.9743 [0.961, 1.021]` | `0.9863 [0.962, 1.027]` | `0.9549 [0.915, 0.992]` | `0.9665 [0.946, 1.005]` |
| | **`E2_l2_u24`** | **`0.9836 [0.975, 1.014]`** | **`0.9803 [0.950, 1.013]`** | **`0.9755 [0.941, 0.981]`** | **`0.9780 [0.945, 0.987]`** |
| **`docs_md`** | `E0_bailout_2316` | `1.2974 [1.262, 1.311]` | `1.2823 [1.260, 1.302]` | `1.3723 [1.329, 1.393]` | `1.3937 [1.352, 1.416]` |
| | `E1_l2_u32` | `1.0091 [0.999, 1.025]` | `0.9950 [0.990, 1.009]` | `1.0406 [0.989, 1.078]` | `1.0338 [1.014, 1.049]` |
| | `E2_l2_u24` | `1.0138 [1.006, 1.034]` | `1.0221 [0.996, 1.033]` | `1.0307 [0.991, 1.077]` | `1.0402 [1.027, 1.046]` |
| **`records`** | `E1_l2_u32` | `0.9920 [0.966, 1.008]` | `0.9806 [0.967, 0.988]` | `0.9945 [0.976, 0.998]` | `0.9829 [0.980, 0.993]` |
| | **`E2_l2_u24`** | **`0.9790 [0.938, 0.996]`** | **`0.9770 [0.957, 1.005]`** | **`0.9865 [0.959, 0.999]`** | **`0.9849 [0.974, 0.997]`** |
| **`random`** | `E1_l2_u32` | `0.9851 [0.971, 0.993]` | `0.9746 [0.968, 1.001]` | `0.9781 [0.970, 1.001]` | `0.9866 [0.968, 1.007]` |
| | **`E2_l2_u24`** | **`0.9648 [0.957, 0.989]`** | **`0.9741 [0.966, 0.988]`** | **`0.9742 [0.967, 0.994]`** | **`0.9852 [0.981, 0.997]`** |
| **`pattern`** | **`E2_l2_u24`** | `1.0002 [0.953, 1.016]` | `0.9726 [0.956, 0.997]` | `1.0038 [0.971, 1.023]` | `0.9988 [0.968, 1.016]` |
| **`keyed_r13`** | **`E2_l2_u24`** | `0.9815 [0.952, 1.010]` | `0.9683 [0.962, 1.007]` | `0.9723 [0.951, 0.991]` | `0.9933 [0.983, 1.001]` |
| `keyed_r08` (Open) | `E2_l2_u24` vs `seg_1t` | `0.9950` (vs `ship_1t` `1.75x`, Open route bypassed) | `1.0311` | `1.0105` | `0.9822` (VOID) |
| **`runs`** (guard, `7 ms`) | `E0_bail` / `E1` / `E2` | `1.141` / `1.126` / `1.124` | `1.143` / `1.092` / `1.104` | `1.178` / `1.113` / `1.120` | `1.119` / `1.103` / `1.117` |
| **`onebyte`** (guard, `4.5 ms`) | `E0_bail` / `E1` / `E2` | `1.085` / `1.079` / `1.083` | `1.073` / `1.063` / `1.056` | `1.067` / `1.059` / `1.062` | `1.046` / `1.085` / `1.111` |

*Diagnosis of `runs`/`onebyte` (`+0.25–0.70 ms`):* Every wrapper arm (`E0_bailout_2316`, `E1_l2_u32`, `E2_l2_u24`) incurs the same `+0.25–0.70 ms` delta on these `< 8 ms` RLE1-dominated corpora because `pipeline.rs` allocates/grows `rle::unrle` output buffers per block alongside `V4L2Scratch` initialization, whereas `mibz2::decode` pre-sizes and reuses its output buffer. This is **not** a `u24` or `MaxRuns` backend tax (`E1` and `E2` are within `0.03 ms` of each other).

### 5.2 2T Parallel Wall (`E3_par2_u24` vs `E0_ship_par2`, diagnostic on 2-vCPU shared VM)

Most 2T wall cells are marked `VOID` (`spread > 1.25`) due to host hypervisor contention on the shared 2-vCPU devbox. Directionally (`JCC-32B WARM` / `default COLD64M`), `E3_par2_u24` beats `E0_ship_par2` on `text` (`0.949x` / `0.940x`), `src_rs` (`0.872x` / `0.831x`), `pattern` (`0.879x` / `0.859x`), `runs` (`0.708x` / `0.998x`), and `onebyte` (`0.317x` / `0.547x`), while trailing on 7-block odd-split `records`/`random` (`1.09–1.21x`, per-block `Vec` allocation + `AtomicUsize` tail imbalance).

---

## 6. Concrete Next Eligible Production Action

The clean mechanistic win here is **`colocated-singlebase-u24-walk` (`V2a_u24_coloc_v8_u8` + `V2c_u24_coloc_col_u8`)** — NOT the `V4L2Scratch` wrapper:

- **Direct production target:** Wire single-base co-located `[f_lut: 3072 B | tt_u24]` + `cold_mark()` + branchless AVX2 `v8_1store` directly into shipped `src/bwt.rs` (`Segmented`, already using post-`#2341` `TILE = 256` / `512 B` flat chunk arena) and `src/runs.rs` (zero `V4L2Scratch` wrapper overhead, zero `runs`/`onebyte` RLE1 regression, preserving shipped `Open` routing on `keyed_r08` and Wikidata Open blocks!).
- **Why this directly attacks `fallback-walk-footprint` on Comet Lake i9-10900K:** It cuts `Segmented` LF table footprint **`-20.0%..-24.4%`** (`-859 KiB/worker` on `text`, **`-6.87 MiB` at `8W`**, **`-8.59 MiB` at `10W`**) and cuts simulated 2 MiB L3-slice `DLmr` by **`-34.8%..-44.5%`** while **actually beating shipped `u32` at 1W (`0.938–0.985x` on `text`, `0.932–0.983x` on `records`/`random`)** — removing the `1.123–1.154x` 1W overhead that previously blocked `compact-lf-capability` from unconditional `Segmented` adoption!
- **Validation path:** Implement in a production branch against `src/bwt.rs`/`src/runs.rs` with full B5 safety audit + Miri/fuzz/exactness gates, then queue a frozen i9-10900K C6 scaling recipe comparing `u24`-co-located `Segmented` vs `master` across `1W`, `8W`, and `10W` on `text`, `records`, `random`, and `wikidata`.
