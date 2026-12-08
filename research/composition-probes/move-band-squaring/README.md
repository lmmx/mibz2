# Move-Structure Band Squaring (`decoder-composition--move-band-squaring`)

- **Claim / Investigation:** `decoder-composition--move-band-squaring`
- **Mechanism:** `move-pointer-band-squaring`
- **Base commit:** `2f59b48b0020f68502809790d4c103fb0528069e` (`origin/master`)
- **Pre-data registration:** `registration.md` (committed at `da5b9a04eb1508d0944f30f609d843927aaa28fe`, SHA-256 `db785b6754f40b406496005bf33313e6956127e11facba21e267cf782fb672b6`)
- **Frozen implementation commit (pre-Stage-2):** `8468d06837d9915a9fd2faf4ddffe5eb69a247bf`
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`

## 1. Executive Verdict (Frozen Rules 0–3)

| Rule | Criterion (frozen in `registration.md`) | Verdict | Measured Result |
|---|---|---|---|
| **Rule 0** | `#![forbid(unsafe_code)]`; exact byte parity on exhaustive binary ($n=1..9$), ternary ($n=1..6$), 300+ seeded multicycle/periodic cases, malformed inputs, all 233 Open Wikidata blocks, dense corpora, synthetic guards | **PASS** | 5/5 unit test suites (`>30,000` exhaustive + `420` seeded + 4 malformed cases), `cargo clippy --release --all-targets -- -D warnings` clean (0 warnings), `100%` exact byte parity on all 233 Wikidata Open blocks, 3 dense corpora, and 3 synthetic guards |
| **Rule 1** | Move-pointer falsifier vs `transport-geometry` `v5_band_native_k8` (`E = 971.5–1,033.9 ms`, `C = 1,781.6–1,807.5 ms`): `E <= 190 ms` AND `C <= 180 ms` on 116 held-out Wikidata blocks | **FAIL (partial gain)** | Best emission **`E = 365.81–379.91 ms`** (`v5_u64_m8_d8_l4`, `2.6x–2.7x` faster than shift-directory `v5_band_native_k8`), best construction `C = 750.37–907.68 ms` (`v4_aos_m4_d4_l8`, `2.0x–2.4x` faster than Weiner-tree), `1,144.00–1,319.83 ms` (`M_8`, `1.4x–1.6x` faster); both remain above Rule 1's `190 ms / 180 ms` targets |
| **Rule 2** | Paid `C + E <= 0.90x ctrl_mibz2_open` with zero overlap in `>= 3/4` `VALID` held-out cells, peak scratch `<= 1.50x`, `O(1)` `r/n` guard bail `<= 1.02x` | **FAIL (decisive scoped obstruction)** | Lowest paid `C + E` (`v4_aos_m4_d4_l8`) is **`6.02x–6.43x` slower** than `ctrl_mibz2_open` (`1,394.81–1,635.61 ms` vs `216.89–259.76 ms`, zero overlap `SLOW`) across all 3 `VALID` held-out cells (and `6.42x–6.70x` in both honestly retained `VOID` `native+JCC COLD_64M` repeats); `v5_u64_m8_d8_l4` is **`6.39x–6.96x` slower** (`1,508.75–1,684.89 ms`). Peak scratch: `20.46–21.48 MiB` (`M_4`/`M_8`), `60.71 MiB` (`M_{16}`). **`O(1)` `r/n` guard bail PASSES**: `1.001x` / `0.964x` / `0.995x` on `docs_md` (`VALID`), `0.999x` / `1.003x` on `guard_random` (`VALID`) |
| **Rule 3** | Deterministic Callgrind `Ir`/`DLmr` mechanism attribution (`--cache-sim=yes --I1=32K --D1=32K --LL=2M`) | **COMPLETED** | Exposes the exact **double structural obstruction**: (1) global pointer-space squaring + 1-pass balancing burns `5.62x–8.12x` more instructions (`496M–718M` vs `88.3M Ir`) and `44.5x–410x` more LL read misses (`661k–6.11M` vs `14.9k DLmr`) than `OpenCells`'s entire BWT inversion; (2) `M_{16}` (`6.08 MB/blk`) spills the 2 MiB LL slice (`emit DLmr` jumps `7.1x`), making `M_{16}` emission slower than `M_8` |

## 2. Reusable Capabilities & Formal Proofs (`PROOFS.md`)

Even though global move-structure band squaring cannot beat cell-localized `OpenCells` on paid `C + E`, this investigation leaves behind four proved, `#![forbid(unsafe_code)]`, tested exact operations in `src/`:

1. **Theorem 1 (`build_m1_from_records` / `build_m1_aos_from_records`):** Exact $O(r)$ construction of the `k=1` run-space move table $M_1$ directly from `Runs` using 256 monotone bucket cursors (zero sorting, zero binary search, zero $4n$ row array). Verified empirically on all 117 `wikidata_train` Open blocks: `7,611,368` cursor steps `<= r = 7,632,909` (`0.997 r`), executing in `42.25M Ir` and only `14,624 DLmr` on 8 blocks (matching `OpenCells`'s entire `DLmr = 14,875`!).
2. **Theorem 2 (`balance_d_64` / `balance_d_128`):** Exact linear-array $d$-balancing without pointer-chasing balanced trees, guaranteeing $\text{splits} \le \lfloor (B_0 - 1)/(d - 1) \rfloor$ and $\max \text{span} \le 2d - 1$. Verified on `wikidata_train`: `M_8_d2` `max_span = 3` (`+24.9%` bands), `M_8_d3` `max_span = 5` (`+13.0%`), `M_8_d4` `max_span = 7` (`+8.7%`).
3. **Theorem 3 (`square_64` / `square_aos_64` / `square_aos_8_to_16`):** Exact move-pointer squaring $M_k \to M_{2k}$ with forward-order little-endian word packing `(word_i << 8k) | word_j` (eliminating byte reversal) and an $O(\log)$ remap fallback cutting `ff_remap` steps by `20x–37x` (`360.9M -> 10.55M` on `M_{16}`).
4. **Theorem 4 (`emit_k_lanes_*` / `emit_fast_aos8` / `emit_v5_aos8_u64`):** Exact $K$-lane $k$-window band-sentinel stitching (1 sentinel bit per band, $\le S \cdot k$ tagged positions) with forward-order period tiling (`out[i] = cycle_buf[i % L_cycle]`), byte-exact for arbitrary $n$, $k$, $\gcd(n, k) > 1$, periodic, and multicycle BWTs matching `mibz2::bwt::walk`.

## 3. Stage 0 Structural Census (`data/stage0_census.txt`)

| Corpus | Blocks | $n$ (MB) | $r$ | $r/n$ | $B_2/r$ | $B_4/r$ | $B_8/r$ ($B_8/n$) | $B_{16}/r$ ($B_{16}/n$) | `M_1` cursor / $r$ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_train` | 117 | 105.30 | 7,632,909 | 0.0725 | 1.219 | 1.502 | 1.961 (0.1422) | 2.695 (0.1954) | 0.997 |
| `docs_md` | 14 | 11.99 | 4,787,085 | 0.3993 | 1.444 | 1.890 | 2.189 (0.8741) | 2.334 (0.9317) | 0.999 |
| `src_rs` | 2 | 1.55 | 447,779 | 0.2889 | 1.493 | 2.092 | 2.672 (0.7720) | 3.014 (0.8707) | 0.999 |
| `repo_json` | 1 | 0.36 | 117,982 | 0.3312 | 1.371 | 1.783 | 2.143 (0.7099) | 2.432 (0.8055) | 0.998 |

On dense corpora (`r/n >= 0.29`), `M_8` reaches `B_8 / n = 0.71–0.87` (almost 1 band per byte), confirming that the `O(1)` `r/n < 0.21` gate is structurally mandatory.

## 4. Stage 1 Variant Progression (`V1`–`V5` on `wikidata_train20`, 20 blks, 18.00 MB)

All 5 variant iterations stayed within the frozen budget and are preserved append-only in `data/dev_v123_base.tsv`, `data/dev_v4_base.tsv`, and `data/dev_v5_base.tsv` (every `WARM` and `COLD_64M` cell `VALID`, spread `1.055–1.250`):

| Variant | Key Mechanism Change | Representative Arm | `C` (ms) | `E` (ms) | `C+E` (ms) | vs `ctrl_mibz2_open` |
|---|---|---|---:|---:|---:|---:|
| Control | Shipped `OpenCells` (`base WARM / COLD`) | `ctrl_mibz2_open` | — | 36.04–46.40 | 36.04–46.40 | `1.000x` |
| **V1** | SoA `MoveTable64`, full multi-pass `d_mid=2, d_final=2` | `v1_m8_d2_l8` | 1,138.64 / 1,189.86 | 71.87 / 59.71 | 1,210.51 / 1,249.57 | `33.56x / 34.80x` |
| **V2** | Skip mid-level balancing (`d_mid=0`), multi-pass `d_final=3` | `v2_m8_mid0_fin3_l8` | 504.55 / 552.52 | 56.08 / 55.94 | 560.63 / 608.46 | `15.54x / 16.94x` |
| **V3** | Post-packed 16B `PackedBand8` AoS emission + `k=16` sweep | `v3_m16_mid0_fin3_l8` | 795.17 / 806.24 | 43.80 / 43.78 | 851.33 / 854.29 | `23.60x / 23.79x` |
| **V4** | Direct 16B/32B AoS from `M_1..M_{16}`, 1-pass `d`-split (`hi-lo==1` zero-load bypass), 1-load-per-step register-carried `Lane` | `v4_aos_m4_d4_l8` (`k=4`) | 122.75 / 116.33 | 109.79 / 116.24 | **232.53 / 234.12** | **`5.96x / 6.50x`** |
| **V4** | Same at `k=8, d=8` (cuts `C` `2.8x–6.3x` vs V2/V1) | `v4_aos_m8_d8_l8` (`k=8`) | 179.71 / 179.89 | 67.88 / 67.98 | 247.73 / 247.87 | `6.35x / 6.88x` |
| **V5** | Direct `u64` aligned slabs, inline `#[cold]` sentinel filter, 4-lane zero-spill register loop | `v5_u64_m8_d8_l4` (`k=8, 4-lane`) | 226.00 / 227.20 | **72.96 / 74.92** (`-14%` vs 8-lane on same run) | 303.18 / 299.52 | `6.53x / 6.81x` |

V4 cut paid `C + E` by **`5.2x` vs V1** and **`2.4x–2.6x` vs V2**, and V5 cut 8-byte emission `Ir` by `19.6%` (`89.9M -> 72.2M`) and wall emission by `14%` via 4-lane zero-spill register allocation.

## 5. Stage 2 Frozen Held-Out Confirmation (`wikidata_heldout`, 116 Open blocks, 104.40 MB, `r/n = 0.0719`)

Pinned binaries (`data/binaries.sha256`):
- `base`: `5bde00c42e0febca7f4bcac38de2cca0a8c00f5891229600be2c0466ddfe3e79`
- `native-jcc` (`-C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): `b94466c447e6603f003e912c3ae3cefa2294d75f5a8b78280c3cee727b019b49`
- `corpora/wikidata.bz2` SHA-256: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (exact match to `bench/wikidata.json`)

All medians, spreads, and ratios independently verified from raw TSVs via `python3 summarize.py`:

### 5a. Baseline x86-64 (`data/confirm_base.tsv`, `n = 7` interleaved rounds, BOTH cells `VALID`)

| Cache (ctrl spread) | Arm | `C` (ms) | `E` (ms) | `C+E` med (ms) | `[min..max]` | vs Open | Overlap | Persist (MB) | Peak (MiB) |
|---|---|---:|---:|---:|---|---:|---|---:|---:|
| **WARM** (`1.221 VALID`) | `ctrl_mibz2_open` | 0.00 | 259.76 | **259.76** | `[255.85..312.42]` | `1.000x` | CTRL | — | — |
| | `ctrl_mibz2_segmented` | 0.00 | 375.13 | 375.13 | `[363.61..438.05]` | `1.444x` | SLOW | — | — |
| | `v4_aos_m4_d4_l8` | 907.68 | 727.76 | **1,635.61** | `[1,506.65..2,635.31]` | `6.297x` | SLOW | 191.91 | 20.46 |
| | `v4_aos_m8_d0_l8` | 1,054.51 | 722.66 | 1,760.57 | `[1,705.54..2,414.17]` | `6.778x` | SLOW | 237.73 | 20.46 |
| | `v5_u64_m8_d8_l4` | 1,319.83 | **365.81** | 1,684.89 | `[1,603.54..2,286.01]` | `6.486x` | SLOW | 245.59 | 21.48 |
| | `v4_aos_m16_d4_l8` | 2,715.52 | 399.14 | 3,118.65 | `[2,890.14..5,768.47]` | `12.006x` | SLOW | 705.84 | 60.71 |
| **COLD_64M** (`1.088 VALID`) | `ctrl_mibz2_open` | 0.00 | 259.54 | **259.54** | `[254.79..277.09]` | `1.000x` | CTRL | — | — |
| | `ctrl_mibz2_segmented` | 0.00 | 374.76 | 374.76 | `[362.72..413.07]` | `1.444x` | SLOW | — | — |
| | `v4_aos_m4_d4_l8` | 850.42 | 711.34 | **1,562.56** | `[1,533.34..2,396.32]` | `6.021x` | SLOW | 191.91 | 20.46 |
| | `v4_aos_m8_d0_l8` | 1,047.32 | 739.05 | 1,801.03 | `[1,702.09..2,190.88]` | `6.939x` | SLOW | 237.73 | 20.46 |
| | `v5_u64_m8_d8_l4` | 1,282.42 | **379.91** | 1,659.07 | `[1,640.13..1,807.53]` | `6.392x` | SLOW | 245.59 | 21.48 |
| | `v4_aos_m16_d4_l8` | 2,787.63 | 429.69 | 3,253.39 | `[2,746.59..5,116.80]` | `12.535x` | SLOW | 705.84 | 60.71 |

### 5b. Native + JCC-32B (`data/confirm_native_jcc.tsv` & `data/confirm_native_jcc_r2.tsv`, `n = 7` rounds)

| Run & Cache (ctrl spread) | Arm | `C` (ms) | `E` (ms) | `C+E` med (ms) | `[min..max]` | vs Open | Overlap |
|---|---|---:|---:|---:|---|---:|---|
| **r1 WARM** (`1.018 VALID`) | `ctrl_mibz2_open` | 0.00 | 216.89 | **216.89** | `[215.35..219.28]` | `1.000x` | CTRL |
| | `ctrl_mibz2_segmented` | 0.00 | 335.24 | 335.24 | `[326.75..363.44]` | `1.546x` | SLOW |
| | `v4_aos_m4_d4_l8` | 750.37 | 605.63 | **1,394.81** | `[1,353.16..1,809.05]` | `6.431x` | SLOW |
| | `v4_aos_m8_d0_l8` | 943.39 | 675.17 | 1,626.58 | `[1,589.41..1,695.24]` | `7.499x` | SLOW |
| | `v5_u64_m8_d8_l4` | 1,144.00 | **367.59** | 1,508.75 | `[1,469.72..1,533.45]` | `6.956x` | SLOW |
| | `v4_aos_m16_d4_l8` | 3,820.06 | 380.47 | 4,211.38 | `[3,780.91..4,655.06]` | `19.417x` | SLOW |
| **r1 COLD_64M** (`3.003 VOID`) | `ctrl_mibz2_open` | 0.00 | 231.33 | 231.33 | `[223.30..670.63]` | `1.000x` | CTRL |
| | `v4_aos_m4_d4_l8` | 827.55 | 685.74 | 1,549.62 | `[1,443.61..2,191.64]` | `6.699x` | SLOW |
| | `v5_u64_m8_d8_l4` | 1,274.14 | 395.37 | 1,671.64 | `[1,567.16..1,765.64]` | `7.226x` | SLOW |
| **r2 COLD_64M** (`1.331 VOID`) | `ctrl_mibz2_open` | 0.00 | 222.30 | 222.30 | `[215.42..286.78]` | `1.000x` | CTRL |
| | `v4_aos_m4_d4_l8` | 754.98 | 673.02 | 1,427.82 | `[1,360.97..1,602.10]` | `6.423x` | SLOW |
| | `v5_u64_m8_d8_l4` | 1,196.57 | 379.79 | 1,567.59 | `[1,527.74..1,792.14]` | `7.052x` | SLOW |

*(Both `r1` and `r2` `VOID` cells on `native-jcc COLD_64M` reflect single-round shared-VM preemption spikes on the control arm; they are retained append-only alongside the 3 `VALID` cells and show the identical `6.4x–7.2x` `SLOW` gap with zero overlap.)*

### 5c. Dense & Synthetic Guard Corpora (`v5_gated_u64_m8_d8_l8`, `O(1)` `r/n < 0.21` gate)

- `docs_md` (`14 blks`, `11.99 MB`, `r/n = 0.3993`, `VALID`): **`1.001x`** (`base`, `51.95 ms` vs `51.90 ms`), **`0.964x` / `0.995x`** (`native-jcc r1/r2` vs `ctrl_mibz2_open`; `1.000x` vs `ctrl_mibz2_segmented`).
- `guard_random` (`1 blk`, `0.80 MB`, `r/n = 0.9920`, `VALID` in `base` & `native-jcc r1`): **`0.999x`** (`base`), **`1.003x`** (`native-jcc r1`).
- `src_rs`, `guard_runs`, `guard_periodic`: sub-10 ms (`<= 2` Linux 4 ms `schedstat` ticks, hence `VOID` spread); `100%` exact byte parity verified on all 5 corpora.

## 6. Stage 3 Deterministic Callgrind Mechanism Attribution (`data/callgrind_summary.txt`)

Isolated ROI (`--collect-atstart=no --toggle-collect='*mbs_callgrind_roi*'`, 8 real Wikidata Open blocks = `7.20 MB`, simulated 32 KiB L1 / 2 MiB 16-way per-worker LL slice):

| Arm | Total `Ir` | `Ir / B` | vs Open | `D1mr` | `DLmr` | `DLmw` | Key Phase Breakdown (`Ir` / `DLmr`) |
|---|---:|---:|---:|---:|---:|---:|---|
| **`ctrl_mibz2_open`** | **88.33M** | **12.27** | **1.00x** | **1.42M** | **14,875** | **48,454** | `Pass1/driver`: 26.7M / 14.6k; `induced`: 25.3M / 7; `Walk<1..4>`: 24.7M / **26**; `wire`: 2.3M / 2 |
| `ctrl_mibz2_segmented` | 97.29M | 13.51 | 1.10x | 7.51M | 3,169,428 | 754,442 | `room_segments`: 71.6M / 2.96M; `fill_avx2`: 13.6M / 14.6k; `reverse_copy`: 9.2M / 111k |
| `v4_aos_m4_d4_l8` | 496.42M | 68.95 | 5.62x | 6.30M | 661,181 | 1,156,905 | `build_m1`: 42.0M / 14.6k; `square`: 152.3M / 217k; `balance`: 73.9M / 288k; `emit`: 207.3M / **14.6k** |
| `v4_aos_m8_d8_l8` | 518.73M | 72.05 | 5.87x | 7.28M | 1,629,425 | 1,544,040 | `build_m1`: 42.3M / 14.6k; `square`: **266.9M / 680k**; `balance`: **95.6M / 666k**; `emit`: 89.9M / **31.5k** |
| `v5_u64_m8_d8_l8` | 516.15M | 71.69 | 5.84x | 7.38M | 1,640,416 | 1,550,420 | `build_m1`: 43.2M / 14.6k; `square`: **266.9M / 677k**; `balance`: **95.6M / 660k**; `emit`: **72.2M** / 39.7k (+ `sentinel_cold`: 18.4M) |
| `v4_aos_m16_d4_l8` | 717.58M | 99.66 | 8.12x | 13.07M | 6,105,251 | 2,968,407 | `square_64`: 266.9M / 701k; `square_8_16`: 156.6M / 1.71M; `bal16`: 155.5M / 2.49M; `emit`: 64.7M / **224.2k** |

### Why Global Move-Structure Band Squaring Obstructs Against `OpenCells`

1. **Global Pointer-Space Squaring & Remap Floor (`C`):** `M_1` itself is genuinely fast and cache-clean (`42.3M Ir`, `14.6k DLmr` — literally reading `Runs` once). However, squaring `M_1 -> M_2 -> M_4 -> M_8` executes 3 global two-phase merge+remap passes over `(1.00 + 1.22 + 1.50) r = 3.72 r` Phase-A merges and `(1.22 + 1.50 + 1.96) r = 4.68 r` Phase-B remaps (`8.40 r ≈ 0.61 n` global random band accesses across a live `src + dst + split_start ≈ 3.8 MB` working set that spills the 2 MiB LL slice). Even without balancing (`v4_aos_m8_d0_l8`), squaring alone costs `309M Ir` (`3.5x` `OpenCells`'s entire `C+E`) and `943–1,055 ms` on 116 held-out blocks (`4.1x–4.3x` `OpenCells`'s entire `C+E`).
2. **Balancing vs Fast-Forward Pareto Wall & L3 Cliff (`E`):** Skipping balancing leaves `max_span = 2,611` (`E = 675–739 ms`). Single-pass `d=8` balancing halves `E` to `365.8–379.9 ms` (`2.6x–2.7x` faster than `transport-geometry`'s shift-directory `971.5–1,033.9 ms`!) while keeping `M_8` 98% LL-resident during emission (`31.5k DLmr`), yet adds `+95.6M Ir` and `+666k DLmr` to `C`. Squaring further to `M_{16}` (`6.08 MB/blk`) blows past the 2 MiB LL slice (`emit DLmr` jumps `7.1x` from `31.5k` to `224.2k`, total `DLmr = 6.11M`), causing `M_{16}` emission (`380.5–429.7 ms`) to become **slower** than `M_8` while doubling `C`.
3. **Why `OpenCells` Wins by `6.0x–7.0x`:** `OpenCells` never performs global permutation composition: it partitions into `512` L1/L2-resident cells (`14,875 DLmr` total across 8 blocks — `44.5x–110x` fewer LL misses than `M_4`/`M_8`), finishing construction + 4-lane emission in `12.27 Ir/B` (`26 DLmr` in `Walk::run`).

## 7. Next Lever

Do not pursue global multi-pass move-table squaring (`M_1 -> M_2 -> M_4 -> M_8 -> M_{16}`) as a paid replacement for `OpenCells` on single-block BWT inversion. Instead:
- Any successor composition targeting `OpenCells`'s `12.3 Ir/B` / `14.9k DLmr` envelope must preserve **cell-local L1/L2 residency (`<= 256 KiB` working set)** rather than performing global `O(B_k)` pointer-space squaring passes.
- Reuse Theorem 1 (`O(r)` monotone-cursor `M_1` at `14.6k DLmr`) only where a consumer operates directly on run-space without multi-pass global squaring, or target `OpenCells`'s own `Pass1` (`26.7M Ir`) / `induced` (`25.3M Ir`) / `memcpy` (`4.9M Ir`, `21k DLmw`) directly inside its L2-resident cell architecture.
