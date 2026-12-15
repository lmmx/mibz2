# `pair32-collective-mtf-front`: Branchless `PAIR32` Collective MTF Front & L1d-Resident `Huff -> Runs` Fusion on Post-#3399 Compact `u8` Handover

- **Investigation:** `decoder-composition--pair32-collective-mtf-front`
- **Base commit (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206` (v0.5.28, post-#3399 compact `u8` `SymBuf` handover)
- **Final Verdict:** **SCOPED STOP** on both mechanisms (`branchless-pair32-quadrant-mtf-front` and `1 KiB` chunked `fused-u8-huff-front` `F1_P32` / `F2_S0`). Zero workstation spend requested.
- **Hardware / Evidence Boundary:** All timings are **local 2-vCPU Intel Xeon VM diagnostics** (`x86_64`, AVX2/BMI1/BMI2/LZCNT/POPCNT, `32 KiB` L1d, `256 KiB` L2, `45 MiB` L3, `rustc 1.100.0`, `CLOCK_PROCESS_CPUTIME_ID`), paired with deterministic **Valgrind Callgrind** (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64`). None of these numbers are physical i9-10900K measurements.

---

## 1. Executive Summary

We built, differentially verified (100% Rule 0 exactness across 961/961 algebraic pairs, 5 corpora, `wikidata_x4.bz2` 838.8 MB, and 13/13 malformed `ErrorKind` cases), and measured **14 executable variants** across two co-designed entropy-to-runs mechanisms on top of production compact `u8` `SymBuf`:

1. **Axis A — Branchless `PAIR32` Collective MTF Front (`32 KiB` sign-XOR & `64 KiB` pre-XORed pair monoids, linear & 4-quadrant, across 4 progressive microarchitectural refinements `v1 -> v4`):**
   - **Result (`driver_jcc32`, JCC-clean):** Even after eliminating all hot-loop register spills (`Dw = 48.51M` vs `S0_stock 48.09M`, `+0.9%`), cutting memory reads by `-19.7%` to `-37.9%` (`Dr`), halving Port-5 `vpshufb` uops (`4 -> 2/literal`), and eliminating double-tested slow-pair branches, the fastest `PAIR32` realization (`P32v4_64b_u8s`) still loses at **`1.0706×`** (`65.15 ms` vs `60.57 ms`, 95% CI `[1.0660, 1.0859]`, `0/9` wins) on pinned `wikidata.bz2` and **`1.1031×`** (`27.14 ms` vs `24.41 ms`, `0/9`) on `text.bz2`.
   - **Exact 3-term physical obstruction (Callgrind `wikidata.bz2`):**
     1. *Instruction floor:* `S0_stock`'s `front_avx2_u8` inner loop is already 24 instructions/literal with all 4 `STEPS` loads folded into `vpshufb`. Composing two steps into `PAIR32_64B` saves 7 vector instructions/pair while adding `+10` scalar pair-management instructions/pair -> **`+4.9% Ir`** (`443.90M` vs `423.06M`) for `64 KiB` and **`+18.6% Ir`** (`501.90M`) for `32 KiB` sign-XOR.
     2. *L1d capacity law:* Growing the MTF permutation table from `2 KiB` (`STEPS`, `7,808` misses) to `32–64 KiB` (`PAIR32`) raises front `D1mr` by **`1.78×–3.65×`** (`895.7k -> 1.59M / 3.27M`).
     3. *Branch misprediction floor:* Pair guards and word-boundary parity add **`+11.7%–19.8% Bcm`** (`1.061M -> 1.185M / 1.271M`).
   - **Methodological catch (Intel JCC-32B erratum):** Under `driver_default` (without `-Cllvm-args=-x86-branches-within-32B-boundaries`), code placement shifted `S0_stock` onto a 32-byte JCC boundary (`60.57 ms -> 79.60 ms`, `+31.4%`), creating a **spurious `0.9366×` (9/9 wins)** false positive for `P32v4_32b_u8s` that completely reversed under `driver_jcc32` (`1.0905×`, `0/9` wins).

2. **Axis B — Zero-`SymBuf`, Zero-`vzeroupper`, L1d-Resident `Huff -> Runs` Fusion (`F1_P32` and `F2_S0`):**
   - **Result (`driver_jcc32`):** Compiling `decode_runs_avx2` with matching `avx2,bmi1,bmi2,lzcnt,popcnt` features and draining `Huff::decode_run`'s L1d-hot `1 KiB` chunk directly into `S0_stock`'s `2 KiB` `STEP32_64B` front (`F2_S0`) achieved massive cache reductions on `wikidata.bz2`: **`-36.2% D1mr`** (`1.43M -> 916k`, with front-only `D1mr` collapsing `-92.5%` from `895.5k -> 67.3k`), **`-43.7% D1mw`**, and **`-44.4% DLmw`**.
   - **Yet `F2_S0` still regressed `+7.92%` stage CPU** (`137.37 ms` vs `126.86 ms`, `[1.0652, 1.0864]`, `0/9` wins) and **`+3.06%` whole-decode CPU** (`770.37 ms` vs `734.55 ms`, `1/5` wins) because post-#3399 compact `u8` `SymBuf` (`~55 KiB/block`) already fits inside `256 KiB` L2, so saving `~519k` L1d/L2 misses (`~3 ms`) cannot pay for `1 KiB` chunk-boundary state reloading, `&mut self.counts` aliasing, and boundary exits (`+15.8% Ir`, `+23.4% Dr`, `+8.4% Bcm`).

---

## 2. Verification & Safety Audit (Rule 0 — 100% PASS)

All arms compiled as isolated fat-LTO overlays inside `target/pair32-collective-mtf-front/` (zero edits to root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`).

- **Algebraic proof:** `961/961` `(n1, n2) ∈ [1..=31]²` pairs exact across `PAIR32_LIN`, `PAIR32_QUAD`, `PAIR32_64B_LIN`, `PAIR32_64B_QUAD`.
- **Corpus exactness (record-for-record `Runs` parity + byte-exact `seq` + `pool W=2`):**
  - `wikidata.bz2` (`431 blks`, `209,700,196 B`, fold `59f7476f7df7e002`) — PASS
  - `wikidata_x4.bz2` (`1,724 blks`, `838,800,784 B`, fold `a863161241045035`) — PASS
  - `text.bz2` (`30 blks`, `31,750,742 B`, fold `6e3a6aa3142a735e`) — PASS
  - `runs.bz2` (`1 blk`, `20,000,375 B`, fold `c27c4c3baa713511`) — PASS
  - `records.bz2` (`22 blks`, `19,200,000 B`, fold `4c6ab6a6952c035c`) — PASS
  - `random.bz2` (`18 blks`, `16,000,000 B`, fold `4280e22687576dbd`) — PASS
- **Malformed-input `ErrorKind` parity:** `13/13` cases exact (`empty`, `short_magic`, `bad_magic`, `bad_level`, `trunc_hdr`, `trunc_mid_blk`, `trunc_payload`, `trunc_trailer`, `bad_block_magic`, `randomised`, `bad_block_crc`, `bad_stream_crc`, `trailing_garbage`).
- **B5 memory safety:** Valgrind Memcheck caught an unaligned `_mm256_load_si256` `#GP` on `FusedPair32State::tail` (`77bca54d5`); both `FusedPair32State` and `FusedS0State` are now `#[repr(C, align(64))]` with `tail: [u8; 224]` at offset 0.

---

## 3. Complete Experimental Results (Append-Only Ledger)

### 3.1 Axis A — Front-Only Progression (`wikidata.bz2`, 431 blks, n=9 paired CPU ms)

| Stage / Commit | Arm | Build | Med CPU ms | Ratio vs `S0_stock` | 95% CI | Wins | Key Diagnostic |
|---|---|---|---:|---:|---|---:|---|
| Attempt 1 (`7e4a4e5f5`) | `S0_stock` | `default` | 61.06 | 1.0000× | — | — | Baseline |
| Attempt 1 (`7e4a4e5f5`) | `P32_lin` | `default` | 72.59 | 1.1923× | [1.1590, 1.2108] | 0/9 | 5 GPR spills/pair (`+14.6M Dw` on `text`) |
| Attempt 1 (`7e4a4e5f5`) | `P32_quad` | `default` | 81.33 | 1.3347× | — | 0/9 | `quad_idx` adds `+31.2M Ir` for `-30k D1mr` |
| Attempt 1 (`7e4a4e5f5`) | `P32_64b_s32` | `default` | 91.30 | 1.5006× | — | 0/9 | `quad_idx` + packed `u32` store spill tax |
| Attempt 2 (`77bca54d5`) | `S0_stock` | `default` | 65.33 | 1.0000× | — | — | Baseline |
| Attempt 2 (`77bca54d5`) | `S1_step32_cold` | `default` | 76.15 | 1.1783× | [1.1662, 1.1891] | 0/9 | **Control!** Outlined `call` adds `+32.3M Ir` |
| Attempt 2 (`77bca54d5`) | `P32v2_lin` | `default` | 78.52 | 1.1943× | [1.1774, 1.2085] | 0/9 | `-11.0M Ir` vs `S1`, `-4.2M Dw` vs `S0` |
| Attempt 2 (`77bca54d5`) | `P32v2_64b_lin` | `default` | 79.69 | 1.2089× | [1.1851, 1.5862] | 0/9 | `-21.8M Ir` vs `S1`, `+639k D1mr` |
| Attempt 3 (`4990fce96`) | `S0_stock` | `default` | 72.19 | 1.0000× | — | — | Leaf baseline |
| Attempt 3 (`4990fce96`) | `P32v3_64b_u8s` | `default` | 72.85 | 0.9989× | [0.9479, 1.0254] | 5/9 | 0 `call`s; still 4 spills + double-test `s2` |
| Exploratory `v4` (`3b1dfa7d8`) | `S0_stock` | `default` | 79.60 | 1.0000× | — | — | **JCC-poisoned (+31.4% vs jcc32!)** |
| Exploratory `v4` (`3b1dfa7d8`) | `P32v4_32b_u8s` | `default` | 74.83 | 0.9366× | [0.9327, 0.9427] | 9/9 | **Spurious JCC-erratum false positive!** |
| **Exploratory `v4` (`3b1dfa7d8`)** | **`S0_stock`** | **`jcc32`** | **60.57** | **1.0000×** | — | — | **JCC-clean true baseline** |
| **Exploratory `v4` (`3b1dfa7d8`)** | **`P32v4_64b_u8s`** | **`jcc32`** | **65.15** | **1.0706×** | **[1.0660, 1.0859]** | **0/9** | **0 spills, 1.0706× (`text`: 1.1031×, 0/9)** |
| **Exploratory `v4` (`3b1dfa7d8`)** | **`P32v4_32b_u8s`** | **`jcc32`** | **66.06** | **1.0905×** | **[1.0682, 1.0996]** | **0/9** | **0 spills, 1.0905× (`text`: 1.1365×, 0/9)** |

### 3.2 Axis A — Deterministic Callgrind Attribution (`wikidata.bz2`, `driver_jcc32`, `front` function inclusive)

| Arm (`wikidata.bz2`) | `Ir` | `Dr` | `Dw` | `D1mr` | `Bc` | `Bcm` |
|---|---:|---:|---:|---:|---:|---:|
| **`S0_stock` (`front_avx2_u8`, 2 KiB)** | **423.06M** | **80.22M** | **48.09M** | **895,747** | **49.55M** | **1,060,908** |
| `P32v4_64b_u8s` (64 KiB, 0 `vpxor`) | 443.90M (+4.9%) | 64.41M (-19.7%) | 48.51M (+0.9%) | 3,272,297 (3.65×) | 42.49M (-14.3%) | 1,184,790 (+11.7%) |
| `P32v4_32b_u8s` (32 KiB, sign-XOR) | 501.90M (+18.6%) | 49.82M (-37.9%) | 48.51M (+0.9%) | 1,593,234 (1.78×) | 42.49M (-14.3%) | 1,271,090 (+19.8%) |

### 3.3 Axis B — Paid `scan + front` (`stage`) & Whole-Decode (`seq`) (`driver_jcc32`, `be4ec3f2b`)

| Corpus & Mode | `S0_stage` ms | `F1_P32_stage` ms (ratio) | `F2_S0_stage` ms (ratio) | `F2_S0` 95% CI | Wins |
|---|---:|---:|---:|---|---:|
| `wikidata.bz2` `stage` (n=9) | 126.86 | 163.30 (1.2883×) | **137.37 (1.0792×)** | [1.0652, 1.0864] | 0/9 |
| `text.bz2` `stage` (n=9) | 55.54 | 69.17 (1.2488×) | **58.35 (1.0451×)** | [1.0124, 1.0763] | 1/9 |
| `runs.bz2` `stage` (n=9) | 1.36 | 1.38 (1.0411×) | **1.35 (0.9977×)** | [0.8440, 1.1015] | 5/9 |
| `records.bz2` `stage` (n=7) | 290.59 | 313.82 (1.0854×) | **288.54 (0.9980×)** | [0.9811, 1.0108] | 6/7 |
| `random.bz2` `stage` (n=7) | 251.86 | 267.09 (1.0663×) | **275.19 (1.0987×)** | [0.9646, 1.2213] | 2/7 |
| `wikidata.bz2` `seq` (n=5) | 734.55 | — | **770.37 (1.0306×)** | [0.9988, 1.0658] | 1/5 |

### 3.4 Axis B — Deterministic Callgrind Attribution (`wikidata.bz2` `stage`, `driver_jcc32`, program totals)

| Arm | `Ir` | `Dr` | `Dw` | `D1mr` | `D1mw` | `DLmw` | `Bcm` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`S0_stage` (production `u8` `SymBuf`)** | **765.59M** | **118.81M** | **75.73M** | 1,434,666 | 1,142,756 | 29,185 | **2,293,256** |
| `F1_P32_stage` (`PAIR32` + `bmi2` 1 KiB) | 1,091.35M (+42.6%) | 141.70M | 84.49M | 3,111,111 (2.17×) | 661,530 (-42.1%) | 16,222 (-44.4%) | 2,660,149 (+16.0%) |
| **`F2_S0_stage` (`STEP32` + `avx2` 1 KiB)** | 886.89M (+15.8%) | 146.63M (+23.4%) | 76.63M | **915,838 (-36.2%)** | **643,336 (-43.7%)** | **16,221 (-44.4%)** | 2,485,897 (+8.4%) |

---

## 4. Implications for Future Research Toward 10 GB/s

1. **Close the entire `PAIR16`/`TRIPLE8`/`PAIR32` MTF-table family on `x86_64` AVX2 (`32 KiB` L1d):** Together with `#3195`, this proves that neither narrower pair/triple guards (`<16`/`<8`, blocked by `3.4×–5.6× Bcm`) nor full-width branchless pair monoids (`<32`, blocked by `1.78×–3.65× D1mr`, `+4.9%–18.6% Ir`, and `+11.7%–19.8% Bcm`) can beat `S0_stock`'s `2 KiB` 24-instruction leaf `STEPS` kernel.
2. **Close post-#3399 `1 KiB` chunked `Huff -> front` streaming via `&mut self` state:** Post-#3399 `u8` `SymBuf` (`~55 KiB/block`) is already L2-resident, so eliminating `SymBuf` via `1 KiB` chunked draining saves only `~3 ms` of L1d/L2 traffic while paying `+15.8% Ir` and `+8.4% Bcm` across chunk boundaries. Future entropy-to-runs breakthroughs must act *inside* Huffman decoding itself (collapsing RUNA/RUNB or emitting run descriptors directly at acquisition) or parallelize Huffman acquisition across lanes/blocks (`#3196`).
3. **Always gate AVX2 front micro-benchmarks on `-Cllvm-args=-x86-branches-within-32B-boundaries` (`jcc32`):** Single-function code shifts routinely move `front_avx2_u8` onto a 32-byte JCC boundary (`+31%` swing), fabricating false wins under `default` builds.

---

## 5. Reproduction

```bash
python3 research/composition-probes/pair32-collective-mtf-front/build.py default
python3 research/composition-probes/pair32-collective-mtf-front/build.py jcc32
./target/pair32-collective-mtf-front/driver_default verify <corpora_dir>
./target/pair32-collective-mtf-front/driver_jcc32 front4 <corpora_dir>/wikidata.bz2 9
./target/pair32-collective-mtf-front/driver_jcc32 stage <corpora_dir>/wikidata.bz2 9
./target/pair32-collective-mtf-front/driver_jcc32 seq <corpora_dir>/wikidata.bz2 5
```
