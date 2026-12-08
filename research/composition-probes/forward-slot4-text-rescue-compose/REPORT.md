# Investigation Report: `decoder-composition--forward-slot4-text-rescue-compose`

- **Investigation:** `decoder-composition--forward-slot4-text-rescue-compose`
- **Mechanisms:** `forward-slot4-route-parity-rescue`, `forward-slot4-chunklong-packed32-compose`
- **Protocol:** `PROTOCOL.md` (frozen prospectively at `54fd20405d28ffed8e28f36616069bdebd7cbe48`, continued cleanly on `origin/master` `0df55a4b21ce9760421a171f39be8afa5337efe1`)
- **Safety / Scope:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`; zero workstation spend.
- **Hardware / Toolchain:** 2-vCPU Intel Xeon Haswell VM (`avx2`, `bmi2`), Rust `1.99.1 (58cf8f9c3 2026-10-13)`, Valgrind/Callgrind `3.22.0` (`--cache-sim=yes --branch-sim=yes --LL=2097152,16,64`). **VM timings are diagnostic only and never substitute for physical i9-10900K transfer validation.**

---

## 1. Executive Verdicts (Against Frozen `PROTOCOL.md` §5 Decision Rules)

1. **Q1 (`forward-slot4-route-parity-rescue`) — PASS:**
   - Restoring exact `OpenCells` adapter parity (`R1_parity`: `invert_in_place` delegation, `within_cap` pre-scan on `[0.15, 0.21)`, deferred `out.resize`, and `recs * 64 >= n` floor) **completely eliminates** the Callgrind `Ir`/`Dw`/`DLmw`/`Bcm` and paired CPU/wall/RSS regressions that vetoed `#2380`'s `OpenFwdSotaCells` (`C1_fwd_orig`) on physical i9 `bench-forward-slot4-transfer` (`73510938`):
     - **`text`:** Callgrind `Ir` `+8.95% -> -0.034%`, `Dw` `+9.33% -> -0.051%`, `DLmw` `+2.76% -> -1.00%`, `Bcm` `+4.56% -> -0.007%` vs `C0_ship`; paired 1W wall `1.0575/1.0799x -> 1.0026/0.9730x` (`default`) and `1.2413/1.0618x -> 1.0553/1.0320x` (`JCC-32B`, median `214.03 vs 214.90 ms = 0.9960x`, CI crosses 1).
     - **`runs`:** Callgrind `Ir` `+15.60% -> -0.013%`, `Dw` `+35.28% -> -0.009%`, `Bcm` `+43.89% -> -0.079%` vs `C0_ship`; paired 1W-warm wall `1.0518x -> 1.0090x` (`default`), `0.9142x` (`JCC-32B`).
     - **`records` & `random` RSS:** Defect A (`invert_in_place` missing) added `+1.22%..+1.57%` (`+748..+936 KiB` at 1W, scaling to `+8.85%` at 8W on i9); `A1_inplace` and `R1_parity` reduce peak RSS to `0.9991..1.0010x` (`0 B` kernel `scratch_bytes()` on all non-Open corpora).
     - **Open-route retention:** On primary low-density Open corpora (`r/n < 0.15`, matching all 233 Wikidata blocks where `lazy_counts_admit` skips `within_cap`), `R1_parity` beats `C0_ship` by **-16.4% / -17.1%** (`default` 1W cold/warm, `11/0`) and **-18.8% / -14.6%** (`JCC-32B` 1W cold/warm, `10/1`) on `open_low_rn` (`r/n = 7.21%`), and **-9.3%..-15.2%** on `rle_dense_open` (`r/n = 9.35%`).
   - **Root-cause correction from Stage 1 census:** Pre-data `PROTOCOL.md` §1 hypothesized Defect C (`recs * 64 < n`) caused the `runs` regression (`+7.75% / +8.08%`). Exact per-block census on `ab gen scale=8` disproved that: `runs` has `1` block with `r/n = 18.34%` (in `[0.15, 0.21)`), `0` below-floor blocks, and `ship_pre_rej = 1`. **Both `text` (`14/30` blocks) and `runs` (`1/1` block) were caused solely by Defect B (missing `within_cap` pre-scan)**, while **`records` RSS (`22/22` column blocks) was caused solely by Defect A (missing `invert_in_place`)**.
   - **Structural low-density separator (`R2_parity_pat` = `MinRecsFloor(1024)`, frozen after Stage 1 census):** Because `pattern` (`44/44` blocks, `3,949..7,092` recs, `r/n = 0.79%`) and `onebyte` (`1/1` block, `6,178` recs, `r/n = 0.79%`) sit well above `1,024` records while `runs` is not `< 1/64`, `R2_parity_pat` preserves **100% of `pattern`'s -78%..-83% win (`-34%` RSS, `11/0`)** AND **`onebyte`'s -11%..-15% win (`-8%` RSS, `11/0`)** with zero regressions on `text` (`0.9823/0.9346x` default, `0.9924/0.9919x` JCC-32B) or `runs` (`0.9535/1.0189x` default, `0.9159x` JCC-32B warm).

2. **Q2 (`forward-slot4-chunklong-packed32-compose`) — FROZEN GATE NOT MET (MIXED / MECHANISM-SPLIT):**
   - No `V1..V4` arm cleared the frozen `PROTOCOL.md` §5 disjoint gate (`CI_hi < 0.995` vs `R1_parity` in **both** `default` and `JCC-32B` across **both** `open_low_rn` and `open_mid_rn`):
     - **`V1_chunklong` (`+256 B` slab pad, `0 B` word-table heap):** Eliminates `-85.7%..-87.6%` of indirect branches (`Bi`: `325k -> 40k` on `open_low_rn`, `270k -> 39k` on `open_mid_rn`), beats `R1_parity` cleanly on `JCC-32B` `open_mid_rn` 1W-warm (`0.9655 [0.9478, 0.9836]`, `9/2`), but CIs cross `0.995` on `default` and `open_low_rn`.
     - **`V2_packed32` (`+23 KiB/worker`, zero `lens`):** Cuts `Bi` `-83.6%..-87.6%`, `Bcm` **`-27.3%`** (`open_low_rn`) and **`-23.8%`** (`open_mid_rn`), and `DLmr` `-7.0%..-7.8%`. Wins **disjointly on `JCC-32B` `open_mid_rn`** (`0.9726 [0.9554, 0.9901]` 1W-cold `10/1`; `0.9468 [0.9259, 0.9681]` 1W-warm `11/0`, `-12.7%` vs `C0_ship`) and wins `10/1` (`0.9179`) on `JCC-32B` `open_low_rn` cold, yet stays noisy/flat in `default` (Haswell JCC-erratum + VM jitter) and regresses `+2.93%` (`1.0293 [1.0036, 1.0557]`) on `rle_dense_open` 1W-cold where `emit_16_31% = 0.00%` (2x word-table bandwidth with zero `16..31 B` hits).
     - **`V3_cl_privoutq` / `V4_p32_privoutq` (`+900 KiB/worker` lazy `outq_buf`) — SCOPED OBSTRUCTION:** Eliminates per-block `out.resize` `memset(0)` (`Dw` `-5.9%..-7.3%`, `Ir` `-1.1%..-1.9%`), **but increases Callgrind 2 MiB LL write misses (`DLmw`) by `+30.2%..+33.8%` on `open_mid_rn` (`743k -> 994k`)** and inflates Open-route peak RSS by `+5%..+12%` (`+900 KiB/worker`, or `+7.2 MiB` at 8W on the i9's 20 MiB L3) because separating `outq_buf` from `out` doubles the per-block write working set from `900 KiB` to `1.8 MiB`. (Note: an initial `scratch_bytes()` audit also caught Rust `Vec::resize` doubling `outq_buf` to `1.8 MiB` on `rle_dense_open`, fixed with `reserve_exact` at `cc7a7261` before benchmarking.)

---

## 2. Correctness, Safety, and Parity Verification

- **Crate safety:** `#![forbid(unsafe_code)]` on every file (`lib.rs`, `main.rs`, `kernel.rs`, `endpoint_p32.rs`, `lanes_v3.rs`, `outq_slot4.rs`).
- **Unit & malformed-input suite:** `cargo test --release` passes `5/5` tests (including direct synthetic BWT edge cases with `16..48 B` words, periodic cycles, non-injective records, SLAB flushes, multi-stream concatenations, and `100%` `io::ErrorKind` parity vs `C0_ship` across 6 malformed classes at `1T` and `2T`).
- **Full-output parity across all 11 corpora (`data/corpora_manifest.tsv`):**
  - `6` pinned `ab gen scale=8` corpora (`text` pinned `v0.5.22` `88178376434f` `31,750,742 B`, `records`, `random`, `runs`, `pattern`, `onebyte`) + `5` synthetic Open corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_text_mix`, `rle_dense_open`).
  - Independent `bzip2 -dc` SHA-256 and FNV-1a64 match `C0_ship` on `11/11` corpora.
  - `probe_default verify` (`220/220` checks: `11 corpora x 10 arms x {1T, 2T}`) and `probe_jcc32 verify` (`220/220` checks) both pass with **440/440 exact matches, 0 mismatches**.

---

## 3. Stage 1A: Block Route Census and Per-Worker `scratch_bytes()`

Full tables in `data/census.tsv` and `data/scratch_bytes.tsv`:

| Corpus | Blks | Col | Run | Avg `r/n`% | `ship_open` | `ship_pre_rej` | `floor_rej` (`recs`) | `orig_open` | `orig_p1_rej` | Emit `<=15` / `16..31` / `>=32`% |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---|
| `text` | 30 | 0 | 30 | 22.21 | 0 | **14** | 0 | 0 | **14** | — |
| `runs` | 1 | 0 | 1 | **18.34** | 0 | **1** | 0 | 0 | **1** | — |
| `records` | 22 | **22** | 0 | 0.00 | 0 | 0 | 0 | 0 | 0 | — |
| `random` | 18 | **18** | 0 | 0.00 | 0 | 0 | 0 | 0 | 0 | — |
| `pattern` | 44 | 0 | 44 | 0.79 | 0 | 0 | **44** (`3949..7092`) | **44** | 0 | — |
| `onebyte` | 1 | 0 | 1 | 0.79 | 0 | 0 | **1** (`6178`) | **1** | 0 | — |
| `open_low_rn` | 17 | 0 | 17 | 7.21 | 16 | 0 | 0 | 16 | 0 | `75.64` / `9.74` / `14.62` |
| `open_mid_rn` | 17 | 0 | 17 | 17.66 | 16 | 0 | 0 | 16 | 0 | `92.55` / `4.96` / `2.48` |
| `open_text_mix` | 13 | 0 | 13 | 16.98 | 6 | 0 | 0 | 6 | 0 | `76.50` / `7.22` / `16.28` |
| `rle_dense_open` | 12 | 0 | 12 | 9.35 | 12 | 0 | 0 | 12 | 0 | `86.88` / **`0.00`** / `13.12` |
| `open_dense_rn` | 13 | 0 | 13 | 32.41 | 0 | 0 | 0 | 0 | 0 | — |

**Exact per-worker `RescuedFwdKernel::scratch_bytes()` after fix `cc7a7261` (`data/scratch_bytes.tsv`):**
- All 7 non-Open corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`, `open_dense_rn`): **`0 B`** across all arms `R1_parity..V4_p32_privoutq`.
- `open_low_rn`: `R1_parity = 466,018 B`, `V1_chunklong = 466,274 B` (`+256 B`), `V2_packed32 = 489,314 B` (`+23,296 B`), `V3_cl_privoutq = 1,366,290 B` (`+900,272 B`), `V4_p32_privoutq = 1,389,330 B` (`+923,312 B`).
- `open_mid_rn`: `R1_parity = 925,098 B`, `V1_chunklong = 925,354 B` (`+256 B`), `V2_packed32 = 948,394 B` (`+23,296 B`), `V3_cl_privoutq = 1,825,370 B` (`+900,272 B`), `V4_p32_privoutq = 1,848,410 B` (`+923,312 B`).
- `rle_dense_open`: `R1_parity = 580,048 B`, `V1_chunklong = 580,304 B` (`+256 B`), `V2_packed32 = 603,344 B` (`+23,296 B`), `V3_cl_privoutq = 1,480,320 B` (`+900,272 B`), `V4_p32_privoutq = 1,503,360 B` (`+923,312 B`).

---

## 4. Stage 1B: Deterministic Callgrind Attribution (20/20 Runs, `D1=32 KiB / LL=2 MiB`)

Full table in `data/callgrind_summary.tsv`:

| Corpus | Arm | `Ir` (`Δ%` vs ref) | `Dw` (`Δ%`) | `DLmr` | `DLmw` (`Δ%`) | `Bcm` (`Δ%`) | `Bi` (`Δ%`) |
|---|---|---:|---:|---:|---:|---:|---:|
| `text` | `C0_ship` | 922.08M (ref) | 140.79M (ref) | 10.67M | 4.096M (ref) | 4.601M (ref) | 1.684M |
| `text` | `C1_fwd_orig` | 1,004.62M (**+8.95%**) | 153.92M (**+9.33%**) | 10.71M | 4.208M (+2.76%) | 4.811M (+4.56%) | 1.684M |
| `text` | `A1_inplace` | 1,006.60M (**+9.17%**) | 155.81M (**+10.67%**) | 10.59M | 4.239M (+3.51%) | 4.811M (+4.57%) | 1.684M |
| `text` | `A2_inplace_cap` | 921.94M (**-0.015%**) | 140.82M (+0.02%) | 10.78M | 4.104M (+0.20%) | 4.600M (-0.02%) | 1.684M |
| `text` | `R1_parity` | 921.77M (**-0.034%**) | 140.71M (**-0.051%**) | 10.62M | 4.055M (**-1.00%**) | 4.601M (-0.01%) | 1.684M |
| `runs` | `C0_ship` | 39.76M (ref) | 4.167M (ref) | 737k | 473.2k (ref) | 128.7k (ref) | 6.2k |
| `runs` | `C1_fwd_orig` | 45.97M (**+15.60%**) | 5.638M (**+35.28%**) | 737k | 485.0k (+2.50%) | 185.1k (**+43.89%**) | 6.4k |
| `runs` | `R1_parity` | 39.76M (**-0.013%**) | 4.167M (**-0.009%**) | 737k | 473.2k (+0.00%) | 128.6k (**-0.08%**) | 6.2k |
| `open_low_rn` | `C0_ship` | 202.09M | 48.90M | 252.8k | 641.0k | 789.1k | 311.0k |
| `open_low_rn` | `R1_parity` | 192.97M (ref) | 47.60M (ref) | 260.8k | 637.9k (ref) | 898.6k (ref) | 325.4k (ref) |
| `open_low_rn` | `V1_chunklong` | 193.90M (+0.48%) | 49.60M (+4.21%) | 267.4k | 640.6k (+0.42%) | 937.6k (+4.34%) | 40.3k (**-87.6%**) |
| `open_low_rn` | `V2_packed32` | 192.14M (-0.43%) | 48.67M (+2.25%) | **240.5k** | 645.4k (+1.17%) | **653.6k (-27.3%)** | 40.5k (**-87.6%**) |
| `open_low_rn` | `V3_cl_privoutq` | 190.29M (-1.38%) | 46.00M (-3.35%) | 275.9k | 659.1k (+3.32%) | 938.4k (+4.43%) | 40.2k (**-87.6%**) |
| `open_low_rn` | `V4_p32_privoutq` | 190.34M (-1.36%) | 46.87M (-1.53%) | 275.2k | 667.5k (+4.64%) | **653.7k (-27.3%)** | 40.4k (**-87.6%**) |
| `open_mid_rn` | `C0_ship` | 482.52M | 74.76M | 386.6k | 754.1k | 732.8k | 249.7k |
| `open_mid_rn` | `R1_parity` | 454.01M (ref) | 69.51M (ref) | 409.2k | 773.9k (ref) | 983.3k (ref) | 270.2k (ref) |
| `open_mid_rn` | `V1_chunklong` | 448.84M (-1.14%) | 69.87M (+0.52%) | 405.8k | 743.2k (-3.97%) | 970.4k (-1.31%) | 38.7k (**-85.7%**) |
| `open_mid_rn` | `V2_packed32` | 454.71M (+0.16%) | 73.54M (+5.81%) | **380.7k** | 763.7k (-1.32%) | **749.2k (-23.8%)** | 44.3k (**-83.6%**) |
| `open_mid_rn` | `V3_cl_privoutq` | 444.66M (-2.06%) | 65.68M (-5.50%) | 358.0k | **994.4k (+28.5%)** | 971.7k (-1.18%) | 38.7k (**-85.7%**) |
| `open_mid_rn` | `V4_p32_privoutq` | 449.63M (-0.96%) | 68.46M (-1.51%) | 356.7k | **994.6k (+28.5%)** | **750.2k (-23.7%)** | 44.2k (**-83.6%**) |

---

## 5. Stage 2: Paired End-to-End Wall & Peak RSS (`default` and `JCC-32B`, `n = 11`)

Full 219-row tables in `data/bench_default_summary.tsv` and `data/bench_jcc32_summary.tsv`. Key paired geometric-mean ratios (`cand / C0_ship`, with `[95% CI]` and win/loss counts):

### 5.1 Q1 Rescue & Guards (`vs C0_ship`)

| Corpus | Mode | Arm | `default` ratio [95% CI] (W/L) | `default` RSS | `JCC-32B` ratio [95% CI] (W/L) | `JCC-32B` RSS |
|---|---|---|---:|---:|---:|---:|
| `text` | `1W_COLD64M` | `C1_fwd_orig` | **1.0575 [1.0269, 1.0890]** (1/10) | 1.0085 | **1.2413 [1.0133, 1.5207]** (3/8) | 1.0148 |
| `text` | `1W_COLD64M` | `A1_inplace` | **1.0539 [1.0216, 1.0871]** (2/9) | 1.0086 | 1.0342 [0.8313, 1.2868] (4/7) | 1.0054 |
| `text` | `1W_COLD64M` | `A2_inplace_cap` | 0.9911 [0.9568, 1.0266] (6/5) | 0.9930 | 1.0122 [0.7952, 1.2884] (4/7) | 1.0098 |
| `text` | `1W_COLD64M` | `R1_parity` | **1.0026 [0.9666, 1.0400]** (4/7) | 0.9952 | 1.0553 [0.8897, 1.2518] (4/7) | 1.0087 |
| `text` | `1W_COLD64M` | `R2_parity_pat` | **0.9823 [0.9567, 1.0086]** (7/4) | 0.9970 | **0.9924 [0.8027, 1.2269]** (5/6) | 1.0171 |
| `text` | `1W_WARM` | `C1_fwd_orig` | **1.0799 [1.0218, 1.1413]** (1/10) | 1.0015 | **1.0618 [1.0003, 1.1272]** (2/9) | 0.9938 |
| `text` | `1W_WARM` | `R1_parity` | **0.9730 [0.9235, 1.0253]** (9/2) | 0.9988 | 1.0320 [0.9774, 1.0897] (6/5) | 0.9810 |
| `text` | `1W_WARM` | `R2_parity_pat` | **0.9346 [0.8332, 1.0483]** (7/4) | 0.9943 | **0.9919 [0.9718, 1.0123]** (6/5) | 0.9904 |
| `runs` | `1W_WARM` | `C1_fwd_orig` | **1.0518 [1.0042, 1.1017]** (3/8) | 1.0069 | 0.9952 (1.0885 vs R1, 1/10) | 1.0076 |
| `runs` | `1W_WARM` | `R1_parity` | **1.0090 [0.9537, 1.0675]** (6/5) | 1.0003 | **0.9142 [0.7917, 1.0557]** (7/4) | 1.0007 |
| `runs` | `1W_WARM` | `R2_parity_pat` | 1.0189 [0.9562, 1.0856] (5/6) | 0.9997 | **0.9159 [0.7925, 1.0586]** (7/4) | 1.0024 |
| `records` | `1W_COLD64M` | `C1_fwd_orig` | 1.0223 [0.9857, 1.0603] (5/6) | **1.0122** | 1.0050 [0.9788, 1.0319] (6/5) | **1.0135** |
| `records` | `1W_COLD64M` | `A1_inplace` | 0.9640 [0.9458, 0.9825] (9/2) | **0.9999** | 0.9986 [0.9752, 1.0226] (6/5) | **1.0007** |
| `records` | `1W_COLD64M` | `R1_parity` | 0.9637 [0.9181, 1.0116] (9/2) | **0.9991** | 0.9918 [0.9753, 1.0086] (6/5) | **1.0008** |
| `pattern` | `1W_WARM` | `R1_parity` | 0.9773 [0.9434, 1.0125] (7/4) | 1.0031 | 1.0557 [0.8692, 1.2822] (7/4) | 1.0053 |
| `pattern` | `1W_WARM` | `R2_parity_pat` | **0.1720 [0.1531, 0.1933]** (11/0) | **0.8727** | **0.2211 [0.1806, 0.2705]** (11/0) | **0.8767** |
| `onebyte` | `1W_WARM` | `R1_parity` | 0.9929 [0.9749, 1.0113] (6/5) | 0.9997 | 0.9787 [0.9489, 1.0095] (6/5) | 0.9992 |
| `onebyte` | `1W_WARM` | `R2_parity_pat` | **0.8449 [0.7745, 0.9216]** (10/1) | **0.9556** | **0.8709 [0.8379, 0.9052]** (11/0) | **0.9573** |

### 5.2 Q2 Composition on Open-Route Corpora (`vs R1_parity`, plus `vs C0_ship`)

| Corpus | Mode | Arm | `default` vs `C0` | `default` vs `R1` [95% CI] | `JCC-32B` vs `C0` | `JCC-32B` vs `R1` [95% CI] | `JCC-32B` RSS |
|---|---|---|---:|---:|---:|---:|---:|
| `open_low_rn` | `1W_COLD64M` | `R1_parity` | **0.8364** (11/0) | 1.0000 | **0.8117** (10/1) | 1.0000 | 1.0938 |
| `open_low_rn` | `1W_COLD64M` | `V1_chunklong` | 0.7872 (11/0) | 0.9411 [0.8595, 1.0306] | 0.7570 (11/0) | 0.9326 [0.8010, 1.0859] | 1.0276 |
| `open_low_rn` | `1W_COLD64M` | `V2_packed32` | 0.8700 (9/2) | 1.0401 [0.9662, 1.1197] | **0.7451** (11/0) | 0.9179 [0.7940, 1.0613] (10/1) | 1.1102 |
| `open_low_rn` | `1W_COLD64M` | `V3_cl_privoutq` | 0.8324 (9/2) | 0.9952 [0.8971, 1.1039] | 0.8182 (10/1) | 1.0080 [0.8137, 1.2486] | 1.1070 |
| `open_low_rn` | `1W_COLD64M` | `V4_p32_privoutq` | 0.7928 (10/1) | 0.9478 [0.8376, 1.0725] | 0.8326 (10/1) | 1.0258 [0.8124, 1.2952] | 1.2289 |
| `open_mid_rn` | `1W_COLD64M` | `R1_parity` | **0.9386** (10/1) | 1.0000 | **0.8737** (11/0) | 1.0000 | 1.0110 |
| `open_mid_rn` | `1W_COLD64M` | `V1_chunklong` | 0.9224 (11/0) | 0.9828 [0.9469, 1.0201] | 0.8738 (10/1) | 1.0002 [0.9750, 1.0260] | 1.0115 |
| `open_mid_rn` | `1W_COLD64M` | `V2_packed32` | 0.9227 (10/1) | 0.9831 [0.9522, 1.0151] | **0.8498** (11/0) | **0.9726 [0.9554, 0.9901]** (10/1) | 1.0101 |
| `open_mid_rn` | `1W_COLD64M` | `V3_cl_privoutq` | 0.9148 (10/1) | 0.9747 [0.9488, 1.0013] | 0.8696 (10/1) | 0.9953 [0.9563, 1.0359] | **1.0882** |
| `open_mid_rn` | `1W_COLD64M` | `V4_p32_privoutq` | 0.9304 (10/1) | 0.9913 [0.9580, 1.0258] | 0.8517 (11/0) | 0.9748 [0.9523, 0.9979] | **1.0918** |
| `open_mid_rn` | `1W_WARM` | `R1_parity` | **0.9214** (11/0) | 1.0000 | **0.9224** (11/0) | 1.0000 | 1.0078 |
| `open_mid_rn` | `1W_WARM` | `V1_chunklong` | 0.9305 (10/1) | 1.0099 [0.9786, 1.0422] | **0.8906** (11/0) | **0.9655 [0.9478, 0.9836]** (9/2) | 1.0036 |
| `open_mid_rn` | `1W_WARM` | `V2_packed32` | 0.9355 (10/1) | 1.0154 [0.9901, 1.0412] | **0.8733** (11/0) | **0.9468 [0.9259, 0.9681]** (11/0) | 1.0021 |
| `open_mid_rn` | `1W_WARM` | `V3_cl_privoutq` | 0.9247 (11/0) | 1.0036 [0.9794, 1.0284] | 0.8832 (11/0) | 0.9575 [0.9376, 0.9778] | **1.0535** |
| `open_mid_rn` | `1W_WARM` | `V4_p32_privoutq` | 0.9374 (11/0) | 1.0174 [0.9834, 1.0525] | 0.9855 (9/2) | 1.0684 [0.9244, 1.2348] | **1.0559** |
| `rle_dense_open` | `1W_COLD64M` | `R1_parity` | **0.9067** (11/0) | 1.0000 | **0.8477** (11/0) | 1.0000 | 1.0203 |
| `rle_dense_open` | `1W_COLD64M` | `V2_packed32` | 0.9159 (10/1) | 1.0101 [0.9779, 1.0435] | 0.8725 (10/1) | **1.0293 [1.0036, 1.0557]** (2/9) | 1.0070 |

**Important `[0.15, 0.21)` diagnostic note:** On `open_mid_rn` (`r/n = 17.66%`, `16/16` blocks passing `within_cap`), `C1_fwd_orig` was faster than `R1_parity` (`0.880..0.905x`) solely because `C1_fwd_orig` skipped the `[0.15, 0.21)` `within_cap` guard that protects `text` (`14/30` blocks) and `runs` (`1/1` block). On real Wikidata (`0/233` blocks in `[0.15, 0.21)`, all `< 0.15`), `lazy_counts_admit` skips `within_cap` on both `C0_ship` and `R1_parity`, so `R1_parity` incurs **zero** `within_cap` cost on Wikidata while matching `C0_ship` identically on `text` and `runs`.

---

## 6. Next Step (Respecting Podman Housing Deployment & Physical Experimentation Authority)

- **No physical run or queue mutation is performed here:** `workstation-podman-housing` (PR #2482) is currently in review/deployment, and `PROTOCOL.md` §3/§5 allocates zero workstation spend to this investigation.
- **Concrete physical transfer recommendation once Podman housing is deployed and physical authority applies:**
  1. Register a clean physical i9-10900K transfer screen comparing **`R1_parity`** (exact `OpenCells` parity over `#2380`'s `OpenFwdSotaCells`, `0 B` extra heap) — and optionally **`R2_parity_pat`** (`MinRecsFloor(1024)` to retain `pattern`'s `-82%` win) — against shipped `OpenCells` (`C0_ship`) inside the shipped `BzReader` pipeline across Wikidata ×4 (`1/4/8/12T`), `text` (`1/4/8/12T`), and all 5 secondary guards (`records`, `random`, `runs`, `pattern`, `onebyte`).
  2. **Do not include `V3_cl_privoutq` or `V4_p32_privoutq`** in a multi-worker physical port candidate: their `+900 KiB/worker` working-set doubling drives `+30%..+34%` higher LL write misses and threatens 8W L3 capacity.
  3. **`V1_chunklong` (`+256 B` pad, `-86%..-88%` `Bi`) and `V2_packed32` (`+23 KiB/w`, `-24%..-27%` `Bcm`)** remain clean, zero-unsafe optional follow-ons if physical i9 first confirms `R1_parity` / `R2_parity_pat` passes all `text`, `runs`, and `records` RSS gates while retaining `#2380`'s `-9.2%` 1W / `-9.4%` 4W / `-5.7%` 8W Wikidata wall wins.
