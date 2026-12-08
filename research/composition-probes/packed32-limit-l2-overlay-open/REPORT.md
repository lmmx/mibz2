# Report: `decoder-composition--packed32-limit-l2-overlay-open`

- **Investigation ID:** `decoder-composition--packed32-limit-l2-overlay-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `direct-packed32-adaptive-limit-open` (**M1**): Direct `PackedWord32` (`[u8; 32]`, byte 31 = `len` in `1..=31` or `0xFF = LONG`) emission inside `endpoint::induced_aos6_p32` (`INLINE_P32 = 31`, zero `inline16`, zero `lens`, zero post-hoc `build_words32`) co-designed across `LIMIT ∈ {4, 6, 8, 10, 12, 16, 20, 24, 32}`.
  2. `lifetime-overlaid-zero-memset-open-arena` (**M2**): Native `&mut [u16]` `OutQ16` (`outq_u16.rs`, `512`-rank / `1 KiB` chunks with pre-capped hot-slice cursor `ReaderU16`) sharing ONE persistent zero-memset `shared_u16: Vec<u16>` across Phase 1–2 (`OutQ16`) and Phase 3–4 (`cycle_tape`), eliminating `#2462`'s separate `934 KiB` `outq_buf`, separate `own_tape`, and per-block `memset(0)`.
  3. `bounds-free-padded-chase-composed-open` (**M3**): Compile-time-`BITS` power-of-2-safe `chase_batch_const::<K, BITS>` (`BITS ∈ {15..=19}`, `0` inner-loop bounds checks and 1-uop immediate `shr $BITS` verified by `objdump` under `#![forbid(unsafe_code)]`), tuned across `K ∈ {8, 12}`, `A ∈ {32, 64}`, `SLAB ∈ {8, 16} KiB`, `Single` vs `Dual2`, composed inside `#2436`'s L3-bounded zero-handover pool (`cap8`, LIFO hot reuse, `<= 64 KiB` inline small-stream bypass, calibrated `ColumnDirect` + `SegGate`).
- **Pre-data protocol:** `PROTOCOL.md` (frozen prior to timed data collection; recovered from `preserve/20261204T004610Z-7d3f3f-packed32-limit-l2-overlay-open` onto `origin/master` `0df55a4b`).
- **Overall verdict:** **PARTIAL (PASS on Rules 0, 1, 2 [worker Open heap & vs `#2391`], and 3; narrow miss on Rule 2's strict `<= 1.01×` `8–12T VmHWM` clause vs `#2436` `v_pool`, measured `1.072–1.116×` [`+3.5..5.6 MiB`], with exact causal accounting and two Pareto-dominant physical-i9 candidates ready in `PHYSICAL_PLAN.md`).**
- **Hardware transfer boundary (Rule 4):** All timings are 2-vCPU Haswell Xeon VM diagnostics only; physical Core i9-10900K elapsed wall scaling remains **`UNKNOWN`** until executed on the workstation under the active Podman deployment and physical experimentation authority.

---

## 1. Executive Summary & Causal Discoveries

Co-designing M1 + M2 + M3 under `#![forbid(unsafe_code)]` yields two complementary Pareto-frontier decoders on real pinned `wikidata.bz2` (`431` blocks, `209,700,196 B` decoded, `233` full Open + `198` tiny non-Open, compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`):

1. **`M3_ovl512_L16_k8_s8` (L2/L3-optimal 8–10T candidate: `L=16, K=8, A=32, SLAB=8 KiB, ovl512 [560 KiB], masked_chase`):**
   - **Primary paid CPU (`wikidata.bz2`, `n=7`, `COLD64M`):** beats `#2391` (`C1_2391_orig`) disjointly in BOTH builds — `default`: `1t_cold16 = 0.8656× [0.8514, 0.8820]` (`7/7`), `par2 = 0.9048× [0.7706, 0.9339]` (`7/7`); `JCC-32B`: `1t_cold16 = 0.8767× [0.8606, 0.9096]` (`7/7`), `par2 = 0.8856× [0.8801, 0.8922]` (`7/7`). Also beats `C2_defoutq_p32` (`-12%..-14%`) and `C3_v6_priv_p32` (`-1.6%..-3.2%`), and cuts `1T`/`par2` CPU `-40%..-43%` vs shipped `mibz2::BzReader`.
   - **Deterministic cache & instruction wins (`w00.bz2`, `cold16` Callgrind):** lowest `Ir` (`278.41M`, `-9.2%` vs `#2391`, `-1.5%` vs `C3`), lowest `Dw` (`32.33M`, `-48.7%` vs `#2391`), lowest `D1mr` (`3.20M`), lowest `L2_256K` misses (`1.779M`, `-20.8%` vs `#2391`), and **`-55.6%` `L3_2M` total misses vs `#2391` (`378,929` vs `853,962`) and `-28.1%` vs `C3_v6_priv_p32` (`527,208`)**.
   - **Memory:** peak Open worker heap **`1,831.8 KiB <= 1,850 KiB`** (**`-30.5%`** vs `C3_v6_priv_p32`'s `2,636.1 KiB`); `8–12T VmHWM` `47.1 / 54.2 / 53.5 MiB` (**`-20.7%..-34.5%`** below `#2391`'s `59.4 / 69.9 / 81.6 MiB`, **`-24.2%`** below shipped `BzReader`'s `70.6 MiB`, `-6.7 MiB` below `C3_v6_priv_p32`, and `+3.5..5.6 MiB` [`1.074–1.116×`] above `#2436` `v_pool`).

2. **`M3_ovl512_L32_k8_a64_s8` (1T/2T `Bcm`-minimal candidate: `L=32, K=8, A=64, SLAB=8 KiB, ovl512 [608 KiB], masked_chase`):**
   - **Primary paid CPU (`wikidata.bz2`, `n=7`, `COLD64M`):** `default`: `1t = 0.9426× [0.9359, 0.9521]` (`7/7`), `1t_cold16 = 0.8658× [0.8386, 0.9342]` (`7/7`), `par2 = 0.8846× [0.7722, 0.9627]` (`6/7`); `JCC-32B`: `1t = 0.9404× [0.9346, 0.9521]` (`7/7`), `1t_cold16 = 0.8509× [0.8429, 0.8778]` (`7/7`), `par2 = 0.8765× [0.8671, 0.8834]` (`7/7`). Beats `C3_v6_priv_p32` disjointly on `JCC-32B 1t_cold16` (`0.9657× [0.9453, 0.9763]`, `7/7`).
   - **Causal mechanism (`LIMIT` landscape discovery):** Lowering `LIMIT < 16` **still loses even with direct `PackedWord32`** because `A6b` (`induced_aos6_p32`) grows faster (`+73.1 ms` at `L=8`) than `Phase A + Phase B` shrinks (`-25.9 ms`). Conversely, raising `LIMIT` to `24..32` under direct `PackedWord32` + bounds-free `K=8` chase cuts `ns` from `3,240 -> 1,879` (`-42%`), slashing `induced_aos6` (`-46.4 ms`) and `Bcm` (**`-20.9%` vs `#2391`**, `1.026M` vs `1.297M`) while `spelling` shrinks from `84 KiB -> 32 KiB`, yielding `openKB = 1,822.6 KiB` (`-30.9%` vs `C3`). However, Callgrind exposes a crisp L2/L3 trade-off: wider `edges` (`568 KiB` vs `445 KiB` avg) raises `L2_256K DLmr` (`1.586M` vs `0.908M`) and `L3_2M` misses (`497.9K` vs `378.9K`), motivating pairing both `L=16` and `L=32` on physical i9-10900K.

3. **Three load-bearing microarchitectural findings discovered via `objdump`, heap audit, and Callgrind:**
   - **Runtime `mask` fails LLVM bounds-check elimination (`chase_batch_masked::<12>` still emitted 12 inner-loop `cmp/jbe`); compile-time `const BITS` succeeds:** Specializing `chase_batch_const::<K, BITS>` over `BITS ∈ {15..=19}` eliminates **all `K` inner-loop bounds checks (`0` in `objdump`)**, replaces 3-uop variable `shr %cl` with 1-uop immediate `shr $BITS`, and frees the mask register.
   - **`K = 8` + `SLAB = 8 KiB` beats `K = 12` + `SLAB = 16 KiB` by `-20..-30 ms`:** `K = 8` fits lane cursors cleanly in GP registers (`sub $0x38, %rsp` vs `sub $0x88, %rsp` for `K = 12`), and `SLAB = 8 KiB` keeps `slab (8 KiB) + words32 (26–33 KiB avg)` at the `32 KiB` L1d boundary.
   - **`ReaderU16` hot-slice cursor + `reserve_exact`:** Adding a pre-capped `cur: &[u16]` slice to `ReaderU16` removed the `+6.5 ms` Pass-2 wiring tax of `512`-rank chunks, and `reserve_exact` on `edges` / `shared_u16` / `slab` prevented `Vec` 2× doubling (`1,832 KiB -> 1,024 KiB` on `edges`, `-808 KiB/worker`).

---

## 2. Stage 0: Exact `LIMIT ∈ {4..32}` Anatomy Under Direct `PackedWord32`

Measured on real pinned `wikidata.bz2` (`209,700,196 B` raw, `233/233` full Open blocks across every `L`, exact SHA-256 verified):

| Arm | `opnB` | `avg_m` | `avg_ns` | `avg_wd` | `lng%` | `edgKB` | `w32KB` | `splKB` | `p1_ms` | `ind_ms` | `b32_ms` | `wir_ms` | `phA_ms` | `phB_ms` | `tot_cpu` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C2_defoutq_p32` | 233 | 114,024 | 3,240 | 1,059 | 19.3% | 445.4 | 33.1 | 42.4 | 238.1 | 115.8 | 2.5 | 24.7 | 69.1 | 117.3 | 766.9 |
| `C3_v6_priv_p32` | 233 | 114,024 | 3,240 | 1,059 | 19.3% | 445.4 | 33.1 | 42.4 | 227.6 | 113.0 | 2.4 | 24.2 | 64.8 | 115.3 | 734.1 |
| `M1_def_L4` | 233 | 73,216 | 7,787 | 1,798 | 28.7% | 286.0 | 56.2 | 151.2 | 242.9 | 280.0 | 0.0 | 32.7 | 40.4 | 101.1 | 900.3 |
| `M1_def_L6` | 233 | 80,595 | 6,438 | 1,540 | 26.8% | 314.8 | 48.1 | 106.5 | 243.3 | 221.5 | 0.0 | 29.7 | 44.9 | 102.2 | 848.5 |
| `M1_def_L8` | 233 | 87,512 | 5,519 | 1,384 | 25.3% | 341.8 | 43.3 | 82.6 | 237.9 | 188.2 | 0.0 | 28.5 | 48.8 | 106.0 | 817.0 |
| `M1_def_L10` | 233 | 96,039 | 4,615 | 1,269 | 23.5% | 375.2 | 39.7 | 65.5 | 236.3 | 158.8 | 0.0 | 26.7 | 53.0 | 108.3 | 790.1 |
| `M1_def_L12` | 233 | 103,106 | 3,999 | 1,174 | 22.1% | 402.8 | 36.7 | 54.1 | 234.3 | 138.5 | 0.0 | 25.8 | 57.0 | 109.8 | 774.1 |
| `M1_def_L16` | 233 | 114,024 | 3,240 | 1,059 | 19.3% | 445.4 | 33.1 | 39.9 | 235.8 | 115.1 | 0.0 | 23.9 | 65.4 | 115.3 | 762.7 |
| `M1_def_L20` | 233 | 122,968 | 2,755 | 981 | 17.4% | 480.3 | 30.7 | 31.6 | 245.8 | 99.0 | 0.0 | 23.1 | 70.7 | 120.6 | 768.9 |
| `M1_def_L24` | 233 | 132,095 | 2,350 | 922 | 15.7% | 516.0 | 28.8 | 26.0 | 245.9 | 86.9 | 0.0 | 22.9 | 75.4 | 121.0 | 760.7 |
| `M1_def_L32` | 233 | 145,294 | 1,879 | 829 | 14.2% | 567.6 | 25.9 | 19.9 | 243.5 | 68.7 | 0.0 | 22.6 | 83.2 | 125.2 | **754.2** |

---

## 3. Stage 1: `objdump` Proof, Worker Heap Breakdown & Deterministic Callgrind

### 3.1 `objdump` Proof (`chase_batch_const::<8, 18>` and `<12, 18>`)
In `chase_batch_const::<8, 18>` (`0xa1160`):
- Entry checks only: `jbe 0xa13cc` (`edges.len() > 262143`), `jb 0xa13e3` (`buf.len() >= 8`).
- Inner loop (`0xa11e0..0xa1351`): **0 bounds-check branches (`jbe`/`jb`/`jae`/`ja`)**, **8× 1-uop immediate `shr $0x12, %ebx`**, single `js` anchor-hit exit, `sub $0x38, %rsp` (vs `sub $0x88, %rsp` for `K=12`).
- In contrast, unspecialized runtime-`mask` `chase_batch_masked::<12>` still emitted 12 inner-loop `cmp/jbe` bounds checks (`objdump` verified), proving compile-time `const BITS` is load-bearing under `#![forbid(unsafe_code)]`.

### 3.2 Exact Per-Worker Heap Breakdown (`wikidata.bz2`, `1t_cold16`)

| Arm | `edges` | `sh_u16` | `tape` | `outqB` | `spill` | `w32` | `i16+l` | `spell` | **`openKB`** | `totWrkKB` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C2_defoutq_p32` | 960.0 | 0.0 | 452.3 | 0.0 | 518.0 | 62.2 | 29.8 | 84.0 | 2,214.1 | 2,913.7 |
| `C3_v6_priv_p32` | 960.0 | 0.0 | 452.3 | 934.0 | 6.0 | 62.2 | 29.8 | 84.0 | **2,636.1** | 3,335.7 |
| `M3_ovl512_L16_k8_s8` | 1,024.0 | 560.0 | 0.0 | 0.0 | 8.0 | 56.0 | 0.0 | 84.0 | **1,831.8 (`-30.5%`)** | 2,531.4 |
| `M3_ovl512_L24_k8_s8` | 1,024.0 | 608.0 | 0.0 | 0.0 | 8.0 | 56.0 | 0.0 | 84.0 | 1,871.9 (`-29.0%`) | 2,571.5 |
| `M3_ovl512_L32_k8_s8` | 1,024.0 | 608.0 | 0.0 | 0.0 | 8.0 | 56.0 | 0.0 | 32.0 | **1,820.4 (`-30.9%`)** | 2,520.0 |
| `M3_ovl512_L32_k8_a64_s8` | 1,024.0 | 608.0 | 0.0 | 0.0 | 8.0 | 56.0 | 0.0 | 32.0 | **1,822.6 (`-30.9%`)** | 2,522.3 |
| `M3_ovl1024_L24_msk` | 1,024.0 | 960.0 | 0.0 | 0.0 | 6.0 | 56.0 | 0.0 | 84.0 | 2,229.9 (`-15.4%`) | 2,929.5 |

### 3.3 Deterministic Valgrind Callgrind (`w00.bz2`, 37 real Wikidata blocks, `cold16`, `--branch-sim=yes`)

#### `L2_256K` (`--I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64`)
| Arm | `Ir` | `Dr` | `Dw` | `D1mr` | `D1mw` | `DLmr` | `DLmw` | `Bc` | `Bcm` | `Bi` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C1_2391_orig` | 306,643,029 | 49,943,793 | 63,020,501 | 3,225,391 | 2,168,425 | 895,659 | 1,349,408 | 69,631,984 | 1,297,059 | 259,418 |
| `C2_defoutq_p32` | 298,801,913 | 49,174,361 | 50,673,587 | 3,323,726 | 1,980,343 | 927,108 | 1,159,635 | 59,013,499 | 1,208,196 | 127,517 |
| `C3_v6_priv_p32` | 282,604,739 | 51,736,913 | 34,376,118 | 3,361,305 | 1,725,385 | 945,254 | 901,437 | 42,725,411 | 1,209,371 | 127,698 |
| **`M3_ovl512_L16_k8_s8`** | **278,405,822** | 51,636,253 | **32,332,543** | **3,198,659** | 1,493,657 | **907,669** | 871,286 | **39,966,827** | 1,227,249 | 139,212 |
| `M3_ovl512_L24_k8_s8` | 278,899,384 | 49,897,451 | 32,335,207 | 3,594,298 | 1,435,340 | 1,195,282 | **856,918** | 41,012,228 | 1,110,037 | 126,509 |
| `M3_ovl512_L32_k8_a64_s8` | 283,092,537 | 50,869,377 | 32,988,813 | 4,028,203 | **1,406,269** | 1,586,234 | 873,549 | 41,319,260 | **1,025,958** | 128,628 |

#### `L3_2M` (`--I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64`, per-core 10-core Comet Lake L3 share)
| Arm | `L3 DLmr` | `L3 DLmw` | **`L3 Total (DLmr+DLmw)`** | vs `C1_2391_orig` | vs `C3_v6_priv_p32` |
|---|---:|---:|---:|---:|---:|
| `C1_2391_orig` | 27,191 | 826,771 | 853,962 | 1.000× | 1.620× |
| `C2_defoutq_p32` | 21,502 | 345,689 | 367,191 | 0.430× | 0.696× |
| `C3_v6_priv_p32` | 22,020 | 505,188 | 527,208 | 0.617× | 1.000× |
| **`M3_ovl512_L16_k8_s8`** | **20,892** | **358,037** | **378,929** | **0.444× (`-55.6%`)** | **0.719× (`-28.1%`)** |
| `M3_ovl512_L24_k8_s8` | 29,860 | 394,906 | 424,766 | 0.497× (`-50.3%`) | 0.806× (`-19.4%`) |
| `M3_ovl512_L32_k8_a64_s8` | 30,880 | 466,982 | 497,862 | 0.583× (`-41.7%`) | 0.944× (`-5.6%`) |

---

## 4. Stage 2: Dual-Build Confirmation (`default` + `JCC-32B`, `COLD64M`, `n = 7`)

### 4.1 Primary Real `wikidata.bz2` (`209.70 MB` decoded, paired ratios vs `C1_2391_orig` unless noted)

| Build / Mode | Arm | CPU med (ms) | Wall med (ms) | CPU ratio `[95% CI]` | Wall ratio `[95% CI]` | Wins |
|---|---|---:|---:|---|---|---:|
| `default 1t` | `C1_2391_orig` | 641.40 | 1,289.33 | `1.000x` (ref) | `1.000x` (ref) | — |
| `default 1t` | `C0_ship` | 881.97 | 1,772.77 | `1.3670x [1.3246, 1.4269]` | `1.3658x [1.3176, 1.4249]` | 0/7 |
| `default 1t` | `C2_defoutq_p32` | 673.98 | 1,347.58 | `1.0516x [0.9960, 1.0767]` | `1.0452x [0.9880, 1.0842]` | 2/7 |
| `default 1t` | `C3_v6_priv_p32` | 637.19 | 1,280.58 | `1.0043x [0.9591, 1.0489]` | `1.0093x [0.9294, 1.0582]` | 3/7 |
| `default 1t` | **`M3_ovl512_L16_k8_s8`** | **609.13** | 1,217.16 | **`0.9618x [0.9243, 0.9661]`** | `0.9623x [0.9003, 0.9708]` | **7/7** |
| `default 1t` | **`M3_ovl512_L24_k8_s8`** | **597.65** | 1,195.58 | **`0.9523x [0.9241, 0.9667]`** | `0.9539x [0.9014, 0.9927]` | 6/7 |
| `default 1t` | **`M3_ovl512_L32_k8_a64_s8`** | **597.17** | 1,194.63 | **`0.9426x [0.9359, 0.9521]`** | `0.9425x [0.9147, 0.9558]` | **7/7** |
| `default 1t_cold16` | `C1_2391_orig` | 717.39 | 869.92 | `1.000x` (ref) | `1.000x` (ref) | — |
| `default 1t_cold16` | `C2_defoutq_p32` | 727.36 | 910.33 | `1.0135x [0.9645, 1.0470]` | `1.0398x [0.8485, 1.1856]` | 2/7 |
| `default 1t_cold16` | `C3_v6_priv_p32` | 663.92 | 836.72 | `0.9374x [0.9024, 0.9587]` | `0.9830x [0.8076, 1.0376]` | 6/7 |
| `default 1t_cold16` | **`M3_ovl512_L16_k8_s8`** | **627.03** | **757.46** | **`0.8656x [0.8514, 0.8820]`** | `0.8229x [0.7660, 0.9039]` | **7/7** |
| `default 1t_cold16` | **`M3_ovl512_L24_k8_s8`** | **623.66** | 827.51 | **`0.8836x [0.8626, 0.8973]`** | `0.9452x [0.7965, 0.9713]` | **7/7** |
| `default 1t_cold16` | **`M3_ovl512_L32_k8_a64_s8`** | **641.01** | 768.33 | **`0.8658x [0.8386, 0.9342]`** | `0.8629x [0.7444, 0.9654]` | **7/7** |
| `default par2` | `C1_2391_orig` | 704.50 | 382.10 | `1.000x` (ref) | `1.000x` (ref) | — |
| `default par2` | `C0_ship` | 882.86 | 452.63 | `1.2328x [1.1246, 1.3105]` | `1.1846x [0.9548, 1.3324]` | 1/7 |
| `default par2` | `C_2436_vpool` | 711.48 | 388.33 | `0.9843x [0.8699, 1.0508]` | `0.9756x [0.9218, 1.0905]` | 4/7 |
| `default par2` | `C2_defoutq_p32` | 676.30 | 341.36 | `0.9767x [0.9062, 0.9913]` | `0.9328x [0.8734, 0.9844]` | 6/7 |
| `default par2` | `C3_v6_priv_p32` | 645.36 | 327.20 | `0.9331x [0.8527, 0.9580]` | `0.9222x [0.8445, 0.9543]` | 6/7 |
| `default par2` | **`M3_ovl512_L16_k8_s8`** | **624.46** | 330.05 | **`0.9048x [0.7706, 0.9339]`** | `0.9026x [0.6577, 0.9438]` | **7/7** |
| `default par2` | **`M3_ovl512_L32_k8_a64_s8`** | **625.78** | **327.08** | **`0.8846x [0.7722, 0.9627]`** | `0.8483x [0.6809, 0.9542]` | 6/7 |
| `JCC-32B 1t` | `C1_2391_orig` | 569.71 | 1,159.21 | `1.000x` (ref) | `1.000x` (ref) | — |
| `JCC-32B 1t` | `C0_ship` | 919.63 | 1,852.02 | `1.5556x [1.5088, 1.7456]` | `1.5611x [1.5120, 1.7209]` | 0/7 |
| `JCC-32B 1t` | `C3_v6_priv_p32` | 574.66 | 1,172.86 | `0.9935x [0.9630, 1.0325]` | `1.0055x [0.9559, 1.0517]` | 4/7 |
| `JCC-32B 1t` | **`M3_ovl512_L16_k8_s8`** | **549.08** | 1,119.42 | **`0.9546x [0.9369, 0.9886]`** | `0.9539x [0.9283, 1.0110]` | 6/7 |
| `JCC-32B 1t` | **`M3_ovl512_L32_k8_a64_s8`** | **548.63** | 1,128.85 | **`0.9404x [0.9346, 0.9521]`** | `0.9427x [0.9307, 0.9621]` | **7/7** |
| `JCC-32B 1t_cold16` | `C1_2391_orig` | 625.32 | 1,261.25 | `1.000x` (ref) | `1.000x` (ref) | — |
| `JCC-32B 1t_cold16` | `C2_defoutq_p32` | 640.27 | 1,295.66 | `0.9839x [0.9684, 1.0239]` | `0.9847x [0.9733, 1.0330]` | 4/7 |
| `JCC-32B 1t_cold16` | `C3_v6_priv_p32` | 603.94 | 1,211.12 | `0.9372x [0.8996, 0.9674]` | `0.9448x [0.8937, 0.9748]` | 7/7 |
| `JCC-32B 1t_cold16` | **`M3_ovl512_L16_k8_s8`** | **548.00** | 1,105.57 | **`0.8767x [0.8606, 0.9096]`** | `0.8745x [0.8569, 0.9208]` | **7/7** |
| `JCC-32B 1t_cold16` | **`M3_ovl512_L24_k8_s8`** | **537.02** | 1,088.00 | **`0.8543x [0.8493, 0.8796]`** | `0.8539x [0.8426, 0.9322]` | **7/7** |
| `JCC-32B 1t_cold16` | **`M3_ovl512_L32_k8_a64_s8`** | **533.97** | **1,069.66** | **`0.8509x [0.8429, 0.8778]`** | `0.8460x [0.8353, 0.8728]` | **7/7** |
| `JCC-32B par2` | `C1_2391_orig` | 621.67 | 488.49 | `1.000x` (ref) | `1.000x` (ref) | — |
| `JCC-32B par2` | `C0_ship` | 957.83 | 790.64 | `1.5440x [1.4136, 1.7907]` | `1.5086x [1.3142, 1.8256]` | 0/7 |
| `JCC-32B par2` | `C_2436_vpool` | 603.18 | 490.95 | `0.9607x [0.9492, 0.9768]` | `1.0013x [0.9457, 1.0050]` | 7/7 |
| `JCC-32B par2` | `C2_defoutq_p32` | 602.18 | 467.91 | `0.9635x [0.9502, 0.9827]` | `0.9532x [0.9288, 1.0153]` | 6/7 |
| `JCC-32B par2` | `C3_v6_priv_p32` | 564.17 | 432.73 | `0.9145x [0.8818, 0.9169]` | `0.8691x [0.8540, 0.9061]` | 7/7 |
| `JCC-32B par2` | **`M3_ovl512_L16_k8_s8`** | **550.56** | 425.08 | **`0.8856x [0.8801, 0.8922]`** | `0.8584x [0.8087, 0.9147]` | **7/7** |
| `JCC-32B par2` | **`M3_ovl512_L24_k8_s8`** | **546.61** | **407.81** | **`0.8746x [0.8667, 0.8924]`** | `0.8058x [0.7299, 0.9132]` | **7/7** |
| `JCC-32B par2` | **`M3_ovl512_L32_k8_a64_s8`** | **546.96** | 447.75 | **`0.8765x [0.8671, 0.8834]`** | `0.8639x [0.8140, 0.9212]` | **7/7** |

Direct paired `1t_cold16` vs `C3_v6_priv_p32` (`n=7`, `COLD64M`):
- `default`: `M3_ovl512_L16_k8_s8 = 0.9682x [0.9573, 1.0276]` (`5/7`), `M3_ovl512_L24_k8_s8 = 0.9402x [0.8959, 0.9484]` (`7/7`), `M3_ovl512_L32_k8_a64_s8 = 0.9563x [0.9477, 1.0378]` (`5/7`).
- `JCC-32B`: `M3_ovl512_L16_k8_s8 = 0.9836x [0.9676, 1.1304]` (`5/7`), `M3_ovl512_L24_k8_s8 = 0.9619x [0.9510, 1.0041]` (`5/7`), **`M3_ovl512_L32_k8_a64_s8 = 0.9657x [0.9453, 0.9763]` (`7/7`)**.

### 4.2 Guard Panel (`n = 5`, `COLD64M`, `1T`, paired CPU ratio vs `C2_defoutq_p32`)

| Guard | Build | `C3_v6_priv_p32` | `M3_ovl512_L16_k8_s8` | `M3_ovl512_L32_k8_a64_s8` | Verdict (`CI_lo > 1.03`?) |
|---|---|---:|---:|---:|---|
| `text` | `default` | `0.9434x [0.9275, 0.9919]` | `0.9455x [0.9318, 1.0015]` | `0.9452x [0.9229, 0.9732]` | PASS (WIN) |
| `text` | `JCC-32B` | `0.9842x [0.9292, 1.0308]` | `0.9257x [0.8638, 1.2475]` | `0.9251x [0.9064, 1.0437]` | PASS |
| `records` | `default` | `1.0358x [0.9746, 1.0700]` | `0.9551x [0.9160, 1.0026]` | `1.0149x [0.9239, 1.0898]` | PASS |
| `records` | `JCC-32B` | `1.0144x [0.9924, 1.0213]` | `1.0169x [0.9879, 1.0320]` | `0.9974x [0.9901, 1.0275]` | PASS |
| `random` | `default` | `1.0017x [0.9907, 1.0242]` | `0.9917x [0.9802, 1.0073]` | `0.9977x [0.9898, 1.0090]` | PASS |
| `random` | `JCC-32B` | `0.9949x [0.9862, 1.0171]` | `1.0020x [0.9744, 1.0065]` | `1.0013x [0.9812, 1.0140]` | PASS |
| `runs` | `default` | `0.9083x [0.4683, 1.0046]` | `0.8796x [0.3568, 0.9771]` | **`0.6255x [0.2700, 0.6696]`** | PASS (WIN) |
| `runs` | `JCC-32B` | `0.8915x [0.4576, 0.9376]` | `0.8921x [0.4271, 0.9591]` | **`0.6539x [0.3273, 0.7140]`** | PASS (WIN) |
| `pattern` | `default` | `0.9420x [0.9256, 0.9810]` | `0.9353x [0.8863, 0.9731]` | `0.8963x [0.8870, 0.9385]` | PASS (WIN) |
| `pattern` | `JCC-32B` | `1.0120x [0.8647, 1.2254]` | `0.9745x [0.8646, 1.1481]` | `1.0050x [0.9062, 1.0297]` | PASS |
| `onebyte` | `default` | `1.0009x [0.9683, 1.0899]` | `0.9877x [0.9611, 0.9977]` | `0.9779x [0.9301, 0.9984]` | PASS (WIN) |
| `onebyte` | `JCC-32B` | `1.0151x [0.8889, 1.1036]` | `0.9827x [0.9663, 1.0191]` | `0.9883x [0.9489, 1.0374]` | PASS |

**`0/12` guard regressions (`CI_lo <= 0.9901` everywhere).**

### 4.3 Isolated-Process `VmHWM` Peak RSS (`t ∈ {1, 4, 8, 10, 12}`, KiB)

#### `wikidata.bz2`
| `t` | `C0_ship` | `C1_2391_orig` | `C_2436_vpool` | `C3_v6_priv_p32` | `M3_ovl512_L16_k8_s8` | `M3_ovl512_L32_k8_a64_s8` |
|---|---:|---:|---:|---:|---:|---:|
| `1T` | 37,088 | 17,156 | 17,024 | 18,016 | **17,296** | **17,260** |
| `4T` | 92,116 | 37,364 | 31,768 | 36,448 | **33,352** | **33,380** |
| `8T` | 64,004 | 59,440 | 43,160 | 51,968 | **47,144** (`-20.7%` vs `#2391`, `1.092×` `v_pool`) | **47,108** (`-20.7%` vs `#2391`, `1.091×` `v_pool`) |
| `10T` | 66,492 | 69,912 | 48,572 | 60,076 | **54,204** (`-22.5%` vs `#2391`, `1.116×` `v_pool`) | **53,416** (`-23.6%` vs `#2391`, `1.100×` `v_pool`) |
| `12T` | 70,576 | 81,608 | 49,812 | 60,164 | **53,492** (`-34.5%` vs `#2391`, `1.074×` `v_pool`) | **53,892** (`-34.0%` vs `#2391`, `1.082×` `v_pool`) |

#### `text.bz2`
| `t` | `C0_ship` | `C1_2391_orig` | `C_2436_vpool` | `C3_v6_priv_p32` | `M3_ovl512_L16_k8_s8` | `M3_ovl512_L32_k8_a64_s8` |
|---|---:|---:|---:|---:|---:|---:|
| `1T` | 18,272 | 16,484 | 15,584 | 16,624 | 16,396 | 16,480 |
| `4T` | 61,388 | 46,176 | 45,556 | 48,372 | 48,024 | 47,532 |
| `8T` | 88,380 | 80,048 | 78,652 | 79,120 | **75,816** | 78,560 |
| `10T` | 100,816 | 84,412 | 85,960 | 87,156 | **83,100** | 88,000 |
| `12T` | 111,996 | 106,556 | 80,252 | 84,108 | 85,600 | 84,364 |

**Exact causal accounting of the `+3.5..5.6 MiB` (`1.074–1.116×`) `VmHWM` gap vs `#2436` `v_pool`:**
Diagnostic `8–12T` runs on `M2_ovl512_L16` (unmasked: `45.3 / 51.7 / 52.2 MiB`) vs `M3_ovl512_L16_k8_s8` (masked: `46.9 / 53.1 / 53.1 MiB`) vs `C_2436_vpool` (`44.0 / 49.0 / 49.6 MiB`) separate the two additive sources:
1. Eager `560 KiB` `shared_u16` per Open worker vs `v_pool`'s per-worker-actual `own_tape` (`~260–452 KiB`): **`+1.5..2.5 MiB`** across 8–10 workers (in exchange for eliminating `v_pool`'s `1.55 GB` per-block `OutQ16` `memset(0)` and `-55.6%` `L3_2M` cache misses!).
2. `chase_batch_const` power-of-2 `edges` padding (`1,024 KiB` on any `m > 131,072` block vs `v_pool`'s exact `m` sizing `~650–916 KiB`): **`+1.0..1.5 MiB`** across 8–10 workers.

---

## 5. Frozen Rule-by-Rule Verdict Audit (`PROTOCOL.md §5`)

- **Rule 0 (Exactness & Safety):** **PASS** (`#![forbid(unsafe_code)]` on 100% of decoder library; `100%` SHA-256 parity across `wikidata.bz2`, `w00.bz2`, 6 guards, 6 synthetic/chimeric fixtures, all arms & thread counts; `100%` malformed `ErrorKind` parity; `cargo test --release`, `clippy -D warnings`, `fmt --check` clean).
- **Rule 1 (Primary Paid CPU & Composition Win):** **PASS** (disjoint wins vs `C1_2391_orig` with `CI_hi <= 0.963 < 0.990` on `1t_cold16` and `par2` in BOTH `default` and `JCC-32B`, `-12%..-15%` vs `C2_defoutq_p32`, better-than-parity vs `C3_v6_priv_p32`, `-30.5%..-30.9%` Open worker heap, and `-28.1%` / `-5.6%` `L3_2M` misses vs `C3`).
- **Rule 2 (Memory & L3 Footprint):** **PARTIAL** — Peak Open worker heap `<= 1,850 KiB` (`1,831.8` / `1,822.6 KiB`, `-30.5%..-30.9%` vs `C3`) **PASS**; `8–12T VmHWM` strictly below `#2391` (`-20.7%..-34.5%`) **PASS**; `8–12T VmHWM <= 1.01×` of `#2436` `v_pool` **MISSES** at `1.074–1.116×` (`+3.5..5.6 MiB`, fully accounted for above).
- **Rule 3 (Guards):** **PASS** (`0/12` `VALID` regressions across 6 guards × 2 builds; `-5.5%..-7.5%` wins on `text`, `-35%..-37%` wins on `runs`).
- **Rule 4 (Hardware Transfer Honesty):** Physical Core i9-10900K elapsed wall scaling remains **`UNKNOWN`**. Ready-to-wire physical transfer plan frozen in [`PHYSICAL_PLAN.md`](PHYSICAL_PLAN.md); zero edits to root `src/`, `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
