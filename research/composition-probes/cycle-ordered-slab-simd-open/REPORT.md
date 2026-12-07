# Cycle-Ordered Code-Tape Decoupled `K`-Lane Chase + Single-Slab L1d-Hot Stateless-Cut SIMD `AVX2 RLE1 + PCLMULQDQ CRC32` (`CO-L1RC`)

- **Claim / Investigation:** `decoder-composition--cycle-ordered-slab-simd-open` (programme `decoder-composition`)
- **Mechanisms:** `cycle-ordered-code-tape-open-walk`, `stateless-cut-l1-simd-rle-crc`
- **Base (`origin/master`):** `4806dd53`
- **Frozen Pre-Data Contract (`registration.md`):** commit `c6923c32ec90c6fe3d38df33ca2bc6681f629a9a`
- **Frozen V2 Implementation:** commit `25ba8882` (see `git log`), binaries pinned in `data/v2_binaries.sha256`
- **Draws on:** `wide-overlaid-pipelined-open` (`V2b_L16_S8_E2a_W4`), `parallel-fused-open-pipeline` (`SafeF4` + `StreamOpenSink`), `decoupled-open-pipeline` (PR #2343)

## Executive Summary

This bounded investigation designed, proved, implemented (`#![forbid(unsafe_code)]` across 100% of the decoder library), and dissected **`CO-L1RC`**: replacing `OpenCells`'s 4-lane interleaved slab walk + in-place chunk permutation + backward tail insertion + separate `bwt_out` + cold-L3 `unrle` + cold-L3 `crc32` with:
1. **Phase A (Decoupled `K`-lane pure pointer chase):** `K ∈ {4, 8, 12}` lanes chase all `ANCHORS = 16` segments through `edges[j]` with zero word spelling, zero slab writes, and zero `inline`/`lens` cache pollution, staging `u16` word codes in a persistent `6 KiB` L1d buffer (`CHASE_BATCH = 256`, zero stack `memset`) and appending sequentially into a flat L2-resident `u16` tape (`73–300 KiB`).
2. **Cycle trace + Phase B (Cycle-ordered single-slab L1d-hot spelling + stateless-cut SIMD RLE1 & CRC32):** walks `cycle_segs[0..num_cycle]` in exact final block order into **one** single L1d-hot slab (`8 KiB` or `16 KiB`), flushing each full slab via our **Exact Stateless RLE1 Cut Theorem** (`slab[cut-2] != slab[cut-1] != slab[cut]`, `#[cold]` stateful fallback for homogeneous `c == count` runs) directly into `out` via `mibz2::rle::unrle` (AVX2 2-load) and immediately updating `crc` via `mibz2::crc::update_with` (PCLMULQDQ) while the newly expanded bytes remain L1d/L2-hot.

**Verdict against frozen rules (`registration.md`):**
- **Rule 0 (Exactness & Safety): PASS.** `#![forbid(unsafe_code)]` decoder crate, `clippy -D warnings` clean, `11/11` release unit tests (including `135,881` exhaustive ternary/binary/adversarial stateless-cut theorem proofs), `VERIFY_PASS: 0 mismatches across 11 corpora (571 checks)`, `13/13` malformed `ErrorKind` parity, `0 B` `bwt_out` and `0 B` `lanes` arena on all Open-only streams.
- **Rule 1 (Cache Traffic & Memory): PARTIAL PASS (4/4 `L3_2M DLmw`, 4/4 heap, 3/4 `L3_2M DLmr`).**
  - **2 MiB 8W-slice L3 write misses (`DLmw`):** **`-89.9%` (`keyed_r08`, `9.88x` less), `-91.0%` (`open_low_rn`, `11.1x` less), `-81.8%` (`keyed_r13`, `5.49x` less), `-64.5%` (`open_mid_rn`, `2.82x` less)** — crushing `<= 0.75x` on 4/4 corpora.
  - **256 KiB L2 read misses (`DLmr`):** **`-93.3%`, `-78.5%`, `-61.0%`, `-37.7%`** across the 4 primary corpora (`D1mr`: `-22.9%..-68.5%`).
  - **Walk+BWT worker heap:** **`0.097x`, `0.174x`, `0.252x`, `0.331x`** of `P1_v2b_w4` (`-674..-937 KiB/worker`, passing `<= 0.35x` 4/4).
  - **2 MiB L3 read misses (`DLmr`):** passes `<= 1.05x` on 3/4 (`0.601x`, `0.711x`, `0.843x`) and reads `1.198x` (`+10.5k` lines vs `-385.0k` write misses saved: `36.6:1` net L3 traffic win) on dense `open_mid_rn` (`300.4 KiB` tape > `256 KiB` L2).
- **Rule 2 (Paid End-to-End CPU, `n = 11`, `CLOCK_THREAD_CPUTIME_ID`): STRONG PARTIAL PASS.**
  - **Track A (isolated Walk+RLE1+CRC32, `JCC-32B COLD64M`, 4/4 `VALID`):** `A4_co_k12_s16` wins **`44/44` rounds**, cutting Walk+RLE1+CRC32 by **`-12.9%` (`0.8711x`)**, **`-15.9%` (`0.8410x`)**, **`-18.5%` (`0.8155x`)**, and **`-18.1%` (`0.8194x`)** vs shipped `A0_w4_stitch` (crushing `<= 0.90x` 4/4), and beats decoupled stitched `A1_d8_stitch` by `-4.6%..-16.8%` on 4/4 corpora.
  - **Track B (full end-to-end 1T decoder vs `P1_v2b_w4`):**
    - `default WARM`: `P2_co8_s8` achieves **4/4 `VALID`, `44/44` wins, `<= 0.945x`**: `0.8989x`, `0.9228x`, `0.8962x`, `0.9448x`.
    - `default COLD64M`: `P2_co12_s8` achieves **3/4 `VALID` disjoint `<= 0.938x`** (`0.9065x`, `0.9021x`, `0.9375x`; `keyed_r13` `0.9408x` `9/11`, `P1` `IQR=0.125`); `P2_co8_s8` matches (`0.9024x`, `0.9009x`, `0.9419x`, `0.9524x`).
    - `JCC-32B COLD64M`: `P2_co8_s16` / `P2_co12_s8` / `P2_co12_s16` win **4/4 corpora disjointly** (`keyed_r08` `0.8646x` `11/11`, `keyed_r13` `0.9488x` `11/11` `V`, `open_low_rn` `0.9283x` `10/11`, `open_mid_rn` `0.9286x` `11/11` `V`), with `2/4` cells having both arms `IQR/med <= 0.08` (hence honest `PARTIAL PASS` against the strict `3/4 VALID in BOTH builds` clause).
    - **vs shipped `P0_ship` (`BzReader`):** **`0.258x–0.586x`** (`1.71x–3.88x` faster single-thread: `881 MB/s` `keyed_r08`, `500 MB/s` `open_low_rn`, `389 MB/s` `keyed_r13`, `277 MB/s` `open_mid_rn`).
- **Rule 3 (7 Guard Corpora, `COLD64M`, `default` + `JCC-32B`): PASS (7/7 clean).** Zero `CI_lo > 1.03` regressions across all 7 guards (`text` `0.992–1.008x`, `runs` `1.009–1.028x`, `records` `0.987–1.013x`, `random` `0.990–1.011x`, `onebyte` `1.033–1.043x` with `CI_lo <= 1.014`), plus disjoint wins on **`pattern` (`0.7185x`, `-28.2%`, `2.99 GB/s` 1T)** and **`open_low_rn_runts` (`0.8863x`, `-11.4%`)**.

---

## 1. V1 → V2 Empirical Dissection (`objdump` + Instrumentation Fix)

Initial V1 profiling (`data/v1_track_{a,b}_jcc_*.txt`) exposed two actionable findings:
1. **Linux `HZ=250` `schedstat` quantization:** `/proc/thread-self/schedstat` quantized short runs to `4.0 ms` multiples (`IQR/med = 0.09–0.35`). V2 switched only the benchmark driver (`src/main.rs`) to `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` while preserving `#![forbid(unsafe_code)]` across 100% of the decoder library (`src/lib.rs`, `src/open_core/*`, `src/pipeline.rs`, `src/stream_open.rs`, `src/fast_seg.rs`), dropping `IQR/med` to `0.01–0.05`.
2. **Three `objdump`-identified codegen bottlenecks fixed in V2:**
   - Removed a `2–3 KiB` stack `memset@GLIBC` executed on every `Chase::run::<K>` call by storing `chase_buf` persistently in `TapeArena` (`CHASE_BATCH = 256`, halving `seg_runs` metadata).
   - Extracted pure leaf `chase_batch::<K>` (zero `Vec` calls inside the chase loop), cutting `Chase` instructions `-44%..-48%` and stack refs `-51%..-58%`.
   - Marked `flush_slab_simd` `#[cold] #[inline(never)]`, cutting `spell_cycle_fused::<16384>` from `714 -> 505 insns` (`29 -> 16 calls`, `0 vzeroupper`).

| Function (`JCC-32B` `objdump`) | V1 insns / rsp / vzu | V2 insns / rsp / vzu | Delta |
|---|---:|---:|---:|
| `chase_batch::<8>` (V1 `Chase::run::<8>`) | `402 / 103 / 0` (+`memset`) | **`208 / 43 / 0`** (`0 memset`) | **`-48.3%` insns, `-58.3%` rsp** |
| `chase_batch::<12>` (V1 `Chase::run::<12>`) | `603 / 170 / 0` (+`memset`) | **`335 / 83 / 0`** (`0 memset`) | **`-44.4%` insns, `-51.2%` rsp** |
| `spell_cycle_fused::<16384>` | `714 / 190 / 0` (`29 calls`) | **`505 / 144 / 0`** (`16 calls`) | **`-29.3%` insns, `-44.8%` calls** |
| `Walk<4096,16>::run::<4>` (control) | `573 / 128 / 0` | `573 / 128 / 0` | unchanged |

---

## 2. Deterministic Cache & Instruction Dissection (Valgrind Callgrind `JCC-32B`)

Single-file pure-decoder Callgrind (`--callgrind-file`, zero corpus-generation noise, `D1=32 KiB 8-way`, `L2=256 KiB 4-way`, `L3=2 MiB 16-way` 8W i9-slice; full table in `data/v2_callgrind_all.tsv`):

| Corpus | Arm | `Ir` (`Ir/B`) | `D1mr` (vs `P1`) | `L2_256K DLmr` (vs `P1`) | `L3_2M DLmr` (vs `P1`) | **`L3_2M DLmw` (vs `P1`)** |
|---|---|---:|---:|---:|---:|---:|
| `keyed_r08` | `P1_v2b_w4` | 90.4M (`7.18`) | 1,263.6k (`1.000x`) | 807.0k (`1.000x`) | 9.34k (`1.000x`) | 286.9k (`1.000x`) |
| `keyed_r08` | `A1_d8_stitch` | 99.2M (`7.89`) | 1,205.5k (`0.954x`) | 805.4k (`0.998x`) | 9.43k (`1.009x`) | 297.2k (`1.036x`) |
| `keyed_r08` | **`P2_co8_s8`** | 102.6M (`8.16`) | **398.2k (`0.315x`)** | **54.4k (`0.067x`)** | **5.62k (`0.601x`)** | **29.1k (`0.101x`, `-89.9%`)** |
| `keyed_r08` | **`P2_co12_s8`** | 103.0M (`8.19`) | **431.7k (`0.342x`)** | **55.3k (`0.069x`)** | **5.64k (`0.604x`)** | **29.0k (`0.101x`, `-89.9%`)** |
| `open_low_rn` | `P1_v2b_w4` | 160.3M (`11.13`) | 2,154.5k (`1.000x`) | 1,184.2k (`1.000x`) | 24.22k (`1.000x`) | 498.6k (`1.000x`) |
| `open_low_rn` | **`P2_co8_s8`** | 186.4M (`12.94`) | **1,277.9k (`0.593x`)** | **254.4k (`0.215x`)** | **17.23k (`0.711x`)** | **44.8k (`0.090x`, `-91.0%`)** |
| `open_low_rn` | **`P2_co12_s8`** | 187.3M (`13.01`) | **1,285.9k (`0.597x`)** | **259.5k (`0.219x`)** | **17.23k (`0.711x`)** | **45.1k (`0.090x`, `-91.0%`)** |
| `keyed_r13` | `P1_v2b_w4` | 205.1M (`16.30`) | 2,133.9k (`1.000x`) | 1,277.6k (`1.000x`) | 26.97k (`1.000x`) | 481.2k (`1.000x`) |
| `keyed_r13` | **`P2_co8_s8`** | 235.6M (`18.73`) | **1,394.7k (`0.654x`)** | **498.9k (`0.390x`)** | **22.73k (`0.843x`)** | **87.7k (`0.182x`, `-81.8%`)** |
| `keyed_r13` | **`P2_co12_s8`** | 236.8M (`18.82`) | **1,408.7k (`0.660x`)** | **510.6k (`0.400x`)** | **22.72k (`0.843x`)** | **89.4k (`0.186x`, `-81.4%`)** |
| `open_mid_rn` | `P1_v2b_w4` | 308.1M (`21.39`) | 3,809.8k (`1.000x`) | 2,419.8k (`1.000x`) | 53.18k (`1.000x`) | 596.7k (`1.000x`) |
| `open_mid_rn` | **`P2_co8_s8`** | 351.0M (`24.37`) | **2,937.9k (`0.771x`)** | **1,506.5k (`0.623x`)** | 63.71k (`1.198x`) | **211.8k (`0.355x`, `-64.5%`)** |
| `open_mid_rn` | **`P2_co12_s8`** | 352.8M (`24.50`) | **2,955.1k (`0.776x`)** | **1,515.8k (`0.626x`)** | 63.93k (`1.202x`) | **214.7k (`0.360x`, `-64.0%`)** |

**Mechanistic proof:** `CO-L1RC` trades `+13%..+15%` retired instructions (`Ir`) for **`-61%..-93%` L2 read misses** and **`-64%..-91%` 2 MiB L3 write misses**, while cutting `walk_bwt_kib` heap from `1,033–1,037 KiB` to `101–344 KiB` (`0 B` `bwt_out`, `0 B` `lanes` arena). Notice that `A1_d8_stitch` (decoupled `K=8` chase with traditional stitch) leaves `L2_256K DLmr` (`0.998–1.050x`) and `L3_2M DLmw` (`1.005–1.036x`) completely untouched, proving the cache collapse comes specifically from **cycle-ordered tape + single-slab L1d-hot SIMD RLE1+CRC32**, while `K=8..12` adds orthogonal LFB MLP.

---

## 3. V2 Paired Timing Confirmation (`n = 11`, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`)

### 3.1 Track A — Isolated Walk + RLE1 + CRC32 (`JCC-32B COLD64M`, 4/4 `VALID`)

| Corpus | `A0_w4_stitch` | `A1_d8_stitch` (MLP only) | `A2_co_k4_s8` (CO-L1RC only) | **`A3_co_k8_s16`** | **`A4_co_k12_s16`** | `A4` vs `A1` |
|---|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | 9.48 ms | `1.0475x` | `0.9116x` (11/11) | `0.8741x [0.851,0.898]` (11/11) | **`0.8711x [0.854,0.889]` (11/11)** | `0.8316x` |
| `keyed_r13` | 19.90 ms | `0.8812x` (11/11) | `0.9525x` (10/11) | `0.8755x [0.846,0.906]` (11/11) | **`0.8410x [0.813,0.870]` (11/11)** | `0.9544x` |
| `open_low_rn` | 19.85 ms | `0.8544x` (11/11) | `0.8846x` (11/11) | `0.8230x [0.810,0.836]` (11/11) | **`0.8155x [0.787,0.845]` (11/11)** | `0.9545x` |
| `open_mid_rn` | 32.70 ms | `0.8828x` (11/11) | `0.9743x` (9/11) | `0.8586x [0.827,0.892]` (11/11) | **`0.8194x [0.787,0.853]` (11/11)** | `0.9283x` |

### 3.2 Track B — Full End-to-End 1T Decoder (vs `P1_v2b_w4`; `V`/`X` = `IQR/med <= 0.08`)

| Corpus | Regime / Build | `P1_v2b_w4` | `A1_d8_stitch` | **`P2_co8_s8`** | **`P2_co8_s16`** | **`P2_co12_s8`** | **`P2_co12_s16`** |
|---|---|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC COLD64M` | 16.48 ms (X) | `0.9312x` (10/11) | `0.8747x [0.828,0.924]` (11/11) V | **`0.8646x [0.816,0.916]` (11/11) V** | `0.8708x [0.833,0.911]` (11/11) V | `0.8772x [0.836,0.920]` (11/11) |
| `keyed_r13` | `JCC COLD64M` | 36.30 ms (V) | `0.9658x` (10/11) | `0.9648x [0.927,1.004]` (9/11) V | `0.9679x [0.944,0.993]` (9/11) V | `0.9516x [0.932,0.972]` (11/11) V | **`0.9488x [0.935,0.963]` (11/11) V** |
| `open_low_rn` | `JCC COLD64M` | 31.62 ms (V) | `0.9827x` (8/11) | **`0.9283x [0.893,0.965]` (10/11)** | `0.9313x [0.897,0.967]` (10/11) | `0.9605x` (9/11) | `0.9359x [0.896,0.977]` (9/11) |
| `open_mid_rn` | `JCC COLD64M` | 56.76 ms (V) | `0.9569x` (11/11) | `0.9438x [0.923,0.965]` (11/11) V | **`0.9286x [0.912,0.945]` (11/11) V** | `0.9405x [0.921,0.960]` (11/11) V | `0.9463x [0.937,0.956]` (11/11) V |
| `keyed_r08` | `DEF COLD64M` | 15.83 ms (V) | `0.9684x` (8/11) | `0.9024x [0.875,0.931]` (11/11) V | `0.9273x [0.883,0.974]` (9/11) V | `0.9065x [0.877,0.937]` (11/11) V | **`0.8900x [0.864,0.917]` (11/11) V** |
| `keyed_r13` | `DEF COLD64M` | 34.25 ms (X) | `1.0100x` (8/11) | `0.9524x` (9/11) | `0.9494x` (10/11) | **`0.9408x` (9/11)** | `0.9686x` (8/11) |
| `open_low_rn` | `DEF COLD64M` | 32.82 ms (V) | `0.9310x` (11/11) | `0.9009x [0.879,0.923]` (11/11) V | **`0.8980x [0.882,0.915]` (11/11) V** | `0.9021x [0.879,0.926]` (11/11) V | `0.9020x [0.884,0.920]` (11/11) V |
| `open_mid_rn` | `DEF COLD64M` | 56.30 ms (V) | `0.9739x` (8/11) | `0.9419x [0.904,0.981]` (10/11) V | `0.9719x` (9/11) V | **`0.9375x [0.908,0.968]` (11/11) V** | `0.9550x [0.929,0.982]` (9/11) V |
| All 4 primary | `DEF WARM` | 4/4 `V` | `0.933–1.006x` | **`0.899 / 0.923 / 0.896 / 0.945x` (44/44 V)** | `0.907–0.976x` | `0.899–0.944x` | `0.911–0.968x` |

### 3.3 Parallel 2T Sink (`JCC-32B`, `SafeF4`, `data/v2_par2_jcc.txt`)
On the 2-vCPU VM (`IQR/med = 0.05–0.26` under shared hypervisor steal), `P2_co8_s8` beats `P0_ship` (`BzReader::parallel(2)`) by **`0.434x` (`keyed_r08`), `0.467x` (`keyed_r13`), `0.284x` (`open_low_rn`), `0.626x` (`open_mid_rn`)** and leads `P1_v2b_w4` (`0.9257x`, `0.9687x`, `0.9883x`, `0.9816x`).

### 3.4 Caveats & Next Concrete Action
- **Caveats:** Local 2-vCPU Xeon VM diagnostics on deterministic Open-regime corpora (not physical i9-10900K C6 or private `corpora/wikidata.bz2`); `P1_v2b_w4` uses out-of-place `rle::unrle(&bwt_out, out)` rather than crate-private `rle::unrle_in_place(out)` (though `CO-L1RC` still eliminates `lanes::walk`'s two `copy_within` passes + cold-L3 `unrle_in_place` + cold-L3 `crc32` scan). On `onebyte` (`m < 256` fallback), reusing a persistent `fallback_bwt` instead of `let mut raw = Vec::new()` inside `walk_rle_crc` removes the `+0.08 ms` `onebyte` bump.
- **Next concrete step (root `src/` integration + i9-10900K C6):** Compose **`CO-L1RC` (`K=8` or `K=12`, `SLAB=8 KiB`, `CHASE_BATCH=256`, `#![forbid(unsafe_code)]`)** with `SafeF4` parallel magic scanning + `StreamOpenSink (Slot4)` + `OverlaidAos6 (E2a)` inside an ordinary root-`src/` integration claim (`src/open/lanes.rs`, `src/open.rs`, `src/parallel.rs`) and run physical i9-10900K `1T / 8W / 10W` C6 validation on `wikidata-x4` + guard panel, where `-65%..-91%` 8W-slice L3 write misses and `K=8..12` LFB MLP are expected to amplify under `vm-i9-transfer-ledger`.
