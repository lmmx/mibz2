# Zero-`lens` Pure-Leaf `PackedWord16` + Dense-Anchor Two-Tier `CO-L1RC` & `DirectOutSlab` Dissection

- **Claim / Investigation:** `decoder-composition--packed-word-direct-slab-open` (programme `decoder-composition`)
- **Mechanisms:** `packed-word16-zero-lens-batch4-spell`, `direct-out-zerocopy-quadfree-slab-rle-crc`
- **Base (`origin/master`):** `bed8788dfcf4a598cba8d37fb10114876327a96e`
- **Frozen Pre-Data Registration (`registration.md`):** commit `b27c39ededf8c40d75a19415c004a82c890f26a5` (`sha256: 08604cd220aa6f384f52a0cc3fa2442dd68d580cbda068e29d3b9929980392da`)
- **Frozen V2 Implementation:** commit `adc9b51d9cc1d4078147a3eb68ff16cc632d5629`
- **Frozen Release Binaries (`data/v2_binaries.sha256`):**
  - `default`: `a068fa27bcd1b9ef87222eb28a9de71549810c27ca7a55e8220ab191362a0123`
  - `JCC-32B`: `a12b7452078fb999590c96378a8d14f9b16df174564564b73a3c9b6db2977898`
- **Draws on:** `cycle-ordered-slab-simd-open@72af68ae`, `wide-overlaid-pipelined-open@72af68ae`, `openlf-decoupled-overlaid@72af68ae`, `fused-scan-mtf@72af68ae`

## Executive Summary

This bounded investigation designed, falsified, rescued, and dissected two new mechanisms atop `#2378`'s cycle-ordered slab-SIMD Open decoder (`CO-L1RC`, `#![forbid(unsafe_code)]` across 100% of the decoder library):

1. **Mechanism 1 (`PackedWord16`, rescued in V2 as pure-leaf `spell_packed_leaf` + inline non-crossing `LONG`):** eliminates `lens: Vec<u8>` (`0.0 KiB` heap, `100%` removed) by packing word length `1..=15` (or `LONG = 0xFF`, spilling exact `len == 16` into `spelling` at `0.15%–2.17%` of words) into byte 15 of aligned `[u8; 16]` dictionary entries (`PackedWord16`). V1's monolithic 4-wide unrolled `BatchSpell4` regressed Track A (`+0.7%..+12.3%` vs `C2`) due to `873 insns / 240 rsp` register spills and ~4× amplified `LONG` trips. Rescuing it in V2 as a **39-instruction, 0-stack-spill, 0-`vzeroupper` pure leaf** (`spell_packed_leaf::<8192/16384>`) paired with **dense anchors (`S = 32, 64`, `0 B` extra slab memory)** and **two-tier `chase_batch::<12>` -> `chase_batch::<4>`** cuts Phase-B `spell` exclusive `Ir` **`-25.4%..-29.2%`**, cuts Phase-A `chase` exclusive `Ir` **`-33.5%..-36.2%`**, cuts total end-to-end `Ir` **`-11.2%..-12.4%`** vs `#2378` `C2_co12_s16_s8` (collapsing `CO-L1RC`'s `+17.4%..+21.0%` `Ir` gap vs `C1_v2b_w4` down to `+3.9%..+6.3%`), and delivers **`-14.6%..-20.8%`** Track A CPU (`-21.8%..-27.3%` vs `C1`) and **`-8.0%..-11.6%`** paid end-to-end 1T CPU vs `C2` (`1.046 GB/s` 1T on `keyed_r08`, `2.46×` shipped `BzReader`).
2. **Mechanism 2 (`DirectOutSlab`, `A3_direct_out_s16` — Clean Scoped Obstruction):** spelling directly into `8–16 KiB` windows of `out` to skip `rle::unrle` on quad-free windows (`71.6%` on `keyed_r13`, `80.3%` on `open_mid_rn`, `0.0%` on `keyed_r08`/`open_low_rn`/`rle_dense_open`) is **mechanistically falsified** under `#![forbid(unsafe_code)]`: it inflates total `Ir` **`+13.6%..+19.6%`**, Track A CPU **`+13.3%..+21.6%`**, and Track B CPU **`+8.7%..+12.8%`** vs `C2` for three measured causes (`13.8M–18.2M` baseline-SSE2 `find_first_quad` `Ir` > `8.8M–9.0M` runtime-dispatched AVX2 `unrle_avx2_2load` `Ir`; `+23M..+31M` `__memset_avx2_unaligned_erms` `Ir` from `out.truncate` invalidating initialized length; and loss of L1d-pinned `arena.slab` addressing).

### Verdict Against Frozen Decision Rules (`registration.md`)

| Rule | Criterion | Verdict | Exact Summary |
|---|---|---|---|
| **Rule 0** | Safety & exactness | **PASS** | `#![forbid(unsafe_code)]` across 100% of decoder library; `cargo fmt --check` & `cargo clippy --release --all-targets -- -D warnings` clean; `10/10` release unit tests (exhaustive binary $n=1..=8$, ternary $n=1..=5$, `DirectOutSlab` RLE1 boundary/`c==count`/`RunUnfinished`, `len==16` spill, `rle_dense_open`, chimeric, `alpha==258`, `multistream_4x`, `false_magic_8x`, `13/13` malformed `ErrorKind` parity); `VERIFY_PASS: 0 mismatches across 12 corpora (196 checks)` on both `default` and `JCC-32B`. |
| **Rule 1** | Callgrind `Ir` & `L3_2M` | **PARTIAL PASS** | **Composed `P3`/`P2` PASS 4/4:** total `Ir` **`-11.2%, -12.4%, -12.1%, -12.1%`** (`P4`: `-12.3%`) vs `C2` (crushes `>= 8%` 4/4) with `L3_2M DLmr <= 1.02x C2` on **4/4** (`P2`: `0.999x, 1.010x, 1.003x, 0.975x`; `P3`: `0.999x, 1.020x, 1.005x, 0.978x`) and `-64.5%..-89.9%` `L3_2M DLmw` vs `C1`. **`A2` PARTIAL:** `lens` heap `0.0 KiB` (`100%`), Phase-B `spell` exclusive `Ir` **`-25.4%..-29.2%`** (short of single-arm `>= 35%`). **`A3` FAIL (scoped obstruction):** `rle+crc` `Ir` `+2.4%..+62.0%`, total `Ir` `+13.6%..+19.6%`. |
| **Rule 2** | Paid CPU (`n=11`, pinned CPU 0) | **STRONG PARTIAL PASS** | **Track A (`JCC-32B COLD64M`, 4/4 `VALID`) FULL PASS:** `P2`/`P3` beat `C2` disjointly **4/4** (`0.8015x–0.8650x`, `43/44` wins; `P4` `44/44`) and hit **`<= 0.80x` vs `C1` on 4/4** (`0.7273x–0.7822x`). **Track B vs `C2` FULL PASS (both builds):** `P1` wins **`44/44` (`0.892x–0.917x`)** in `JCC-32B` and **`44/44` (`0.896x–0.913x`)** in `default`, flipping `#2378`'s `default` `keyed_r13`/`open_mid_rn` `+5.3%..+5.9%` losses into `-5.4%..-6.0%` wins. **Track B vs `C1` (`CI_hi <= 0.900` on `>= 3/4` in both builds) PARTIAL:** wins disjointly **4/4 in both builds** (`P1` `44/44` JCC, `43/44` def), hitting strict `CI_hi <= 0.900` on `2/4` in `JCC-32B` (`keyed_r08` `0.857`, `open_low_rn` `0.899`; `keyed_r13` `0.9047` borderline) and `1/4` in `default` (`keyed_r08` `0.897`; `0.911–0.964` on remaining 3). |
| **Rule 3** | 8 Guards & `t=2` Parallel | **PARTIAL PASS** | **8/8 Guards (`COLD64M`, both builds): PASS** (`0` `VALID` regressions `CI_lo > 1.030` vs `C2`; `pattern` **`3.043 GB/s`**, `open_low_rn_runts` **`0.880x C1 / 0.910x C2`**, `rle_dense_open` rescued from `C2`'s `1.121x C1` to **`0.965x–0.980x C1 / 0.876x–0.879x C2`**). **Track C (`t=2` `SafeF4`): FULL PASS 4/4** (`P2`/`P3` beat `mibz2::decode_parallel(2)` **`1.72×–3.60×`** in `JCC-32B` and `1.48×–3.17×` in `default`, hitting **`1.144 GB/s`** on `keyed_r08` and beating `C2` `-7.0%..-10.4%`). **`text <= 0.960` clause NOT MET:** neutral (`0.993–1.016x` JCC, `0.962–0.990x` def) because `V2MaximalSink(Adaptive)` already routed 100% of `text` blocks to `BlockRoute::Column` at bit 0 for both `C2` and `P*` (`315.07M` vs `315.07M` `Ir`). |

---

## 1. Stage 0 Structural Census & V1 → V2 `objdump` Rescue

### 1.1 Structural Census (`data/v2_census.tsv` & `data/stage0_census.tsv`)

| Corpus | Words | `len == 16` Spills (`%`) | `lens` Heap (`C2 -> A2/P*`) | `eff_K` (`S=16 -> 32 -> 64`) | `DirectOutSlab` Quad-Free Windows (`W=8 KiB`) |
|---|---:|---:|---:|---:|---:|
| `keyed_r08` | 9,389 | 14 (`0.149%`) | `1.8 -> 0.0 KiB` | `4.54 -> 7.01 -> 8.14` | `0 / 1,538` (`0.00%`) |
| `keyed_r13` | 4,118 | 14 (`0.340%`) | `1.8 -> 0.0 KiB` | `4.96 -> 6.49 -> 8.49` | `1,102 / 1,540` (`71.56%`) |
| `open_low_rn` | 9,282 | 201 (`2.165%`) | `1.8 -> 0.0 KiB` | `4.68 -> 7.03 -> 8.44` | `0 / 1,647` (`0.00%`) |
| `open_mid_rn` | 9,669 | 189 (`1.955%`) | `1.8 -> 0.0 KiB` | `4.94 -> 6.86 -> 8.47` | `1,414 / 1,760` (`80.34%`) |
| `rle_dense_open` | 1,332 | 0 (`0.000%`) | `1.8 -> 0.0 KiB` | `4.18 -> 6.99 -> 9.31` | `0 / 512` (`0.00%`) |

### 1.2 V1 Screen Failure Diagnosis → V2 Rescue (`data/v1_track_a_screen.txt`, `data/v2_objdump_audit.tsv`)

In V1 (`data/v1_track_a_screen.txt`, `n = 5` `default COLD64M`), `A1_co12_s32_s8` and `A1b_co12_s64_s8` won immediately (`0.904x–0.967x C2`), whereas **both** V1 `A2_pw16_b4_slab` (`1.007x–1.123x C2`) and `A3_direct_out_s16` (`1.106x–1.203x C2`) regressed. Disassembly (`objdump -d`) and Callgrind exposed the exact root causes:

1. **V1 `BatchSpell4` register pressure & `LONG` amplification:** keeping 4× `[u8; 16]` by value alongside the `else` fallback inside one function bloated `spell_packed_batch4_slab` to `873 insns / 240 rsp` and triggered the slow scalar path whenever *any* of 4 codes hit `LONG` (~4× trip rate).
2. **V2 Rescue (`adc9b51d`):**
   - Split out **`#[inline(never)] fn spell_packed_leaf<const SLAB: usize>`** — a single-entry pure leaf taking `(&[u16], &[u8; 16], &mut [u8])` with **zero `Vec` calls, zero `LONG` handling, and zero `flush_slab_simd`**. LLVM compiles it to **`39 insns, 0 %rsp refs, 1 panic stub, 0 vzeroupper`** (vs `519–559 insns / 139 rsp` in `C2`'s `spell_unpacked_slab`).
   - Handled non-crossing `LONG` words inline in `spell_packed_slab_v2` (single `slab.copy_from_slice` without calling `emit_long_to_slab` unless crossing `SLAB`).
   - Added **two-tier `chase_batch::<12>` -> `chase_batch::<4>`** in `phase_a_chase` so the tail of each block switches to 4-lane chase (`135–159 insns / 14 rsp`) instead of spinning 12-lane chase (`328–342 insns / 93 rsp`) with 8–11 dead lanes.
   - Kept **`arena.slab`** (L1d-pinned `8 KiB` or `16 KiB` slab -> AVX2 `mibz2::rle::unrle` -> PCLMULQDQ `mibz2::crc::update_with`) for `P1..P4` while preserving `A3_direct_out_s16` unchanged to confirm its scoped obstruction.

| Symbol (`data/v2_objdump_audit.tsv`) | `default` (`insns / rsp / calls / vzu`) | `JCC-32B` (`insns / rsp / calls / vzu`) | Role |
|---|---:|---:|---|
| **`spell_packed_leaf::<8192/16384>`** | **`39 / 0 / 1 / 0`** | **`39 / 0 / 1 / 0`** | V2 pure-leaf `PackedWord16` inner speller |
| `spell_unpacked_slab::<8192>` (`C2`) | `519 / 139 / 19 / 0` | `559 / 139 / 19 / 0` | `#2378` baseline separate `inline16 + lens` |
| `chase_batch::<4>` / `::<8>` / `::<12>` | `135/14` · `225/44` · `328/93` | `159/14` · `233/44` · `342/93` | V2 two-tier chase (`K=12 -> K=4` tail) |
| `flush_slab_simd` | `204 / 30 / 13 / 0` | `214 / 30 / 13 / 0` | Stateless-cut AVX2 RLE1 + PCLMULQDQ CRC32 |
| `find_first_quad` (`A3` only) | `133 / 0 / 4 / 0` | `140 / 0 / 4 / 0` | Safe baseline-SSE2 quad scan (4 loads/iter) |
| `flush_direct_out_window::<8192>` (`A3`) | `667 / 111 / 36 / 0` | `707 / 111 / 36 / 0` | `DirectOutSlab` flush (scoped obstruction) |

---

## 2. Deterministic Callgrind Dissection (`JCC-32B`, `D1=32K / L2=256K / L3=2M`)

Full raw counters live in `data/v2_callgrind_all.tsv` and `--auto=no --inclusive=no` exact exclusive phase totals (`99.9%` of `PROGRAM TOTALS`) live in `data/v2_callgrind_phases.tsv`.

### 2.1 Total `Ir` & Cache Traffic (`data/v2_callgrind_all.tsv`)

| Corpus | Arm | Total `Ir` (`vs C2`, `vs C1`) | `D1mr` | `L2_256K DLmr` (`vs C1`) | `L3_2M DLmr` (`vs C2`) | `L3_2M DLmw` (`vs C1`) |
|---|---|---:|---:|---:|---:|---:|
| `keyed_r08` | `C1_v2b_w4` | 90.13M (`-14.8%`, `0.0%`) | 1,264.4k | 807.7k (`1.000x`) | 9,368 (`1.788x`) | 285.8k (`1.000x`) |
| `keyed_r08` | `C2_co12_s16_s8` | 105.85M (`0.0%`, `+17.4%`) | 437.1k | 54.8k (`0.068x`) | 5,239 (`1.000x`) | 29.0k (`0.101x`) |
| `keyed_r08` | `A2_pw16_b4_slab` | 99.61M (`-5.9%`, `+10.5%`) | 431.9k | 55.0k (`0.068x`) | 5,221 (`0.997x`) | 28.9k (`0.101x`) |
| `keyed_r08` | `A3_direct_out_s16` | 126.65M (`+19.6%`, `+40.5%`) | 475.2k | 54.9k (`0.068x`) | 5,234 (`0.999x`) | 28.9k (`0.101x`) |
| `keyed_r08` | **`P3_full_k12_s32_w16`** | **93.96M (`-11.2%`, `+4.3%`)** | 517.2k | **57.2k (`0.071x`)** | **5,233 (`0.999x`)** | **29.0k (`0.101x`)** |
| `keyed_r13` | `C1_v2b_w4` | 202.95M (`-16.4%`, `0.0%`) | 2,137.2k | 1,279.6k (`1.000x`) | 27,015 (`1.212x`) | 482.9k (`1.000x`) |
| `keyed_r13` | `C2_co12_s16_s8` | 242.68M (`0.0%`, `+19.6%`) | 1,417.1k | 514.5k (`0.402x`) | 22,286 (`1.000x`) | 81.1k (`0.168x`) |
| `keyed_r13` | `A2_pw16_b4_slab` | 226.87M (`-6.5%`, `+11.8%`) | 1,418.0k | 514.6k (`0.402x`) | 22,363 (`1.003x`) | 81.5k (`0.169x`) |
| `keyed_r13` | `A3_direct_out_s16` | 279.81M (`+15.3%`, `+37.9%`) | 1,404.8k | 514.8k (`0.402x`) | 22,301 (`1.001x`) | 81.3k (`0.168x`) |
| `keyed_r13` | **`P3_full_k12_s32_w16`** | **212.67M (`-12.4%`, `+4.8%`)** | 1,466.7k | **531.7k (`0.416x`)** | **22,742 (`1.020x`)** | **84.8k (`0.176x`)** |
| `open_low_rn` | `C1_v2b_w4` | 159.09M (`-17.3%`, `0.0%`) | 2,159.1k | 1,184.9k (`1.000x`) | 24,104 (`1.423x`) | 492.4k (`1.000x`) |
| `open_low_rn` | `C2_co12_s16_s8` | 192.43M (`0.0%`, `+21.0%`) | 1,282.1k | 260.4k (`0.220x`) | 16,938 (`1.000x`) | 46.2k (`0.094x`) |
| `open_low_rn` | `A2_pw16_b4_slab` | 179.80M (`-6.6%`, `+13.0%`) | 1,283.5k | 274.0k (`0.231x`) | 17,015 (`1.005x`) | 51.7k (`0.105x`) |
| `open_low_rn` | `A3_direct_out_s16` | 221.29M (`+15.0%`, `+39.1%`) | 1,352.9k | 259.7k (`0.219x`) | 16,941 (`1.000x`) | 46.2k (`0.094x`) |
| `open_low_rn` | **`P3_full_k12_s32_w16`** | **169.05M (`-12.1%`, `+6.3%`)** | 1,400.1k | **285.1k (`0.241x`)** | **17,029 (`1.005x`)** | **52.9k (`0.107x`)** |
| `open_mid_rn` | `C1_v2b_w4` | 305.40M (`-15.6%`, `0.0%`) | 3,812.1k | 2,421.8k (`1.000x`) | 53,099 (`0.817x`) | 598.2k (`1.000x`) |
| `open_mid_rn` | `C2_co12_s16_s8` | 361.85M (`0.0%`, `+18.5%`) | 2,956.8k | 1,516.9k (`0.626x`) | 65,003 (`1.000x`) | 205.1k (`0.343x`) |
| `open_mid_rn` | `A2_pw16_b4_slab` | 338.71M (`-6.4%`, `+10.9%`) | 2,944.6k | 1,516.4k (`0.626x`) | 63,190 (`0.972x`) | 206.1k (`0.345x`) |
| `open_mid_rn` | `A3_direct_out_s16` | 410.97M (`+13.6%`, `+34.6%`) | 2,930.3k | 1,513.7k (`0.625x`) | 64,939 (`0.999x`) | 202.4k (`0.338x`) |
| `open_mid_rn` | **`P3_full_k12_s32_w16`** | **318.15M (`-12.1%`, `+4.2%`)** | 3,021.4k | **1,530.8k (`0.632x`)** | **63,578 (`0.978x`)** | **212.3k (`0.355x`)** |
| `open_mid_rn` | **`P4_full_k12_s64_w16`** | **317.24M (`-12.3%`, `+3.9%`)** | 3,113.3k | **1,546.6k (`0.639x`)** | **64,198 (`0.988x`)** | **218.3k (`0.365x`)** |

### 2.2 Exact Exclusive Phase `Ir` Decomposition (`data/v2_callgrind_phases.tsv`, `99.9%` accounted)

| Corpus | Arm | Phase-A `chase` (`vs C2`) | Phase-B `spell` (`vs C2`) | `rle + crc` (`vs C2`) | `find_quad` | `other` (incl. `memset`) |
|---|---|---:|---:|---:|---:|---:|
| `keyed_r08` | `C2_co12_s16_s8` | 12.52M | 25.24M | 20.92M | 0.00M | 6.58M |
| `keyed_r08` | `A2_pw16_b4_slab` | 12.52M (`0.0%`) | **18.82M (`-25.4%`)** | 20.92M (`0.0%`) | 0.00M | 6.69M |
| `keyed_r08` | `A3_direct_out_s16` | 12.52M (`0.0%`) | 22.37M (`-11.4%`) | 21.43M (`+2.4%`) | 0.28M | **29.73M (`+23.15M`)** |
| `keyed_r08` | **`P3_full_k12_s32_w16`** | **8.03M (`-35.9%`)** | **18.82M (`-25.4%`)** | **19.75M (`-5.6%`)** | 0.00M | 6.72M |
| `keyed_r13` | `C2_co12_s16_s8` | 36.91M | 56.95M | 15.54M | 0.00M | 10.66M |
| `keyed_r13` | `A2_pw16_b4_slab` | 36.91M (`0.0%`) | **40.91M (`-28.2%`)** | 15.55M (`0.0%`) | 0.00M | 10.76M |
| `keyed_r13` | `A3_direct_out_s16` | 36.91M (`0.0%`) | 60.47M (`+6.2%`) | **23.41M (`+50.6%`)** | **13.80M** | **36.39M (`+25.73M`)** |
| `keyed_r13` | **`P3_full_k12_s32_w16`** | **23.92M (`-35.2%`)** | **40.90M (`-28.2%`)** | **14.29M (`-8.1%`)** | 0.00M | 10.81M |
| `open_low_rn` | `C2_co12_s16_s8` | 26.46M | 49.00M | 17.56M | 0.00M | 11.03M |
| `open_low_rn` | `A2_pw16_b4_slab` | 26.46M (`0.0%`) | **35.64M (`-27.3%`)** | 17.57M (`0.0%`) | 0.00M | 11.56M |
| `open_low_rn` | `A3_direct_out_s16` | 26.46M (`0.0%`) | 46.01M (`-6.1%`) | 18.55M (`+5.6%`) | 1.13M | **41.89M (`+30.86M`)** |
| `open_low_rn` | **`P3_full_k12_s32_w16`** | **16.98M (`-35.8%`)** | **35.64M (`-27.3%`)** | **16.28M (`-7.3%`)** | 0.00M | 11.59M |
| `open_mid_rn` | `C2_co12_s16_s8` | 56.83M | 80.43M | 16.73M | 0.00M | 12.48M |
| `open_mid_rn` | `A2_pw16_b4_slab` | 56.83M (`0.0%`) | **56.98M (`-29.2%`)** | 16.74M (`0.0%`) | 0.00M | 12.57M |
| `open_mid_rn` | `A3_direct_out_s16` | 56.83M (`0.0%`) | 90.70M (`+12.8%`) | **27.11M (`+62.0%`)** | **18.15M** | **40.93M (`+28.45M`)** |
| `open_mid_rn` | **`P3_full_k12_s32_w16`** | **37.63M (`-33.8%`)** | **56.98M (`-29.1%`)** | **15.33M (`-8.4%`)** | 0.00M | 12.61M |

**Mechanistic proof of `A3_direct_out_s16` scoped obstruction:** even on `open_mid_rn` (`80.34%` quad-free windows) where `unrle_avx2_2load` drops from `9.01M -> 1.10M Ir` (`-88%`), baseline-SSE2 safe `find_first_quad` costs **`18.15M Ir`** (`2.01×` MORE than `unrle_avx2_2load` itself, which scans + copies + expands in one runtime-dispatched AVX2 pass), AND calling `out.truncate(ws + q)` on the `19.66%` quad-hit windows invalidates `out`'s initialized length so subsequent `out.resize(...)` pays **`+28.45M` `__memset_avx2_unaligned_erms` `Ir`**.

---

## 3. V2 Paired Timing Confirmation (`n = 11`, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`)

### 3.1 Track A — Isolated Walk + RLE1 + CRC32 (`COLD64M`, `n = 11`, 4/4 `VALID` in both builds)

| Corpus | Build | `C1_v2b_w4` | `C2_co12_s16` | `A1` (`S=32`) vs `C2` | `A2` (`PW16`) vs `C2` | `A3` (`DirectOut`) vs `C2` | **`P2_full_k12_s32_w8`** (vs `C1` / vs `C2`) | **`P3_full_k12_s32_w16`** (vs `C1` / vs `C2`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC-32B` | 8.92 ms | 8.13 ms | `0.9616x` | `0.8925x` | `1.1920x` | **`0.7822x` / `0.8650x`** (11/11) | **`0.7652x` / `0.8540x`** (10/11) |
| `keyed_r13` | `JCC-32B` | 17.24 ms | 16.22 ms | `0.9334x` | `0.8902x` | `1.1787x` | **`0.7607x` / `0.8123x`** (10/11) | **`0.7643x` / `0.8124x`** (11/11) |
| `open_low_rn` | `JCC-32B` | 17.35 ms | 15.12 ms | `0.9571x` | `0.8976x` | `1.1536x` | **`0.7389x` / `0.8436x`** (11/11) | **`0.7273x` / `0.8405x`** (11/11) |
| `open_mid_rn` | `JCC-32B` | 27.45 ms | 25.69 ms | `0.9328x` | `0.8772x` | `1.1328x` | **`0.7508x` / `0.8015x`** (11/11) | **`0.7498x` / `0.8117x`** (11/11) |
| `keyed_r08` | `default` | 9.45 ms | 9.18 ms | `0.9428x` | `0.9149x` | `1.1953x` | `0.8179x` / `0.8388x` (11/11) | **`0.7942x` / `0.8193x`** (11/11) |
| `keyed_r13` | `default` | 18.56 ms | 19.04 ms | `0.9318x` | `0.9119x` | `1.2162x` | `0.8196x` / `0.8048x` (10/11) | **`0.8124x` / `0.7984x`** (11/11) |
| `open_low_rn` | `default` | 19.01 ms | 17.18 ms | `0.9429x` | `0.9153x` | `1.1713x` | `0.7568x` / `0.8431x` (11/11) | **`0.7487x` / `0.8276x`** (11/11) |
| `open_mid_rn` | `default` | 30.06 ms | 29.34 ms | `0.9231x` | `0.9228x` | `1.1789x` | `0.7910x` / `0.8209x` (11/11) | **`0.7807x` / `0.8105x`** (11/11) |

### 3.2 Track B — Full End-to-End 1T Decoder (`COLD64M`, `n = 11`, 4/4 `VALID` in both builds)

| Corpus | Build | `C0_ship` | `C1_v2b_w4` | `C2_co12_s16` (vs `C1`) | `A2` (vs `C2`) | **`P1_full_k8_s32_w8`** (vs `C1` / vs `C2`) | **`P3_full_k12_s32_w16`** (vs `C1` / vs `C2`, GB/s) |
|---|---|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC` | 29.58 ms | 14.08 ms | 13.32 ms (`0.950x`) | `0.950x` | `0.8680x [0.858,0.885]` / `0.9169x` (11/11) | **`0.8542x [0.843,0.857]` / `0.8999x` (`1.046 GB/s`)** |
| `keyed_r13` | `JCC` | 53.88 ms | 29.38 ms | 29.61 ms (`1.016x`) | `0.931x` | `0.8966x [0.892,0.917]` / `0.8921x` (11/11) | **`0.8918x [0.876,0.905]` / `0.8839x` (`0.476 GB/s`)** |
| `open_low_rn` | `JCC` | 92.24 ms | 28.43 ms | 26.92 ms (`0.949x`) | `0.947x` | `0.8702x [0.842,0.885]` / `0.9143x` (11/11) | **`0.8682x [0.864,0.899]` / `0.9151x` (`0.584 GB/s`)** |
| `open_mid_rn` | `JCC` | 68.09 ms | 46.84 ms | 47.36 ms (`1.015x`) | `0.941x` | **`0.9038x [0.885,0.914]` / `0.8922x`** (11/11) | `0.9136x [0.900,0.932]` / `0.9042x` (`0.338 GB/s`) |
| `keyed_r08` | `def` | 30.47 ms | 14.94 ms | 14.78 ms (`0.993x`) | `0.942x` | `0.8912x [0.879,0.904]` / `0.9026x` (11/11) | **`0.8840x [0.879,0.897]` / `0.8928x` (`0.953 GB/s`)** |
| `keyed_r13` | `def` | 51.68 ms | 31.16 ms | 32.89 ms (`1.059x`) | `0.950x` | **`0.9397x [0.929,0.960]` / `0.8958x`** (11/11) | `0.9519x [0.941,0.965]` / `0.9115x` (`0.422 GB/s`) |
| `open_low_rn` | `def` | 86.53 ms | 29.90 ms | 29.59 ms (`0.988x`) | `0.965x` | **`0.9003x [0.884,0.911]` / `0.9127x`** (11/11) | `0.9057x [0.881,0.920]` / `0.9212x` (`0.529 GB/s`) |
| `open_mid_rn` | `def` | 65.35 ms | 50.64 ms | 53.49 ms (`1.053x`) | `0.964x` | **`0.9465x [0.936,0.964]` / `0.8985x`** (11/11) | `0.9615x [0.944,0.972]` / `0.9076x` (`0.297 GB/s`) |

`WARM` Track B (`data/v2_track_b_{jcc,def}_warm.txt`) replicates the exact same gains: in `JCC-32B WARM` (`4/4 VALID`), `P1` hits **`1.061 GB/s`** (`0.851x C1 / 0.902x C2`), `0.903x/0.887x`, `0.874x/0.908x`, `0.907x/0.895x` (`44/44` wins vs both controls).

### 3.3 Guard Panel (`COLD64M`, `n = 7`, 8 Corpora) & Track C (`t = 2` Parallel `SafeF4`)

- **8 Guard Corpora (`data/v2_guards_{jcc,def}_cold64m.txt`):** Zero `VALID` regressions `CI_lo > 1.030` vs `C2` across all 8 guards in both builds (`text`, `runs`, `records`, `random`, `onebyte` neutral within noise; `pattern` `2.757 ms` = **`3.043 GB/s`**, `0.737x C1`; `open_low_rn_runts` **`0.880x C1 / 0.910x C2`**, `7/7`; `rle_dense_open` rescued from `C2`'s `+12.1%` loss vs `C1` to **`0.965x–0.980x C1 / 0.876x–0.879x C2`**, `7/7`).
- **Track C (`t = 2` parallel `SafeF4`, `data/v2_track_c_{jcc,def}_cold64m.txt`):** `P3_full_k12_s32_w16` (`JCC-32B`) beats `mibz2::decode_parallel(2)` on **4/4** corpora at **`0.390x` (`1.094 GB/s`; `P2` `1.144 GB/s`), `0.491x` (`0.421 GB/s`), `0.278x` (`0.507 GB/s`), and `0.581x` (`0.301 GB/s`)** (`1.72×–3.60×` faster), and beats `C2_co12_s16_s8` by **`-7.6%..-10.4%`** (`0.915x, 0.916x, 0.924x, 0.896x`).

---

## 4. Caveats, Reusable Capability & Next Concrete Action

- **Caveats:** Measured on a 2-vCPU Xeon VM on deterministic Open corpora (not physical i9-10900K C6 or private `corpora/wikidata.bz2`); `C1_v2b_w4` uses public `mibz2::rle::unrle` rather than crate-private `rle::unrle_in_place`. On `text`, `V2MaximalSink` already routes 100% of blocks to `BlockRoute::Column` at bit 0, so `column_direct_bail` did not fire.
- **Reusable capability left behind:** A 100% `#![forbid(unsafe_code)]`, zero-`lens`, 39-instruction zero-spill pure-leaf `PackedWord16` + dense-anchor (`S = 32`) + two-tier (`K = 12 -> 4`) `CO-L1RC` Open backend (`src/open_core/cycle_tape.rs`, `src/open_core/endpoint.rs`), directly composable with root `src/open/` integration and orthogonal to upstream `Direct-MTF-to-Slot4` construction.
- **Next concrete action:** Integrate **`PackedWord16` pure-leaf `spell_packed_leaf` + dense anchors (`S = 32`) + two-tier `chase_batch::<12>->4` + `CO-L1RC` (`SLAB = 8/16 KiB`)** into the planned root-`src/` Open integration claim (`src/open/lanes.rs`, `src/open.rs`) alongside `SafeF4` + `StreamOpenSink(Slot4)` + `OverlaidAos6`, and validate on physical i9-10900K C6 (`1T/8W/10W`, `wikidata-x4` + guard panel). Do **not** integrate `DirectOutSlab` under safe SSE2 `find_first_quad` / `out.truncate`.
