# `zero-memset-clamped-direct-open`: Report

**Investigation:** `decoder-composition--zero-memset-clamped-direct-open`  
**Programme:** `decoder-composition`  
**Pre-data protocol:** `PROTOCOL.md` (frozen before Stage 1 at commit `e93bd009b6048623d54e55c86946cb04eec4576a`)  
**Safety class:** `100%` `#![forbid(unsafe_code)]` across the entire standalone probe crate (`0` `unsafe` blocks; no B5 burden)  
**Physical workstation spend:** `$0` (`0` edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `bench/cooperative/`, or `frontier/atlas/catalog.json`, respecting the `workstation-podman-housing` PR #2482 deployment boundary).

---

## 1. Executive Summary & Verdicts

Building directly on today's completed composition investigations (`#2483`, `#2484`, `#2485`, `#2486`, `#2487`, `#2489`), this investigation tested three new safe-Rust Open-kernel mechanisms (M1, M2, M3) unified with M4 (`#2483` `V3_rescue` pre-Huffman header routing + `#2486` `open_cap_sandwich` + L3-bounded `cap8 + SegGate(6)` pool), and synthesized a Stage 1.5 composition (`U9` / `U10`) that resolves the `#2485`-vs-`#2487` dilemma completely under `#![forbid(unsafe_code)]`:

| Component / Arm | Verdict (Scoped) | Core Quantitative Evidence |
|---|---|---|
| **M2 (`strided-direct-clamped-chase`)**: `chase_batch_stride256_clamped::<8, BITS>` | **PROVED / UNCONDITIONAL WIN** | `objdump` confirms **0/8 inner-loop bounds checks** (branchless `cmp + cmovb + mov`), 1-uop `shr $BITS`, 1 `tape` base register + immediate byte displacements `0..0xe00`, **`0 B` pow2 `edges` padding** (`-112 KiB` on `wikidata.bz2`, `-256 KiB` on `w00.bz2`), **`0 B` `chase_buf`**, `0` non-hit `copy_from_slice`. Callgrind `chase`: **`-66.7% Ir`** (`31.30M -> 10.41M`, `3.0×`), **`-75.9% Dw`** (`3.21M -> 0.77M`), **`-90.0% L3_DLmw`**, **`-99.7% Bcm`** vs `#2487` `Direct12`. Strictly dominates its own matched pow2 control `A2c_stride_pow2_k8` on every cache counter (`L3_2M DLmr -10.0%`, `L3_2M DLmw -24.4%`). |
| **M3 (`unified-u128-directp32-header-routed-open`)**: `1 KiB` stack `u128 PerChFull` (`Aos6`/`Aos4`) + `#2486` `open_cap_sandwich` + M4 `#2483` `V3_rescue` | **PROVED / UNCONDITIONAL WIN** | Eliminates `100%` of `Orig16K`'s `16 KiB/block` `.fill(0)` (`-311K memset_Dw`), cuts `induced` `Ir -12.1%`, `Dw -19.6%`, `Bcm -35.6%` (`89.97K -> 57.97K`). `Aos4` (`16 B/node`) cuts `eliminate` `Dw -56.2%` (`1.65M -> 0.72M`), `eliminate L3_DLmw -> 0`, and `-80 KiB` Open heap on `w00.bz2`. `V3_rescue` routes `14/15` `text.bz2` blocks, `11/11` `records`, `9/9` `random` (`0/233` Wikidata Open misroutes), halving `text.bz2` latency (`184 -> 94 ms` `1T` `default`, `176 -> 92 ms` `JCC-32B`, `111 -> 56–62 ms` `par2`). |
| **M1 (`monotonic-outbuf-swar-unrle-outq`)**: `MonotonicOutBuf` + `#![forbid(unsafe_code)]` autovectorized SSE2 RLE1 | **SCOPED OBSTRUCTION (zero-memset proved; safe-RLE wall-time refuted)** | Eliminates **`100%` of recycled-slot `OutQ16` `memset(0)`** (`21/21` recycled Open blocks on `w00.bz2`; total `memset_Dw` **`-75.5%` vs `C4`**, **`-91.4%` vs `C1`**; `L2_256K DLmw -13.7%`). However, under `#![forbid(unsafe_code)]`, replacing `unsafe` AVX2 `mibz2::rle::unrle_avx2_2load` (`8.1M Ir`) with autovectorized SSE2 `detect_run16`/`detect_run32` (`35.0M..62M Ir`) adds `+27M..+54M Ir` (`+50..72 ms` on `wikidata.bz2`, **`0/28` paired `1T`/`cold16` wins** vs `C4`, **`0/14` `par2` wins**). `MonotonicOutBuf` only wins in production when paired with an in-place `&mut [u8]` AVX2 `src/rle.rs::unrle_into_slice` overload. |
| **Stage 1.5 Synthesis (`U9_ovl_clamped_aos6_L16` & `U10_ovl_clamped_aos4_L16`)**: `OverlayU16Chunk512` (`#2485`) + **M2** `Stride256Clamped8` + **M3** `u128 PerChFull` (`Aos6`/`Aos4`) + **M4** `V3_rescue` + `#2486` `open_cap_sandwich` + L3-bounded `(threads*2).min(8)` + `SegGate(6)` | **PASS (Rule 0–4 PASS across BOTH `default` and `JCC-32B`)** | Keeps `OverlayU16Chunk512`'s zero recycled-slot `memset`, `0 B` `own_tape`, `cold16`-hot `560 KiB` `OutQ16`, and shipped AVX2 `unrle` (`8.1M Ir`), while M2+M3+M4 eliminate `#2485`'s pow2 `edges` padding (`-112..256 KiB`), `chase_buf` (`-6 KiB`), `Orig16K` fill, and `text.bz2` regression. **Lowest Callgrind `Dw` (`31.01M`, `-21.0%` vs `C4`, `-64.7%` vs `C0`), `memset_Dw` (`1.19M`, `-84.8%` vs `C4`, `-94.4%` vs `C1`, `-25.1%` vs `C3`), `L2_DLmr` (`867.4K`), `L2_DLmw` (`808.2K`) of all 16 arms.** **Lowest `wikidata.bz2` Open heap (`1,725.8 KiB`: `-410.4 KiB` vs `C4`, `-452.3 KiB` vs `C1`, `-118.0 KiB` vs `C3`).** Dual-build `wikidata.bz2` confirmation: **`U10` = `567.29 ms` (`369.7 MB/s`, `0.8967×` vs `C4`) `1T default` / `525.60 ms` (`399.0 MB/s`, `0.9275×` vs `C4`, `7/7` wins) `1T JCC-32B`**; **`U9` = `569.90 ms` (`0.8788×`, `7/7`) `cold16 default` / `544.30 ms` (`0.9348×`, `7/7`) `cold16 JCC-32B` / `290.26 ms` (`722.5 MB/s`, `0.8694×` vs `C2`, `+43.5%` vs `C0`) `par2 JCC-32B`**! Isolated `VmHWM` (`t=1..12`): `24.4–58.4 MiB` (`-35%..-69%` vs `C0_ship`, `-17%..-24%` vs `C1_2391` at `t=8..12`). |

**Physical i9-10900K transfer:** `UNKNOWN` (2-vCPU Xeon VM measurements + deterministic Valgrind Callgrind `L2_256K`/`L3_2M` are diagnostic only; Section 7 specifies the ready-to-wire schema-2 cooperative i9 transfer test once `workstation-podman-housing` PR #2482 deploys).

---

## 2. Rule 0 Exactness, Safety, and Disassembly Verification

- **Build & lints:**
  - `cargo fmt --check`: **PASS**
  - `cargo clippy --release --all-targets -- -D warnings`: **PASS** (`0` warnings)
  - `cargo test --release --lib`: **7/7 PASS** (`miri_outq_wire_and_wire_xor`, `wire_and_wire_xor_small_and_span_boundaries`, `wire_and_wire_xor_overflow_and_epoch_boundaries`, `u16_outq_all_layouts_and_epochs`, `swar_unrle_exact_offsets_runs_and_errors`, `malformed_errorkind_parity_13_of_13` across `1T` + `4T`, `synthetic_all_arms_exact_and_monotonic_len_held`).
- **Bit-exact SHA-256 & differential `edges` parity (`data/verify_default.txt`, `data/verify_jcc32b.txt`):**
  - Pinned `wikidata.bz2` (431 blocks, `11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` -> `209,700,196 B`, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), `w00.bz2` (37 blocks, `19,800,013 B`, SHA-256 `407d75fe5664e1a208b74790fd9d1b500d0d04253104f5365e2e8a6eb904ea56`), and all 6 adversarial guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`): **100% SHA-256 PASS across `1T`, `1T --cold16`, and `par2` on BOTH `default` and `JCC-32B` builds** (plus `U9`/`U10` verified across `wikidata.bz2`, `w00.bz2`, and all 6 guards on both builds).
  - Differential Open-edges verification (`--edges`): **`EDGES_EXACT: 215 streamed Open blocks bit-exact across Aos6/DirectP32/Aos6U128/Aos4U128`**.
- **Compiler disassembly audit (`data/objdump_default.txt`):**
  - `chase_batch_stride256_clamped::<8, 18>` (after typing `m1: usize`): **0/8 inner-loop panic bounds checks** (every lane compiles to `cmp %rX,%rsi; cmovb %rsi,%rX; mov (%rdi,%rX,4),%reg`), 1-uop `shr $0x12`, single `tape` base register `%rcx` with immediate displacements `0x000, 0x200, ..., 0xe00`.
  - `unrle_swar_into_buf`: autovectorizes under `#![forbid(unsafe_code)]` to 128-bit SSE2 `movdqu` + 3× `pcmpeqb` + 2× `pand` + `pmovmskb` (a `4.0×` instruction cut from the initial carry-free `u64` SWAR `140.5M Ir` down to `35.0M Ir`, before the `detect_run32` unroll regressed to `62M Ir` due to XMM register pressure — confirming `16-byte` SSE2 as the safe-Rust ceiling without `unsafe` AVX2).
- **Stage 1.5 parallel pool bug caught & fixed:** Initial `par2` measurements used `cap = threads.min(8)`, which set `cap = 2` at `t = 2` and serialized 2-thread execution (`536–580 ms` vs `C1_2391` `309 ms`) due to zero double-buffering slack. Changing the L3-bounded cap to `(threads * 2).min(8)` restores full 2× double-buffering at `t = 2..4` (`cap = 4 / 8`) while keeping the strict `cap = 8` RSS bound at `t = 8, 10, 12`.

---

## 3. Stage 1 Mechanistic Attribution (Valgrind Callgrind on `w00.bz2`, 37 Real Wikidata Blocks)

All 16 arms measured deterministically under both `L2_256K` (`I1=32K, D1=32K, LL=256K`) and `L3_2M` (`LL=2M`) with exact `callgrind_annotate` self-cost attribution (`data/callgrind_totals.tsv`, `data/callgrind_funcs.tsv`).

### 3.1 Whole-Program Counters (`w00.bz2`, `19,800,013 B` raw)

| Arm | `Ir` | `Dw` | `memset_Dw` | `L2_256K DLmr` | `L2_256K DLmw` | `L3_2M DLmr` | `L3_2M DLmw` | `Bcm` | `w00` Open Heap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C0_ship` | 392.72M | 87.80M | 21.22M | 3,332,239 | 2,810,409 | 90,210 | 1,684,814 | 1,012,503 | 0.0 KiB |
| `C1_2391` | 300.74M | 53.62M | 21.25M | 970,781 | 1,203,459 | 47,533 | 183,004 | 1,215,278 | 1,073.6 KiB |
| `C2_2483_hdr` | 292.17M | 45.03M | 14.04M | 943,482 | 1,068,387 | 37,472 | 106,077 | 1,215,611 | 1,073.6 KiB |
| `C3_2485_m3_ovl` | **275.07M** | 31.72M | 1.59M | 911,212 | 864,523 | **33,982** | 166,776 | 1,224,268 | 1,351.0 KiB |
| `C4_2487_v7_smart` | 297.67M | 39.25M | 7.85M | 925,916 | 959,617 | 36,606 | 98,616 | 1,202,885 | 1,023.6 KiB |
| `A1_mono_swar` | 352.82M | 37.99M | 2.23M | 941,342 | 891,601 | 47,235 | 155,926 | **1,199,986** | 1,023.6 KiB |
| `A2_stride_clamp_k8` | 284.29M | 37.43M | 7.85M | 897,324 | 957,051 | 36,823 | 92,205 | 1,207,137 | 1,019.6 KiB |
| `A2c_stride_pow2_k8` | 281.51M | 37.95M | 7.85M | 912,999 | 973,000 | 40,896 | 121,921 | 1,207,314 | 1,019.6 KiB* |
| `A3_u128_aos6` | 283.52M | 37.09M | 7.54M | 891,691 | 955,545 | 36,855 | 93,891 | 1,208,087 | 1,019.6 KiB |
| `A3b_u128_aos4` | 286.46M | 36.65M | 7.45M | 871,458 | 904,000 | 34,236 | **80,236** | 1,207,563 | **939.6 KiB** |
| `U1_unified_smart_L16` | 283.54M | 37.09M | 7.54M | 891,690 | 955,576 | 36,873 | 94,469 | 1,208,583 | 1,019.6 KiB |
| `U2_unified_mono_L16` | 337.96M | 35.70M | 1.91M | 906,218 | 887,335 | 47,299 | 152,455 | 1,205,483 | 1,019.6 KiB |
| `U5_unified_aos4_mono_L16` | 340.41M | 34.77M | 1.83M | 879,176 | 828,470 | 42,720 | 103,370 | 1,205,135 | **939.6 KiB** |
| `U6_unified_aos4_smart_L16` | 286.48M | 36.65M | 7.45M | 871,501 | 904,013 | 34,240 | 80,335 | 1,208,109 | **939.6 KiB** |
| **`U9_ovl_clamped_aos6_L16`** | 277.16M | 31.45M | 1.28M | 889,560 | 859,818 | 39,424 | 167,975 | 1,223,379 | 1,345.0 KiB |
| **`U10_ovl_clamped_aos4_L16`** | 280.10M | **31.01M** | **1.19M** | **867,439** | **808,174** | 37,894 | 122,364 | 1,224,787 | 1,265.0 KiB |

*\*On full `wikidata.bz2` (431 blocks, peak `m = 228K`), `A2c_stride_pow2_k8` and `C3_2485_m3_ovl` allocate `1,024.0 KiB` for `edges` vs exact `912.0 KiB` (`-112.0 KiB`) in `A2`/`U1`/`U6`/`U9`/`U10`, making `U9`/`U10` the lowest total Open heap on `wikidata.bz2` at `1,725.8 KiB` vs `1,843.8 KiB` (`C3`), `2,136.2 KiB` (`C4`), and `2,178.1 KiB` (`C1`).*

### 3.2 Key Per-Function Mechanism Deltas (`L3_2M`, `w00.bz2`)

- **M2 `chase` (`chase_batch_stride256_clamped::<8, BITS>` vs `C4` `chase_batch_direct_var::<12>`):** `Ir`: `31,303,522 -> 10,413,053` (**`-66.7%`**); `Dw`: `3,208,695 -> 774,731` (**`-75.9%`**); `L3_DLmw`: `1,753 -> 176` (**`-90.0%`**); `Bcm`: `1,111 -> 1..3` (**`-99.7%`**).
- **M3 `induced` (`Aos6DirectP32U128` vs `C4` `Aos6DirectP32NoPairs`):** `Ir`: `11,961,365 -> 10,513,786` (**`-12.1%`**); `Dw`: `1,368,544 -> 1,100,222` (**`-19.6%`**); `Bcm`: `89,967 -> 57,968` (**`-35.6%`**); `memset_Dw` drops `-311K` (`100%` of `Orig16K` `16 KiB/block` `.fill(0)`).
- **M3 `Aos4` `eliminate` (`U6`/`U10` vs `U1`/`U9`):** `Dw`: `1,646,795 -> 721,436` (**`-56.2%`**); `L3_DLmw`: `3,063 -> 0` (**`-100%`**).
- **M1 `unrle` vs `memset`:** `MonoOutSwar` cuts `memset_Dw` from `7.85M` (`C4`) to `1.83M` (`U5`, `-76.7%`, with `0` recycled-slot `OutQ16` `memset` across `21/21` recycled Open blocks), while `U10` (`OverlayU16Chunk512` + `u128 PerChFull`) goes even lower to **`1.19M` (`-84.8%` vs `C4`, `-94.4%` vs `C1`)** while retaining shipped AVX2 `mibz2::rle::unrle_avx2_2load` (`8.1M Ir` vs `35.0M..62M Ir` safe SSE2).
- **Limit `L` (`16` vs `24` vs `32`, Stage 1 Callgrind):** `L=24` and `L=32` reduce `Bcm` (`1.21M -> 1.08M -> 0.98M`) at a severe `L2_256K` / `L3_2M` miss penalty (`L2_DLmr`: `861K -> 1,141K (+32.6%) -> 1,517K (+76.2%)`; `L3_DLmw`: `121K -> 155K -> 201K`), confirming `L=16` as the L2/L3-optimal production default.

---

## 4. Stage 2 Dual-Build Paired Confirmation (`wikidata.bz2`, 209.7 MB, 7 Rounds `COLD64M`)

### 4.1 Single-Thread (`1T`) and 16-Slot Cold Ring (`1T --cold16`)

Reference arm for paired ratios: `C4_2487_v7_smart` (`#2487` `NoClearSmart460K` + `Direct12` + `Aos6DirectP32NoPairs`).

| Arm | `1T default` CPU ms (ratio vs C4 `[95% CI]`, wins) | `1T --cold16 default` CPU ms (ratio, wins) | `1T JCC-32B` CPU ms (ratio, wins) | `1T --cold16 JCC-32B` CPU ms (ratio, wins) | `wikidata` Open Heap |
|---|---:|---:|---:|---:|---:|
| `C0_ship` | 776.77 (`1.217×`, 0/7) | 754.86 (`1.194×`, 0/7) | 751.11 (`1.333×`, 0/7) | 765.58 (`1.320×`, 0/7) | 0.0 KiB |
| `C1_2391` | 615.49 (`0.947×`, 5/7) | 642.93 (`0.991×`, 4/7) | 580.28 (`0.998×`, 4/7) | 618.40 (`1.074×`, 2/7) | 2,178.1 KiB |
| `C2_2483_hdr` | 607.85 (`0.939×`, 6/7) | 614.68 (`0.963×`, 7/7) | 551.32 (`0.979×`, 5/7) | 595.62 (`1.019×`, 3/7) | 2,178.1 KiB |
| `C3_2485_m3_ovl` | 590.00 (`0.924× [0.881,0.945]`, 7/7) | 570.85 (`0.896× [0.868,0.921]`, 7/7) | **523.93** (`0.931× [0.889,0.940]`, 7/7) | 555.44 (`0.959× [0.922,0.963]`, 7/7) | 1,843.8 KiB |
| `C4_2487_v7_smart` | 641.80 (`1.000×`) | 637.95 (`1.000×`) | 571.32 (`1.000×`) | 582.29 (`1.000×`) | 2,136.2 KiB |
| `U1_unified_smart_L16` | 606.31 (`0.940× [0.911,0.947]`, 7/7) | 610.87 (`0.957× [0.940,0.996]`, 7/7) | 549.22 (`0.943× [0.922,0.989]`, 6/7) | 558.92 (`0.949× [0.938,0.991]`, 6/7) | 2,132.2 KiB |
| `U5_unified_aos4_mono_L16` | 679.52 (`1.053× [1.039,1.122]`, 0/7) | 681.29 (`1.061× [1.045,1.125]`, 0/7) | 628.90 (`1.122× [1.071,1.131]`, 0/7) | 667.74 (`1.122× [1.106,1.164]`, 0/7) | 2,132.2 KiB |
| `U6_unified_aos4_smart_L16` | 595.15 (`0.931× [0.920,0.990]`, 6/7) | 612.38 (`0.952× [0.904,1.027]`, 4/7) | 567.68 (`0.973× [0.929,0.998]`, 6/7) | 583.33 (`0.994× [0.975,1.031]`, 4/7) | 2,132.2 KiB |
| **`U9_ovl_clamped_aos6_L16`** | 583.21 (`0.918× [0.869,0.936]`, **7/7**) | **569.90** (`0.879× [0.867,0.942]`, **7/7**) | 532.56 (`0.931× [0.915,0.940]`, **7/7**) | **544.30** (`0.935× [0.911,0.952]`, **7/7**) | **1,725.8 KiB** |
| **`U10_ovl_clamped_aos4_L16`** | **567.29** (`0.897× [0.859,0.913]`, 6/7) | 579.84 (`0.885× [0.872,0.959]`, **7/7**) | 525.60 (`0.928× [0.866,0.945]`, **7/7**) | 555.63 (`0.930× [0.911,0.979]`, **7/7**) | **1,725.8 KiB** |

- **`U9`** wins **28/28** paired `1T` + `cold16` rounds across both builds (`0.879–0.935×` vs `C4`, `-2.0%` vs `C3` on `cold16 JCC-32B`, **`-118 KiB` smaller Open heap than `C3`**).
- **`U10`** wins **27/28** paired rounds (`369.7 MB/s` `default`, **`399.0 MB/s` `JCC-32B`** with `1.83%` IQR = **`+42.9%` faster than `C0_ship`** and **`-3.8%` vs `C3` on `1T default`**), at the same **`1,725.8 KiB`** Open heap (`-410 KiB` vs `C4`) and with **`-26.6%` lower `L3_2M DLmw`** than `C3`/`U9`.

### 4.2 Parallel 2-Thread (`par2`) on `wikidata.bz2` (7 Rounds `COLD64M`, `cap = (threads*2).min(8)`)

Reference arm: `C2_2483_hdr` (`#2483` header-routed pool).

| Arm | `par2 default` wall ms (`MB/s`, ratio vs C2 `[95% CI]`) | `par2 JCC-32B` wall ms (`MB/s`, ratio vs C2 `[95% CI]`) |
|---|---:|---:|
| `C0_ship` | 441.26 (`475.2 MB/s`, `1.287×`) | 416.43 (`503.6 MB/s`, `1.268×`) |
| `C1_2391` | 351.26 (`597.0 MB/s`, `0.983×`) | 324.28 (`646.7 MB/s`, `1.002×`) |
| `C2_2483_hdr` | 348.29 (`602.1 MB/s`, `1.000×`) | 323.10 (`649.0 MB/s`, `1.000×`) |
| `C3_2485_m3_ovl` | 322.46 (`650.3 MB/s`, `0.908× [0.865,0.998]`) | 312.11 (`671.9 MB/s`, `0.941× [0.927,1.122]`) |
| `C4_2487_v7_smart` | 334.81 (`626.3 MB/s`, `0.966× [0.946,1.031]`) | 314.40 (`667.0 MB/s`, `0.990× [0.947,1.138]`) |
| `U1_unified_smart_L16` | 322.68 (`649.9 MB/s`, `0.927× [0.856,0.995]`) | 313.25 (`669.4 MB/s`, `0.944× [0.871,1.108]`) |
| `U5_unified_aos4_mono_L16` | 394.76 (`531.2 MB/s`, `1.095×`) | 353.35 (`593.5 MB/s`, `1.115×`) |
| `U6_unified_aos4_smart_L16` | 323.76 (`647.7 MB/s`, `0.966×`) | 316.93 (`661.7 MB/s`, `0.955×`) |
| **`U9_ovl_clamped_aos6_L16`** | 317.12 (`661.3 MB/s`, `0.878× [0.850,1.016]`) | **290.26 (`722.5 MB/s`, `0.869× [0.843,0.960]`, 6/7)** |
| **`U10_ovl_clamped_aos4_L16`** | **316.60 (`662.4 MB/s`, `0.897× [0.873,1.007]`)** | 304.21 (`689.3 MB/s`, `0.958× [0.829,1.055]`) |

---

## 5. Adversarial Guard Matrix (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`)

All 6 guards verified across BOTH `default` and `JCC-32B` (`data/stage2_text_*.txt`, `data/stage2_guards_*.txt`):

| Guard (`1T` CPU ms `default` / `JCC-32B`) | `C0_ship` | `C2_2483_hdr` | `C3_2485_m3_ovl` | `C4_2487_v7_smart` | `U1` | `U6` | **`U9`** | **`U10`** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`text` `1T`** (15.9 MB) | 99.1 / 87.8 | 95.9 / 87.7 | **181.5 / 160.0** | **183.9 / 175.8** | 95.9 / 87.8 | 95.9 / 92.0 | 99.8 / 95.0 | **94.2 / 92.0** |
| **`text` `par2` wall** | 68.3 / 68.2 | 61.5 / 60.5 | **109.6 / 103.5** | **111.2 / 108.9** | 62.5 / 61.1 | **54.5 / 57.3** | 61.4 / 62.3 | **58.9 / 59.5** |
| **`records` `1T`** (9.6 MB) | 215.3 / 227.8 | 216.5 / 203.9 | 207.0 / 206.8 | 197.2 / 203.9 | 209.7 / 200.0 | 217.0 / 215.9 | 206.6 / 223.9 | 219.9 / 208.0 |
| **`random` `1T`** (8.0 MB) | 201.3 / 203.6 | 198.1 / 190.6 | 178.9 / 183.5 | 179.2 / 176.3 | 183.9 / 179.6 | 190.1 / 187.3 | 179.8 / 179.8 | 191.9 (JCC) |
| **`runs` `1T` wall** (10.0 MB) | 6.1 / 6.5 | 6.9 / 7.1 | 6.5 / 6.6 | 6.8 / 6.7 | 7.1 | 7.2 | 6.7 | 6.9 |
| **`pattern` `1T` wall** (19.6 MB) | 50.1 / 50.7 | 7.3 / 7.5 | 8.6 / 7.8 | 7.0 / 6.9 | 6.9 / 6.7 | 6.8 / 6.7 | 6.8 / 6.8 | 6.9 / 7.0 |
| **`onebyte` `1T` wall** (20.0 MB) | 10.0 / 10.0 | 6.1 / 5.9 | 6.5 / 6.8 | 5.6 / 6.1 | 5.7 / 6.1 | 6.1 / 6.0 | 6.9 / 7.2 | 6.6 / 6.8 |

- **`text.bz2` rescue:** `C3_2485_m3_ovl` and `C4_2487_v7_smart` (without M4 `V3_rescue`) regress **`+85–90%`** on `text.bz2` (`160–184 ms` `1T`, `104–111 ms` `par2`). With M4 `V3_rescue`, `U1`/`U6`/`U9`/`U10` route `14/15` full blocks directly to `NonOpenRuns` (`92–95 ms` `1T`, **`54.5–62.3 ms` `par2` — beating `C0_ship` by `-10%..-20%`!**).
- **`records` & `random`:** `0.0 KiB` Open heap (`11/11` and `9/9` header-routed), parity with `C2_2483_hdr`, faster than `C0_ship`.
- **`pattern` & `onebyte`:** `6×–7×` faster than `C0_ship` on `pattern`, `1.4×–1.7×` faster on `onebyte`.

---

## 6. Isolated-Process `VmHWM` Sweep (`t ∈ {1, 4, 8, 10, 12}`)

Measured in fresh isolated OS processes (`data/vmhwm_wikidata.tsv`, `data/vmhwm_text.tsv`):

| Corpus & Arm | `t = 1` | `t = 4` | `t = 8` | `t = 10` | `t = 12` | Peak Open Heap (`t=12`) |
|---|---:|---:|---:|---:|---:|---:|
| **`wikidata.bz2` `C0_ship`** | 48.0 MiB | 113.0 MiB | 76.0 MiB | 85.0 MiB | 89.5 MiB | 0.0 KiB |
| **`wikidata.bz2` `C1_2391`** (uncapped `2t`) | 24.5 MiB | 36.8 MiB | 57.6 MiB | 69.3 MiB | 77.2 MiB | 2,188.6 KiB |
| **`wikidata.bz2` `C2_2483_hdr`** | 24.5 MiB | 35.6 MiB | 47.6 MiB | 56.7 MiB | 57.2 MiB | 2,190.3 KiB |
| **`wikidata.bz2` `C3_2485_m3_ovl`** | 24.5 MiB | 35.4 MiB | 48.6 MiB | 54.3 MiB | 59.9 MiB | 1,845.4 KiB |
| **`wikidata.bz2` `C4_2487_v7_smart`** | 24.5 MiB | 35.4 MiB | 48.9 MiB | 51.7 MiB | 58.5 MiB | 2,138.3 KiB |
| **`wikidata.bz2` `U9_ovl_clamped_aos6_L16`** | 24.6 MiB | 35.4 MiB | 48.3 MiB | 55.4 MiB | **58.3 MiB** | **1,725.8 KiB** |
| **`wikidata.bz2` `U10_ovl_clamped_aos4_L16`** | **24.4 MiB** | **35.2 MiB** | **47.8 MiB** | **52.6 MiB** | **58.4 MiB** | **1,727.8 KiB** |
| **`text.bz2` `C0_ship`** | 18.4 MiB | 57.2 MiB | 89.3 MiB | 98.7 MiB | 112.0 MiB | 0.0 KiB |
| **`text.bz2` `C3_2485_m3_ovl`** (no hdr route) | 24.8 MiB | 65.8 MiB | 83.0 MiB | 93.9 MiB | 103.3 MiB | 892.0 KiB |
| **`text.bz2` `U1`/`U6`** (hdr route, no ovl) | **16.3 MiB** | **49.1 MiB** | **80.4 MiB** | **90.4 MiB** | 103.4 MiB | **74.0 KiB** |
| **`text.bz2` `U9`/`U10`** (hdr route + ovl) | 17.1 MiB | 49.2 MiB | 83.3 MiB | 90.5 MiB | **102.3 MiB** | 892.0 KiB* |

*\*On `text.bz2`, `U9`/`U10` only touch `shared_u16` (`560 KiB`) on the single trailing half-block (`14/15` full blocks never allocate `open_core::Kernel`), cutting `text.bz2` `t=1`/`t=4` `VmHWM` by `-7.7 MiB` / `-16.5 MiB` vs `C3_2485_m3_ovl` and `-1.1 MiB` / `-7.9 MiB` below `C0_ship`.*

---

## 7. Ready-to-Wire Physical i9-10900K Transfer Plan (Post-Podman Deployment)

Respecting `workstation-podman-housing` (PR #2482), zero physical i9-10900K runs were queued. Once the housed runner deploys, a single bounded schema-2 cooperative probe (`~90 s`, 7 arms × `t ∈ {1, 4, 8, 10}` on pinned `wikidata.bz2` + `text.bz2` + `perf stat` L1/L2/LLC/IPC/branch-misses) settles the two remaining physical-hardware questions:

1. **Arms:** `C0_ship`, `C2_2483_hdr`, `C3_2485_m3_ovl`, `C4_2487_v7_smart`, `U1_unified_smart_L16`, `U9_ovl_clamped_aos6_L16`, `U10_ovl_clamped_aos4_L16`.
2. **Questions settled on physical 10-core Comet Lake (`256 KiB` L2/core, `20 MiB` shared L3):**
   - Does **`U10` (`Aos4`, `-26.6%` `L3_2M DLmw`, `-56.2%` `eliminate Dw`)** beat **`U9` (`Aos6`, `-2.9M Ir`)** at `t = 8..10` under real `20 MiB` shared L3 contention?
   - Does **`U9`/`U10`** (`OverlayU16Chunk512` + `Stride256Clamped8` + `u128 PerChFull` + `V3_rescue`) preserve its dual-build `-7%..-13%` advantage over `C4`/`C2` and `-2%..-7%` advantage over `C3` at `-118..-410 KiB/worker` Open heap across `t ∈ {1, 4, 8, 10}`?
   - Separate follow-up option for root `src/rle.rs`: adding an in-place `&mut [u8]` slice-cursor overload to shipped AVX2 `rle::unrle_into_slice` would test whether `MonotonicOutBuf` + AVX2 `unrle` can match `U9`/`U10`'s zero-`memset` speed without the `560 KiB` private `shared_u16` buffer (an exact `0 B` Open-outq alternative).
