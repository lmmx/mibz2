# Collective Compound-Permutation MTF+RLE2 Front (`compound-mtf-collective-front`) · Result

- **Investigation:** `decoder-composition--compound-mtf-collective-front`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Continued from preserved ref:** `origin/preserve/20261212T163952Z-fef7c5/compound-mtf-collective-front` (`6c2064a210a0`) rebased onto `origin/master` (`4a099ad671c4`)
- **Frozen contracts:** Attempt 1 ([`PROTOCOL.md`](PROTOCOL.md) §§1–3, inherited verbatim); Attempt 2 Rescue & Stage C ([`PROTOCOL.md`](PROTOCOL.md) §4, frozen at commit `0d81cdef4` prior to rescue compilation or timing)
- **Safety & Scope:** Zero edits to repository production `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`. All AVX2+BMI1+BMI2+LZCNT+POPCNT kernels document B5 invariants, dispatch behind `has_fast_isa()`, pass exhaustive algebraic/torture/malformed-input unit tests, pass 7-corpus bit-exact parity (`490` blocks, `36,980,110` run records, `260,823,702` BWT rows, `0` mismatches across all 16 arms), and pass `objdump -dC` audit (`0` `vzeroupper` in hot loops).
- **Host & Evidence Boundary:** All timing results are **local 2-vCPU Intel Xeon @ 2.30 GHz (Haswell-EP class, 32 KiB L1d, 256 KiB L2, AVX2/BMI1/BMI2/LZCNT/POPCNT) Linux VM diagnostics** (`rustc 1.99.1`, fat-LTO, `codegen-units = 1`, both `default` and `jcc32` builds) plus deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes`, `I1=D1=32 KiB`, `LL=16 MiB`). **No physical i9-10900K measurements were run and no workstation queue entry is justified.**

---

## Executive Summary & Frozen Verdicts

1. **Attempt 1 (Frozen Stage A & B, Rules R1, R3, R4) — `STOP`:**
   - Despite `72.99%` `PAIR16` literal coverage on `wikidata.bz2` (`75.92%` on `text.bz2`) and `45.95%` `TRIPLE8` coverage on `text.bz2`, **every branched compound-permutation arm loses decisively (`0/13` wins on `wikidata` and `text` across all 4 matrices: `default`/`jcc32` × `warm`/`cold64`)**:
     - Under `jcc32` warm on `wikidata.bz2` (`C0_shipped = 64.035 ms`, `C1_samebin = 65.970 ms`): `V1_step16` **1.278×** vs C1 (**1.313×** vs C0), `V2b_2p_pair16` **1.660×** (**1.703×** vs C0), `V2_pair16` **1.810×** (**1.857×** vs C0), `V3_triple8` **2.066×** (**2.122×** vs C0).
     - Stage B direct `FoldSink` (`F2/F0 = 1.215–1.603×`) and `Column` `mtf::mtf` (`M2/M0 = 1.228–1.333×`) also fail uniformly (`0/13` wins).
     - Single-pass register-bitmap streaming (`U0_u8_ctrl`) also loses to 2-pass bitmap (`1.014–1.179×` vs `C0`/`C1`), and `V2_pair16` (1-pass) loses `+5.6..+9.7 ms` to `V2b_2p_pair16` (2-pass).
2. **Deterministic Mechanism Proof (Valgrind Callgrind `--cache-sim=yes --branch-sim=yes`):**
   - **Branch-misprediction wall:** Shipped `C0`/`C1` (`STEPS32`) branches only at `s < 33` (`98.48%` taken on `wikidata`, `2.17%` total `Bcm` rate) and executes `s < 33` branchlessly (`4 vpshufb + 2 vpor`). Lowering the branch threshold to `s < 17` (`84.83%`), `(s1|s2) < 17` (`72.99%`), or `(s1|s2|s3) < 9` (`22.48%`) **multiplies branch mispredictions `Bcm` by `3.42×` (`V1_step16`), `5.06–5.07×` (`V2b`/`V2_pair16`), and `5.59×` (`V3_triple8`)**, overwhelming both `vpshufb` reduction and single-pass's `−54% D1mr` saving.
   - **Single-pass instruction inflation:** Single-pass register-bitmap (`U0_u8_ctrl`) cuts `D1mr` by `−76.9%` (`117.1k -> 27.0k`), but inflates `Ir` by `+28.0%` and `Bcm` by `+12.7%` via per-64-symbol carry state and register spills (`bzhi ... 0x30(%rsp)`).
3. **Attempt 2 Rescue (Frozen Rules R1-rescue, R2-rescue, R3-rescue):**
   - **`R1_u8_2p_steps32` (2-pass compact `u8+pos256` + branchless `STEPS32`) — `PARTIAL` (the one genuine surviving lever, strictly conditional on direct-`u8` scanner emission):** Removing single-pass's `+28% Ir` confounder while preserving `STEPS32`'s zero-mispredict loop cuts `Ir` by `−2.0%` (`0.9795×` on `wikidata`, `0.9803×` on `text`), cuts `D1mr` by `−45.0%` (`117.1k -> 64.4k` on `wikidata`; `DLmr −58%` on `text`), and keeps `Bcm` flat (`0.996×`). On `wikidata.bz2` it wins **`0.9416–0.9561×` vs `C1` (`13/13`, `13/13`, `11/13`, `13/13`) and `0.9757–0.9871×` vs `C0` (`13/13`, `13/13`, `10/13`, `12/13`)** across all 4 matrices (`default`/`jcc32` × `warm`/`cold64`), and `0.954–0.980×` vs `C1` on `text.bz2`. Under `jcc32`, `random`/`records` regress `+2.6..+5.2%` from checking `has_patches` inside `s >= 33` (note: neither takes the `runs` route in production, `0/9` and `0/11`, and specializing `pos256.is_empty()` removes the branch). Stage C (`S3_pipe_r1_u8_paid_1t`) proves that paying `u16 -> u8` conversion post-scan (`+39.4 ms`) wipes out the `~2.5 ms` front win: **`R1_u8_2p_steps32` pays only when `Huff::decode_run` emits `SymU8` directly without widening to `Vec<u16>`.**
   - **`R2_2ch_steps32_1t` (unconfounded 2-pass branchless `STEPS32` 1T two-chain equivariant MTF) — `STOP (1T)` (settles `dead-ends.tsv:105`):** Removing `PAIR16` leaves `R2` at **`1.4676×` (`default`) / `1.4110×` (`jcc32`) vs `C1` (`0/13` wins)** on `wikidata` (`1.394–1.443×` on `text`), matching its Callgrind `Ir` ratio (`1.4076×` on `wikidata`, `1.4079×` on `text`) to 3 decimal places with `Bcm = 1.012×`. `runs::front_avx2` (`STEPS32`) is **throughput / Port-5 / instruction-count bound, not serial-latency bound**: interleaving hides zero latency while `π_A` rename adds `11.0–19.0 ms` (`+17–29%` of `C1`) and dual-chain execution adds `+20–24%` `Ir` and `+43%` `D1mw`.
   - **`R3_2ch_steps32_2t_pool` (persistent reusable 2-thread worker, 0 per-block spawns) — `STOP (2T)`:** Cuts `V5`'s `std::thread::scope` overhead sharply, yet still costs **`1.152–1.358×` total process CPU** on `wikidata` (`1.107–1.238×` on `text`) and loses on wall time (`2.35–4.00×` on this shared 2-vCPU VM), whereas block-parallel `mibz2::decode_parallel(2)` achieves **`0.5547×` (`default`) / `0.9080×` (`jcc32`) whole-decode wall** (`9/9` and `8/9` wins) with zero rename pass.

---

## 1. Exactness, Malformed-Input Parity & Codegen Audit (Rule 0)

- **Exhaustive unit & torture tests (`cargo test --release`):** `7/7` passed (`0.18 s`):
  - `exhaustive_step16` (15/15), `exhaustive_pair16_225` (225/225), `exhaustive_triple8_343` (343/343);
  - `chunk_boundary_and_eob_torture` (EOB at every offset `0..130`, opening runs `0..8`, across all arms `C1, V1, V2, V2b, V3, V4, V5, U0, U2, U3, F0, F2, M2, R1, R2, R3`);
  - `runs_straddling_64_boundary`, `large_twochain_and_symbol_256_and_noninjective` (5,000+ syms, `sym == 256`, runs `> 127`, injective & non-injective `seq_to_unseq`);
  - `malformed_error_parity` (`RunTooLong` at start/middle/chunk-seam, `BlockTooLong` via literals and runs, missing `eob`, empty/opening-run-only blocks).
- **7-corpus exactness (`verify` + `verify_rescue`):** `490` blocks (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` 431 blocks, `text.bz2` 15, `runs.bz2` 1, `random.bz2` 9, `records.bz2` 11, `onebyte.bz2` 1, `pattern.bz2` 22), **`36,980,110` run records**, **`260,823,702` BWT rows** — **`0` mismatches** across all 16 arms.
- **Stage C end-to-end byte-exactness:** All 6 end-to-end arms (`S0_shipped_1t`, `S0_shipped_2t`, `S1_pipe_c1_1t`, `S2_pipe_v2_pair16_1t`, `S3_pipe_r1_u8_paid_1t`, `S4_pipe_r3_2t_pool`) produced byte-for-byte identical output to `mibz2::decode` on `wikidata.bz2` (`209,700,196` bytes) and `text.bz2` (`15,875,364` bytes), with every block CRC verified.
- **`objdump -dC` audit ([`results/objdump_audit.txt`](results/objdump_audit.txt)):** `0` `vzeroupper` inside any hot MTF loop (all `vzeroupper`s occur strictly before cold `memset`/`memcpy`/`RawVec::reserve` calls or function return). `front_c1_ctrl` hot loop is 24 instructions (`4 vpshufb`); `front_onepass_u16::<2>` exhibits register spill of `after` to `0x30(%rsp)`.

---

## 2. Corpus MTF Census ([`results/census.tsv`](results/census.tsv))

| Corpus | Blocks | Syms | Literals | Run syms | `nn < 8` | `nn < 16` | `nn < 32` | `nn >= 32` | `PAIR16` cov | `TRIPLE8` cov | `takes_runs` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` | 431 | 24,978,868 | 15,148,085 | 39.36% | 52.44% | 84.83% | 98.48% | 1.52% | **72.99%** | 22.48% | 383/431 |
| `text.bz2` | 15 | 5,260,894 | 2,916,101 | 44.57% | 70.40% | 85.06% | 94.87% | 5.13% | **75.92%** | **45.95%** | 15/15 |
| `runs.bz2` | 1 | 62,342 | 45,311 | 27.32% | 52.17% | 54.10% | 57.36% | 42.64% | 29.62% | 26.14% | 1/1 |
| `random.bz2` | 9 | 7,999,529 | 7,937,963 | 0.77% | 5.50% | 11.79% | 24.27% | 75.73% | 2.17% | 0.03% | 0/9 |
| `records.bz2` | 11 | 9,599,920 | 9,569,608 | 0.32% | 2.12% | 4.52% | 9.41% | 90.59% | 0.33% | 0.00% | 0/11 |

---

## 3. Attempt 1 Results — Stage A & B (`n = 13` Paired Alternating Rounds)

Raw tables: [`stage_ab_default_warm.tsv`](results/stage_ab_default_warm.tsv), [`stage_ab_default_cold64.tsv`](results/stage_ab_default_cold64.tsv), [`stage_ab_jcc32_warm.tsv`](results/stage_ab_jcc32_warm.tsv), [`stage_ab_jcc32_cold64.tsv`](results/stage_ab_jcc32_cold64.tsv).

### 3.1 `wikidata.bz2` (431 blocks) — Stage A (`CLOCK_THREAD_CPUTIME_ID` ms; wall for `V5`)

| Arm | `default` warm (vs C1 / C0) | `default` cold64 (vs C1 / C0) | `jcc32` warm (vs C1 / C0) | `jcc32` cold64 (vs C1 / C0) | Verdict |
|---|---:|---:|---:|---:|---|
| `C0_shipped` | 75.99 ms (`1.002` / `1.000`) | 75.99 ms (`0.995` / `1.000`) | 64.04 ms (`0.972` / `1.000`) | 63.62 ms (`0.973` / `1.000`) | Control |
| `C1_samebin` | 76.32 ms (`1.000` / `0.998`) | 76.02 ms (`1.000` / `1.005`) | 65.97 ms (`1.000` / `1.029`) | 65.76 ms (`1.000` / `1.028`) | Same-bin ctrl |
| `U0_u8_ctrl` | 77.67 ms (`1.024` / `1.016`) | 77.41 ms (`1.014` / `1.015`) | 75.53 ms (`1.149` / `1.179`) | 74.80 ms (`1.143` / `1.179`) | STOP (1-pass) |
| `V1_step16` | 96.71 ms (`1.272` / `1.269`) | 96.28 ms (`1.256` / `1.264`) | 84.18 ms (`1.278` / `1.313`) | 83.79 ms (`1.279` / `1.319`) | **STOP** (0/13) |
| `V2b_2p_pair16` | 117.23 ms (`1.536` / `1.543`) | 117.14 ms (`1.538` / `1.536`) | 108.94 ms (`1.660` / `1.703`) | 108.80 ms (`1.657` / `1.705`) | **STOP** (0/13) |
| `V2_pair16` | 123.81 ms (`1.625` / `1.626`) | 122.71 ms (`1.616` / `1.622`) | 118.66 ms (`1.810` / `1.857`) | 118.09 ms (`1.800` / `1.850`) | **STOP** (0/13) |
| `V3_triple8` | 146.95 ms (`1.932` / `1.948`) | 147.30 ms (`1.938` / `1.941`) | 135.70 ms (`2.066` / `2.122`) | 136.07 ms (`2.075` / `2.139`) | **STOP** (0/13) |
| `V4_2ch_1t` | 125.70 ms (`1.644` / `1.655`) | 126.86 ms (`1.659` / `1.671`) | 120.15 ms (`1.827` / `1.873`) | 119.81 ms (`1.832` / `1.887`) | **STOP** (confounded) |
| `V5_2ch_2t_wall` | 532.70 ms (`6.700` / `7.049`) | 209.13 ms (`2.745` / `2.728`) | 616.08 ms (`9.411` / `9.621`) | 394.07 ms (`5.966` / `6.224`) | **STOP** (spawns) |
| `U2_u8_pair16` | 125.37 ms (`1.645` / `1.646`) | 125.07 ms (`1.653` / `1.638`) | 115.04 ms (`1.748` / `1.792`) | 114.32 ms (`1.744` / `1.797`) | **STOP** (0/13) |
| `U3_u8_triple8` | 144.29 ms (`1.891` / `1.891`) | 143.02 ms (`1.874` / `1.882`) | 135.27 ms (`2.048` / `2.116`) | 134.91 ms (`2.061` / `2.115`) | **STOP** (0/13) |

### 3.2 Stage B (`FoldSink` & `Column` `mtf::mtf`, `n = 13`, `0/13` wins on `wikidata`/`text`)

| Corpus | Pair | `default` warm | `default` cold64 | `jcc32` warm | `jcc32` cold64 |
|---|---|---:|---:|---:|---:|
| `wikidata.bz2` | `F2/F0_fold` | `1.2153` [1.212, 1.221] | `1.2185` [1.213, 1.224] | `1.5921` [1.575, 1.608] | `1.6027` [1.584, 1.709] |
| `wikidata.bz2` | `M2/M0_col` | `1.2322` [1.210, 1.251] | `1.2275` [1.220, 1.233] | `1.3249` [1.319, 1.341] | `1.3275` [1.315, 1.344] |
| `text.bz2` | `F2/F0_fold` | `1.1406` [1.108, 1.171] | `1.1515` [1.126, 1.155] | `1.4546` [1.423, 1.473] | `1.4681` [1.401, 1.488] |
| `text.bz2` | `M2/M0_col` | `1.2037` [1.197, 1.234] | `1.2112` [1.187, 1.226] | `1.3311` [1.325, 1.340] | `1.3326` [1.328, 1.340] |
| `random.bz2` | `M2/M0_col` | `1.2526` [1.238, 1.267] | `1.2595` [1.256, 1.276] | `1.1165` [1.111, 1.120] | `1.1150` [1.110, 1.130] |
| `records.bz2` | `M2/M0_col` | `1.2787` [1.271, 1.294] | `1.2746` [1.272, 1.285] | `1.1386` [1.113, 1.165] | `1.1333` [1.126, 1.142] |

*(Note: under `default`, `C0_shipped` suffered a `15.7%` JCC-erratum slowdown (`75.99 -> 64.04 ms` on `jcc32`) and `F0_fold_ctrl` suffered a `26.5%` JCC slowdown (`161.0 -> 118.3 ms`); `jcc32` reveals the clean branchless baseline.)*

---

## 4. Deterministic Callgrind Attribution ([`results/callgrind_attribution.tsv`](results/callgrind_attribution.tsv))

Inclusive kernel-function counts (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=16777216,16,64`, excluding `Scanner` loading):

| Dataset | Arm | `Ir` (`vs C1`) | `D1mr` (`vs C1`) | `D1mw` | `DLmr` | `Bc` | `Bcm` (`vs C1`) | `Bcm` rate |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_30blk` | `C1_samebin` | 28,753,867 (`1.000×`) | 117,143 (`1.000×`) | 43,816 | 1,529 | 3,405,619 | **73,876** (`1.000×`) | 2.169% |
| `wikidata_30blk` | `V1_step16` | 29,495,554 (`1.026×`) | 53,471 (`0.456×`) | 33,139 | 28 | 3,425,159 | **252,554** (`3.419×`) | 7.373% |
| `wikidata_30blk` | `V2b_2p_pair16` | 29,302,206 (`1.019×`) | 118,081 (`1.008×`) | 43,983 | 1,575 | 3,446,392 | **373,660** (`5.058×`) | 10.842% |
| `wikidata_30blk` | `V2_pair16` | 30,528,506 (`1.062×`) | 53,723 (`0.459×`) | 33,158 | 85 | 3,579,890 | **374,784** (`5.073×`) | 10.469% |
| `wikidata_30blk` | `V3_triple8` | 37,740,488 (`1.313×`) | 58,501 (`0.499×`) | 33,186 | 158 | 4,512,141 | **412,612** (`5.585×`) | 9.144% |
| `wikidata_30blk` | `U0_u8_ctrl` | 36,799,034 (`1.280×`) | 27,036 (`0.231×`) | 33,111 | 39 | 4,178,029 | **83,259** (`1.127×`) | 1.993% |
| `wikidata_30blk` | **`R1_u8_2p_steps32`** | **28,165,120 (`0.980×`)** | **64,374 (`0.550×`)** | 43,749 | 1,529 | 3,393,064 | **73,595 (`0.996×`)** | 2.169% |
| `wikidata_30blk` | `R2_2ch_steps32_1t` | 40,474,295 (`1.408×`) | 135,751 (`1.159×`) | 62,562 | 2,289 | 4,007,418 | **74,766** (`1.012×`) | 1.866% |
| `text_15blk` | `C1_samebin` | 87,186,332 (`1.000×`) | 365,612 (`1.000×`) | 128,593 | 12,845 | 10,399,044 | **283,431** (`1.000×`) | 2.726% |
| `text_15blk` | `V1_step16` | 89,339,867 (`1.025×`) | 164,833 (`0.451×`) | 92,584 | 3,944 | 10,204,981 | **825,393** (`2.912×`) | 8.088% |
| `text_15blk` | `V2_pair16` | 90,986,073 (`1.044×`) | 166,778 (`0.456×`) | 92,626 | 4,130 | 10,452,284 | **1,052,279** (`3.713×`) | 10.067% |
| `text_15blk` | `V3_triple8` | 109,208,878 (`1.253×`) | 176,435 (`0.483×`) | 92,683 | 4,383 | 12,392,095 | **1,292,735** (`4.561×`) | 10.432% |
| `text_15blk` | `U0_u8_ctrl` | 110,850,221 (`1.271×`) | 82,576 (`0.226×`) | 92,542 | 1,278 | 12,520,146 | **320,974** (`1.132×`) | 2.564% |
| `text_15blk` | **`R1_u8_2p_steps32`** | **85,468,567 (`0.980×`)** | **201,011 (`0.550×`)** | 128,534 | **5,413** | 10,465,691 | **283,103 (`0.999×`)** | 2.705% |
| `text_15blk` | `R2_2ch_steps32_1t` | 122,753,121 (`1.408×`) | 415,339 (`1.136×`) | 178,687 | 24,765 | 12,309,628 | **284,769** (`1.005×`) | 2.313% |

---

## 5. Attempt 2 Rescue Results (`n = 13`, All 4 Matrices)

Raw tables: [`rescue_default_warm.tsv`](results/rescue_default_warm.tsv), [`rescue_default_cold64.tsv`](results/rescue_default_cold64.tsv), [`rescue_jcc32_warm.tsv`](results/rescue_jcc32_warm.tsv), [`rescue_jcc32_cold64.tsv`](results/rescue_jcc32_cold64.tsv).

| Corpus | Arm | `default` warm (vs C1 / C0) | `default` cold64 (vs C1 / C0) | `jcc32` warm (vs C1 / C0) | `jcc32` cold64 (vs C1 / C0) | Rule Verdict |
|---|---|---:|---:|---:|---:|---|
| `wikidata.bz2` | **`R1_u8_2p_steps32`** | **0.9416** [0.939,0.949] / **0.9766** (13/13) | **0.9529** [0.943,0.960] / **0.9781** (13/13) | **0.9561** [0.953,0.972] / **0.9871** (10/13) | **0.9494** [0.943,0.961] / **0.9757** (12/13) | **PARTIAL** (direct-`u8` only) |
| `wikidata.bz2` | `R2_2ch_steps32_1t` | `1.4676` (ren 11.0 ms) | `1.4826` (ren 19.0 ms) | `1.4110` (ren 14.7 ms) | `1.3986` (ren 14.3 ms) | **STOP** (`dead-ends:105` settled) |
| `wikidata.bz2` | `R3_2ch_2t_wall` / `_cpu` | `2.676` / `1.152` | `4.002` / `1.233` | `3.329` / `1.196` | `3.759` / `1.358` | **STOP (2T)** |
| `wikidata_ge100k` (92 blk) | **`R1_u8_2p_steps32`** | **0.9581** / **0.9858** (13/13) | **0.9633** / **0.9857** (13/13) | **0.9707** / **0.9855** (8/13) | **0.9723** / 0.9948 (7/13) | Consistent |
| `text.bz2` | **`R1_u8_2p_steps32`** | **0.9682** / 0.9962 (9/13) | **0.9540** / 1.0000 (6/13) | **0.9795** / 0.9886 (9/13) | **0.9782** / 1.0076 (4/13) | Consistent |
| `text.bz2` | `R2_2ch_steps32_1t` | `1.4425` (ren 1.76 ms) | `1.4297` (ren 1.23 ms) | `1.3935` (ren 1.15 ms) | `1.3795` (ren 1.20 ms) | **STOP (1T)** |
| `text.bz2` | `R3_2ch_2t_wall` / `_cpu` | `2.745` / `1.107` | `3.343` / `1.115` | `3.120` / `1.180` | `2.354` / `1.238` | **STOP (2T)** |
| `random.bz2` | `R1_u8_2p_steps32` | `0.9959` vs C1 | `0.9983` vs C1 | `1.0523` vs C1* | `1.0485` vs C1* | *Non-runs route (0/9) |
| `records.bz2` | `R1_u8_2p_steps32` | `0.9968` vs C1 | `0.9985` vs C1 | `1.0351` vs C1* | `1.0264` vs C1* | *Non-runs route (0/11) |

---

## 6. Stage C — End-to-End Whole-Decode Composition (`n = 9`, Byte-Exact)

Raw tables: [`stage_c_default.tsv`](results/stage_c_default.tsv), [`stage_c_jcc32.tsv`](results/stage_c_jcc32.tsv).
All 6 arms decoded `wikidata.bz2` (`209,700,196` bytes, 431 blocks) and `text.bz2` (`15,875,364` bytes, 15 blocks) byte-identically to `mibz2::decode` (`VmHWM = 694–699 MiB` shared across the single process holding all allocations).

### `jcc32` Build — `wikidata.bz2` (431 blocks, 209.7 MB)

| Arm | Wall ms | Proc CPU ms | Wall vs ref [95% CI] | Wins | Scan ms | Front ms | Inverse ms | RLE1+CRC ms |
|---|---:|---:|---|---:|---:|---:|---:|---:|
| `S0_shipped_1t` (`OpenCells`) | 1008.60 | 854.72 | `1.0000` (ref) | 0/9 | — | — | — | — |
| `S0_shipped_2t` (`decode_parallel(2)`) | 925.60 | 979.70 | **`0.9080`** [0.837, 0.998] | 8/9 | — | — | — | — |
| `S1_pipe_c1_1t` (matched ctrl) | 1473.85 | 1233.27 | `1.0000` (ref) | 0/9 | 82.45 | **74.78** | 1078.86 | 222.70 |
| `S2_pipe_v2_pair16_1t` (`V2_pair16`) | 1534.60 | 1290.04 | `1.0243` [1.007, 1.400] | 1/9 | 88.36 | **141.94** (+67.2) | 1090.63 | 224.61 |
| `S3_pipe_r1_u8_paid_1t` (`u16->u8 + R1`) | 1539.36 | 1276.30 | `1.0469` [0.995, 1.082] | 2/9 | 87.40 | **114.21** (+39.4) | 1086.24 | 225.49 |
| `S4_pipe_r3_2t_pool` (intra-block 2T) | 1596.82 | 1283.28 | `1.0670` [0.875, 1.121] | 3/9 | 82.05 | **194.61** (+119.8) | 1073.84 | 210.72 |

*(Under `default`, `S0_shipped_2t / S0_shipped_1t = 0.5547 [0.489, 0.671]` (9/9 wins) on `wikidata` and `0.5286 [0.494, 0.600]` (9/9 wins) on `text`.)*

---

## 7. Premise Reassessment in Light of `#3173` and `#3183`

The two overnight validation and implementation swarms ([`#3173`](../../docs/journal/2026-12-13-validation-swarm-handoff.md), [`#3183`](../../docs/journal/2026-12-13-implementation-swarm-handoff.md)) established two recurring laws: (i) any separate construction/conversion/recovery pass costs as much as or more than the stage it replaces (`tile-mask-through-worker`, `width-deadline-execution`, `line-rendezvous-charged`, `entrant-threads`), and (ii) coarse block parallelism (`PSHL` / `decode_parallel`) dominates fine-grained intra-block synchronization (`entrant-threads` `1.565×` slower than block parallelism).

This investigation extends both laws directly to the MTF+RLE2 front:
1. **Compound permutation tables (`STEP16`, `PAIR16`, `TRIPLE8`) are fundamentally blocked by data-dependent branch entropy (`Bcm` `3.4–5.6×`)** against `STEPS32`'s branchless `s < 33` (`98.5%`) design. No i9 run is justified.
2. **Two-chain equivariant AVX2 MTF (`dead-ends.tsv:105`) is closed cleanly:** `STEPS32` is throughput/Port-5/instruction-count bound (`Ir = 1.408×` matches runtime `1.411×` with flat `Bcm`), and `π_A` rename adds `+17–29%` overhead; on 2 threads, intra-block equivariant splitting cannot beat block parallelism.
3. **One concrete, narrow co-design lever survives (`R1_u8_2p_steps32`):** 2-pass compact `u8+pos256` + branchless `STEPS32` cuts `Ir` (`−2.0%`), cuts `D1mr` (`−45%`), keeps `Bcm` unchanged (`0.996×`), and saves `−4.4%..−5.8%` vs `C1` (`−1.3%..−2.4%` vs `C0`) on `wikidata`. Because Stage C proves a post-scan `u16 -> u8` conversion pass erases the gain (`+39.4 ms`), **`R1_u8_2p_steps32` should only be pursued jointly with a Huffman scanner that natively stages `u8+pos256` (eliminating `Huff::decode_run`'s `u8 -> u16` widening at the source)**, with a specialized `pos256.is_empty()` branchless path so `s >= 33` carries zero patch-check overhead.

**Derived i9-10900K arithmetic (NOT a physical measurement):** Pinned `tile-mask-pool-arm` / `lowest-measured-decoding-floors.md` price MTF+RLE2 at `6.10 ms` wall under live scanning (`M/none`) and `16.71 ms` wall when scanning is free (`MS/S`) on `×4` at 10T. A `~2.3%` front-only saving from `R1_u8_2p_steps32` alone is worth only `~0.14–0.38 ms` on i9 — far below the standalone workstation-run bar unless paired with direct-`u8` scanner savings (reducing scanner `u8 -> u16` widening and cross-core symbol traffic by `50%`).
