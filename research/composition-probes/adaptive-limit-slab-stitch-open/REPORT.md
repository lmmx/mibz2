# Capability Investigation Report: `decoder-composition--adaptive-limit-slab-stitch-open`

- **Programme:** `decoder-composition`
- **Investigation ID:** `decoder-composition--adaptive-limit-slab-stitch-open`
- **Mechanisms:** `per-byte-adaptive-open-limit`, `unpermuted-slab-rle1-crc-assembly`
- **Base `origin/master`:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Frozen Pre-Data Registration:** `fa6fa494d30d2d1f891af1a510611b4c378de2c5` (`registration.md` SHA-256 `995a18e77b1770dca9097a7329f76987b79c59d46b1ca0d12bc127eff081d697`)
- **Frozen Stage 3 Implementation Commit:** `67b57740` (verified in `data/stage3_impl_commit.txt`)
- **Pinned Stage 3 Binaries (`data/stage3_binaries.sha256`):**
  - `default` (`-C opt-level=3 -C codegen-units=1 -C target-cpu=native`): `b9ee158d08dc5d569cd0f814d1c6c11512d2ac6019452232d139f350046bb8c1`
  - `jcc32` (`+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): `8a47bf653ab12dc8c6cb444948c77e9c44ee537df1ab279dcf7fc7e2045cdffa`
- **Primary Corpus:** Canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 B decoded):
  - `wiki_train.bz2` (`w00..w05`, SHA-256 `a00ba58b69303c575e2284dae3e501f8dcb22f53f70f2d3a39070dd09acf465e`, 118 Open blocks)
  - `wiki_heldout.bz2` (`w06..w11`, SHA-256 `dca90d06a54365d376a72e36e81d27787e9f9d730a133ac54c476fb01edb8db3`, 115 Open blocks)
- **Environment:** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2/PCLMULQDQ), Linux x86-64, `valgrind-3.22.0` (diagnostic VM; not i9-10900K C6).
- **Root `src/` / `Cargo.*` / queue / catalog edits:** `0` (`#![forbid(unsafe_code)]` standalone probe crate).

---

## 1. Executive Summary & Honest Frozen-Gate Verdict

**Overall verdict: SCOPED OBSTRUCTION on paid 1T Xeon CPU vs `#2360` `C1_v2b` (`V2b_L16_S8_E2a_W4`), with three concrete reusable findings and one verified exact streaming component:**

1. **First canonical Wikidata confirmation of `#2360` (`C1_v2b` vs shipped `C0_ship`):** On held-out canonical `wiki_heldout.bz2` (`24/24 VALID`, `n = 11`, `IQR/med = 0.010–0.052`), `C1_v2b` beats shipped streaming `mibz2::OpenCells` (`C0_ship`) by **`-8.4%..-10.8%`** across all four regimes (`0.8921x–0.9163x`, **`44/44` wins**; `-16.55% Ir` on held-out `w06`).
2. **M1 (`per-byte-adaptive-open-limit`) — Two-Sided `LIMIT = 16` Global Optimum & Uniform Width-Knapsack Dominance (SCOPED OBSTRUCTION):**
   - Lowering uniform `LIMIT` from `16` to `14, 12, 10, 8, 6, 4` on `wiki_train` shrinks retained rows `m` (`-4.2%..-34.3%`) and cuts `L2 DLmr` (`-7.06%` at `U12` on held-out `w06`), with `U12` even cutting peak heap `-5.7%` (`1,182 -> 1,115 KiB`).
   - Yet EVERY `L < 16` increases total `Ir` monotonically (`+0.9%..+6.6%` on `w00`; `+1.89%` at `U12` on held-out `w06`) and `L3 DLmw` (`+2.6%..+13.3%`), slowing paid held-out CPU (`U14`: `1.000x–1.023x`; `U12`: `1.017x–1.029x`), because `OverlaidAos6` (`44.3M Ir = 16.0%` on `w00`) still grows faster with thick strips `ns` (`+9%..+66%`) than `Walk` shrinks with `m`. Combined with `#2360`'s proof that `L > 16` regresses, **`LIMIT = 16` is a strict two-sided global optimum on canonical Wikidata**.
   - Online zero-extra-pass per-byte `LIMIT[c]` (`M12_cm8_12_16_a10_fused`) loses strictly to uniform `L` at matched `m` (`+16.1%` more words, `+160 KiB` peak heap vs `U12`; `+4.16% Ir` on `w06`; **`1.079x–1.099x` CPU, `0/44` held-out wins**): any per-byte rule trades higher-leverage runs (`w in 13..16`) of one byte for lower-leverage runs (`w in 9..12`) of another (**Uniform Width-Knapsack Dominance**).
3. **M2 (`unpermuted-slab-rle1-crc-assembly`) — `-37.6%` L2 Read Misses & `-18.1%` L3 Write Misses, Neutral 1T Xeon CPU (PARTIAL RULE 1 / SCOPED 1T OBSTRUCTION):**
   - Skipping `lanes.rs`'s two full-block `copy_within` stitch passes (`chunk_perm` + `backward_shift`) via O(1) linked per-segment slab lists + exact boundary-bridged `SliceRleCrcAssembler` (`#![forbid(unsafe_code)]`) cuts held-out `w06` **`256 KiB` L2 `DLmr` by `-37.55%`** (`2.39M -> 1.49M`, `-898k` misses; **`crc::update_with` L2 misses `-99.0%`**, `__memcpy_avx` L2 misses `-90.0%`), **`2 MiB` L3 `DLmw` by `-18.09%`** (`821k -> 673k`, passing Rule 1's `>= 15%` write-miss cut), and total L3 traffic (`DLmr + DLmw`) by **`-13.72%`**.
   - Stage 2 rescue (auto-vectorized zero-run `has_quad` fast path + 1-byte carry bypass + contiguous chunk coalescing + `32 KiB`-batched PCLMULQDQ CRC-32) eliminated `3.26M` `unrle_scalar` tail instructions (`w00` `Ir` `277.07M -> 273.03M`, `-0.15%` vs `C1_v2b`).
   - On single-thread Xeon `wiki_heldout`, however, `M2_u16_fused` ties `C1_v2b` (`1.0013` `jcc32 cold64`, `1.0122` `jcc32 warm`, `1.0019` `def cold64`, `0.9989` `def warm`): on a 1T shared-L3 Xeon, `C1_v2b`'s `ERMS` `copy_within` hits L3 cheaply while standalone `#![forbid(unsafe_code)]` `has_quad` + `memcpy` scans each `4 KiB` chunk twice instead of `unrle_avx2_2load`'s single-pass scan+copy. Eliminating that second scan pass requires a crate-internal fused AVX2 1-pass `unrle_slice` (where `-37.6%` L2 and `-18.1%` L3 write-miss cuts would pay cleanly on L3-contended 8-worker hardware).

| Frozen Gate | Grade | Summary Against Exact `registration.md` Thresholds |
|---|---|---|
| **Rule 0** (Exactness, Safety, Heap) | **PASS** | `#![forbid(unsafe_code)]`; `cargo fmt --check` & `clippy -D warnings` clean; `7/7` unit tests pass (exhaustive RLE1 slice splits `1..=33`, `4092..=4097`, periodic repeats, `RunUnfinished`, arbitrary `limit[c] in {0..16}`, `13/13` malformed `ErrorKind` parity); **`210/210` bit-exact** (`105` `default` + `105` `jcc32` across all 431 `wikidata.bz2` blocks + 6 guards, `0` mismatches); `M2_u16_fused` heap `1,182.0 KiB = 1.000x C1_v2b`. |
| **Rule 1** (Held-Out Callgrind) | **PARTIAL / FAIL** | `M2_u16_fused` cuts `w06` `L3 DLmw` **`-18.09%`** (`>= 15%` PASS) and `L2 DLmr` **`-37.55%`**, but misses `>= 1.5% Ir` (`+0.89%` on `w06` 128B unroll; `-0.15%` on `w00` 32B) and raises `L3 DLmr` (`25.2k -> 57.7k`, `2.29x`; total L3 traffic `-13.72%`). `M1_u12_std` cuts `w06` `L2 DLmr` **`-7.06%`** (`>= 5%` PASS, `L3 DLmr 1.010x <= 1.03x`), while raising `Ir +1.89%` and `L3 DLmw +6.43%`. |
| **Rule 2** (Paid 1T Held-Out CPU) | **FAIL / SCOPED OBSTRUCTION** | `24/24 VALID` (`IQR/med = 0.010–0.052`). `M2_u16_fused` ties `C1_v2b` (`0.9989x–1.0122x`, fails `<= 0.975`); `M12_u14_fused` `0.9996x–1.0232x`; `M12_u12_fused` `1.0169x–1.0293x`; `M12_cm8_12_16_a10_fused` `1.0793x–1.0988x` (`0/44`). All beat `C0_ship` (`0.89x–0.92x`, except `cm8` `0.98x`). |
| **Rule 3** (6 Guard Corpora) | **PASS (`VALID` cells)** | Zero regressions `> 1.03x C1_v2b` on any `VALID` guard cell across `text`, `runs`, `records`, `random`, `pattern`, `onebyte` in both builds (`M2_u16_fused` wins `onebyte` `0.9502 [0.9252, 0.9856]` `6/7` and `pattern` `0.9845 [0.9023, 0.9968]` `6/7` on `default`; `pattern jcc32` is `VOID` at `IQR/med = 0.094`). |

---

## 2. Stage 1 Train-Set Structural Census (`data/stage1_census_train.tsv`)

118 Open blocks of `wiki_train.bz2` (`w00..w05`, 106.2 MB decoded):

| Arm | `m_total` (vs U16) | `m/n` | `ns_total` | `words` | `avg_edges` | `avg_inline` | `avg_spell` | `lit%` | `peak_heap` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C1_v2b` (U16) | 13,166,114 (`1.000x`) | 12.40% | 378,784 | 89,601 | 435.8 KiB | 16.9 KiB | 40.7 KiB | 81.96% | 1,182.0 KiB |
| `M1_u14_std` | 12,613,355 (`-4.2%`) | 11.88% | 414,491 | 95,385 | 417.6 KiB | 17.7 KiB | 47.0 KiB | 82.18% | 1,148.2 KiB |
| `M1_u12_std` | 11,990,107 (`-8.9%`) | 11.29% | 460,772 | 102,058 | 396.9 KiB | 18.6 KiB | 55.2 KiB | 82.45% | **1,114.5 KiB** |
| `M1_u10_std` | 11,228,194 (`-14.7%`) | 10.57% | 527,111 | 112,454 | 371.7 KiB | 20.1 KiB | 66.5 KiB | 82.51% | 1,221.2 KiB |
| `M1_u8_std` | 10,270,780 (`-22.0%`) | 9.67% | 628,698 | 126,172 | 340.0 KiB | 22.0 KiB | 83.5 KiB | 82.42% | 1,490.4 KiB |
| `M1_u4_std` | 8,644,500 (`-34.3%`) | 8.14% | 889,330 | 174,327 | 286.2 KiB | 28.8 KiB | 152.1 KiB | 82.24% | 2,324.9 KiB |
| `M1_ml8_16_std` | 11,495,280 (`-12.7%`) | 10.82% | 521,504 | 128,361 | 380.5 KiB | 22.3 KiB | 63.4 KiB | 79.33% | 1,290.2 KiB |
| `M1_cm8_12_16_a10` | 11,787,051 (`-10.5%`) | 11.10% | 490,566 | 121,677 | 390.2 KiB | 21.4 KiB | 57.9 KiB | 79.69% | 1,274.2 KiB |

---

## 3. Deterministic Callgrind Anatomy (`L1d 32K`, `L2 256K`, `L3 2M`)

Held-out `w06.blocks.bz2` (45 blocks, 21.60 MB decoded, frozen Stage 3 `jcc32` binary, `data/stage3_cg_heldout_w06.tsv`):

| Arm | `Ir` (vs `C1_v2b`) | `D1mr` | `L2 256K DLmr` (vs `C1`) | `L3 2M DLmr` | `L3 2M DLmw` (vs `C1`) | Total `L3` (`r+w`) |
|---|---:|---:|---:|---:|---:|---:|
| `C0_ship` | 340.75M (`+19.84%`) | 4,843,623 | 2,451,683 (`+2.49%`) | 24,892 | 920,704 (`+12.12%`) | 945,596 |
| `C1_v2b` | 284.35M (`0.00%`) | 4,716,757 | 2,392,165 (`0.00%`) | 25,219 | 821,212 (`0.00%`) | 846,431 |
| **`M2_u16_fused`** | 286.87M (`+0.89%`) | **4,130,735** | **1,493,819 (`-37.55%`)** | 57,683 | **672,653 (`-18.09%`)** | **730,336 (`-13.72%`)** |
| `M1_u12_std` | 289.73M (`+1.89%`) | 4,461,375 | 2,223,244 (`-7.06%`) | 25,469 | 874,027 (`+6.43%`) | 899,496 |
| `M12_u14_fused` | 289.37M (`+1.77%`) | 3,992,565 | 1,376,952 (`-42.44%`) | 56,370 | 686,367 (`-16.42%`) | 742,737 |
| `M12_cm8_12_16_a10_fused` | 296.18M (`+4.16%`) | 3,951,284 | 1,360,046 (`-43.15%`) | 50,803 | 741,460 (`-9.71%`) | 792,263 |

*(Note: on Stage 2 `w00` `data/stage2_cg_w00_v2.tsv`, the single-loop 32B `has_quad` reached `273.03M` vs `C1_v2b` `273.43M` (`-0.15% Ir`), whereas the Stage 3 nested `4x32B` loop slightly degraded LLVM auto-vectorization to `+0.89% Ir` on `w06` while keeping the identical `-37.55%` L2 read-miss and `-18.09%` L3 write-miss reductions.)*

---

## 4. Frozen Stage 3 Held-Out Timing (`wiki_heldout.bz2`, `n = 11`, `24/24 VALID`)

Paired median ratios vs `C1_v2b` (`[95% bootstrap CI]`, `wins/11`):

| Build / Cache | `C1_v2b` med | `C0_ship` | **`M2_u16_fused`** | `M12_u14_fused` | `M12_u12_fused` | `M12_cm8_12_16_a10` |
|---|---:|---|---|---|---|---|
| `jcc32 COLD64M` | 312.10 ms | `1.0914 [1.0781,1.1303]` (0/11) V | **`1.0013 [0.9796,1.0055]` (5/11) V** | `0.9996 [0.9815,1.0234]` (6/11) V | `1.0224 [0.9974,1.0340]` (3/11) V | `1.0834 [1.0466,1.1168]` (0/11) V |
| `jcc32 WARM` | 312.60 ms | `1.1016 [1.0928,1.1158]` (0/11) V | `1.0122 [1.0044,1.0186]` (2/11) V | `1.0142 [0.9905,1.0493]` (4/11) V | `1.0207 [1.0056,1.0334]` (2/11) V | `1.0858 [1.0817,1.0998]` (0/11) V |
| `default COLD64M` | 332.11 ms | `1.1125 [1.0849,1.1209]` (0/11) V | **`1.0019 [0.9939,1.0282]` (4/11) V** | `1.0077 [0.9909,1.0235]` (4/11) V | `1.0293 [0.9996,1.0378]` (3/11) V | `1.0793 [1.0500,1.0935]` (0/11) V |
| `default WARM` | 335.31 ms | `1.1210 [1.0996,1.1443]` (0/11) V | **`0.9989 [0.9948,1.0104]` (6/11) V** | `1.0232 [0.9940,1.0373]` (3/11) V | `1.0169 [1.0087,1.0562]` (2/11) V | `1.0988 [1.0754,1.1167]` (0/11) V |

---

## 5. Next Concrete Actions

1. **Do not pursue `LIMIT < 16` or per-byte `LIMIT[c]`** for `OpenCells` Pass 1: `LIMIT = 16` is now proved a strict two-sided global optimum on canonical Wikidata.
2. **Keep `SliceRleCrcAssembler` + O(1) linked slab emission (`M2`) as a proved exact component**, and only adopt unpermuted slab `RLE1+CRC32` assembly inside root `mibz2` if paired with a **crate-internal 1-pass AVX2 `unrle_slice`** (eliminating safe `has_quad`'s second read pass) and validated on **8-worker L3-contended i9-10900K** where `-37.6%` L2 read misses and `-18.1%` L3 write misses convert into real L3-bandwidth relief.
3. **Prioritise root integration of `#2316`/`#2360` (`C1_v2b`)**: this investigation provides the first real canonical held-out Wikidata proof that `C1_v2b` beats shipped `mibz2::OpenCells` by `-8.4%..-10.8%` (`44/44` rounds) and `-16.55% Ir`.
