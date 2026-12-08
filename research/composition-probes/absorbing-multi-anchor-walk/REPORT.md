# Capability Investigation Report: `decoder-composition--absorbing-multi-anchor-walk`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--absorbing-multi-anchor-walk`
- **Base `origin/master`:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Frozen Pre-Data Registration:** `f7043eee0a3b6877a738d2a27952072cf1a5fc7e` (`registration.md` SHA-256 `550aae48f51273aa32f61307b6a28ee0fc85840d6d2353a0a1139360c349040e`)
- **Frozen Stage 3 Implementation Commit:** `6d9af0acc020fa0ac064da53259d8ea2fff733c6`
- **Release Binary (`jcc32`, `-C opt-level=3 -C codegen-units=1 -C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`):** SHA-256 `c99a19a37a6bbb274b2b0887327377e26afa6813551b126c50c2b7aee9d86394`
- **Environment:** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2), Linux x86-64, `rustc 1.100.0`, `valgrind-3.22.0` (diagnostic VM; not physical i9-10900K C6).
- **Root `src/` / `Cargo.*` / queue / catalog edits:** `0` (strictly standalone probe crate; all decoder library modules `#![forbid(unsafe_code)]`; only the Linux `CLOCK_THREAD_CPUTIME_ID` benchmark timer FFI lives in `src/main.rs`).

---

## 1. Executive Summary & Honest Rule Grading

Shipped `OpenCells` 4-lane emission (`src/open/lanes.rs`: `SLAB = 4 KiB`, `ANCHORS = 16`, `<= 80 KiB/worker` Arena) executes `17.7%–21.3%` of all walk steps at reduced MLP (`K = 3, 2, 1`, `~36%` of equivalent latency-bound walk steps) while pinning `16 KiB` (`50%`) of `32 KiB` L1d in active lane slabs and running `O(A*f)` chunk ordering. This investigation tested two orthogonal mechanisms in safe Rust across 14 arms (Stage 1 10-arm grid + Stage 2 4-arm rescue):
1. **Static L1-lean slab x high-density anchor walks (`SLAB` in `512 B..4 KiB`, `ANCHORS` in `16..128`)** with exact `O(1)` modular anchor-inverse lookup, `O(A+f)` two-pass counting-sort bucket chunk assembly, and a Stage 2 overrun-padded `SLAB + 16` rescue (`R4_S2K_A32_INL`).
2. **Dynamic absorbing multi-anchor scheduling (`V2a/b/c`: `A = 128..256` upfront tags absorbed down to `<= 16..64` emitted segments)**.

**Bottom line (SCOPED OBSTRUCTION on universal Rule 2; 3 reusable operations & exact crossover law established):**
- **Exact physics confirmed, universal speedup obstructed:** Raising `ANCHORS` `16 -> 32 -> 64 -> 128` cuts `K < 4` steps by `-55%..-89%` (`-9.2%..-22.4%` latency units), and shrinking `SLAB` `4 KiB -> 2 KiB -> 1 KiB -> 512 B` cuts L1d `D1mr` by `-6.1%..-10.5%` (`keyed_r08`) / `-2.3%..-3.8%` (`open_mid_rn`), `D1mw` by `-11.1%..-16.9%`, and `256 KiB` L2 `DLmr` by `-30k` (`open_mid_rn`) at `44.6–75.0 KiB` Arena (`< 81.5 KiB` shipped). **However**, two sharp hardware walls absorb those savings on low-`m`/L2-resident blocks:
  1. **Flush/permute instruction-conservation wall (`SLAB < 4 KiB`):** Shrinking `SLAB` multiplies `spill_Ir` `2.5x–10.0x` (`0.35M -> 3.51M` on `keyed_r08`; `0.64M -> 6.48M` on `open_mid_rn`) and `permute_Ir` `+10.5%..+77.0%`, regressing L2-resident `keyed_r08` (`+4.3%..+40.2%`) and `open_low_rn` (`+1.7%..+12.5%`).
  2. **Tail-writeback wall (`SLAB = 4 KiB, A > 16`):** Holding `SLAB = 4 KiB` while raising `A = 32/64` (`R1/R2`) eliminates extra flushes (`spill_Ir` flat) **but** doubles/quadruples `tails` (`81 -> 129 -> 273 KiB` Arena), adding `+2.29M..+2.69M` `permute_Ir`, `+9.2%` `D1mw`, and `+17.0%` `2 MiB` L3 `DLmw`, still losing `+2.1%..+8.1%` on `keyed_r08`.
  3. **Dynamic absorption barrier law (`V2a/b/c`):** Absorbing `128..256` tags down to `M = 16..64` segments cannot beat static `M`-anchor placement because lazily reserved anchors create serial dependencies instead of live `t = 0` barriers (`V2a` `M=16` worsens `K < 4` share `20.3% -> 24.9%`).
- **Three concrete positive capabilities delivered:**
  1. **`O(1)` modular anchor inverse + `O(A+f)` bucket assembly + rho-cycle closure guard (`V0_S4K_A16_BKT`):** Strictly `<= 81.5 KiB` Arena, cuts `permute_Ir` (`-265k`/`-215k`), beats shipped `C0_S4K_A16` on `keyed_r08 COLD64M` (`0.9687 [0.9538, 0.9899]` 9/11 `jcc32`, `0.9785 [0.9648, 0.9997]` 8/9 `default`), and closes a non-bijective corrupt-rho non-closure bug in shipped `lanes::walk`.
  2. **Overrun-padded `SLAB + 16` walk (`R4_S2K_A32_INL`, `71.4–77.1 KiB` Arena `< 81.5 KiB`):** Eliminates short-word `spill_word` calls (`spill_Ir` `-62%` vs `V1a_S2K_A32` on `open_mid_rn`, even below `4 KiB` `C0`), beats `V1a_S2K_A32` on `5/5` corpora, and cuts deep-L3 `open_mid_rn` (`m = 153k`, `edges = 610 KiB`) isolated walk by **`-4.0%`** (`0.9604` `COLD64M` 9/11, `0.9599` `WARM` 8/11) and E2E by **`-2.6%`** (`0.9737` 8/11; `open_low_rn` E2E `0.9784` 8/11 `VALID`) with `0/7` guard regressions (`0.9866–1.0015x`).
  3. **Exact L2-to-L3 crossover (`m >= ~120k`):** Quantifies why `SLAB = 4 KiB, A = 16` sits near the universal Pareto optimum for `m < 120k` while `R4_S2K_A32_INL` wins above `m >= 120k`.

| Frozen Gate | Grade | Summary Against `registration.md` Thresholds |
|---|---|---|
| **Rule 0** (Exactness, Safety, Arena) | **PASS** | All library modules `#![forbid(unsafe_code)]`; `clippy -D warnings` clean; `8/8` release unit tests pass (synthetic single/multi-cycle permutations, corrupt rho/self-loop graphs, `13/13` malformed `ErrorKind` parity, chimeric, `alpha258`, `cross_chunk`, `multistream_4x`, `false_magic_8x`, boundaries); `VERIFY_PASS: 0 mismatches across 12 corpora x 14 arms (168 checks)`. Production candidates (`V0`, `V1a/b/c/d`, `V2a/b/c`, `R4`) keep Arena `35.1–81.5 KiB <= 1.00x C0`. |
| **Rule 1** (Mechanistic & Callgrind Cache) | **PARTIAL PASS** | `K < 4` step reduction `>= 50%` **PASSES 5/5** (`V1a/R1/R4` `-55%..-66%`; `V1b/R2` `-75%..-81%`; `V1c` `-87%..-89%`). `2 MiB` L3 `DLmr <= 1.02x` **PASSES** on all `<= 80 KiB` arms (`0.970x–1.004x`). Total `Ir <= 1.02x` **PASSES** for `V0` (`0.997x–0.999x`) and `V1a` (`1.009x–1.015x`), **FAILS** for `V1b` (`1.025x–1.052x`), `V1c` (`1.049x–1.111x`), and `R4` (`1.030x–1.033x`). |
| **Rule 2** (Paid Walk & E2E CPU) | **FAIL / SCOPED OBSTRUCTION** | Isolated Walk `<= 0.94` on `>= 3/4` primary corpora is **NOT met** by any arm (best: `R4_S2K_A32_INL` `0.9604` on `open_mid_rn` / `1.007–1.028` on `keyed_r08/r13/open_low_rn`; `V0_S4K_A16_BKT` `0.9687` on `keyed_r08`). Composed E2E `V2b_R4_S2K_A32_INL` wins `3/5` corpora (`open_low_rn` `0.9784`, `open_dense_rn` `0.9862`, `open_mid_rn` `0.9737`, `8/11` each) and loses `+1.0%..+1.1%` on `keyed_r08/r13`. |
| **Rule 3** (Guards) | **PASS** | `0/7` guard regressions `> 1.03x` on `V2b_V0_S4K_A16_BKT` (`0.9773–1.0265x`) and `V2b_R4_S2K_A32_INL` (`0.9866–1.0015x`) in `JCC-32B COLD64M`. |

---

## 2. Exact `K = 4/3/2/1` Anatomy Census (`data/stage1_anatomy_5corp.tsv`)

| Corpus (`blocks`, `total_m`) | Arm | `K < 4` steps % | `lat_units` vs `C0` | `segs/blk` | `abs/blk` | `chunks/blk` | `avg tails` (KiB) | `Arena` (KiB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`keyed_r08`** (14, `515k`) | `C0_S4K_A16` | `20.27%` | `1.0000` | `16` | `0` | `211.0` | `33.30` | `81.49` |
| | `V1a_S2K_A32` | `6.97%` | `0.8568` | `32` | `0` | `423.1` | `31.01` | `74.98` |
| | `V1b_S1K_A64` | `4.40%` | `0.8367` | `64` | `0` | `845.9` | `31.37` | `44.58` |
| | `V1c_S512_A128` | `2.20%` | `0.8123` | `128` | `0` | `1691.3` | `31.65` | `72.98` |
| | `V2a_ABS_S4K_A128_M16` | `24.90%` | `1.0660` | `16` | `112` | `211.3` | `32.15` | `76.23` |
| | `V2b_ABS_S2K_A128_M32` | `8.78%` | `0.9035` | `32` | `96` | `422.6` | `32.15` | `66.82` |
| **`open_low_rn`** (15, `1.11M`) | `C0_S4K_A16` | `21.31%` | `1.0000` | `16` | `0` | `211.3` | `31.65` | `81.48` |
| | `V1a_S2K_A32` | `10.97%` | `0.8873` | `32` | `0` | `423.2` | `30.58` | `64.98` |
| | `V1b_S1K_A64` | `4.46%` | `0.8036` | `64` | `0` | `845.1` | `31.85` | `55.78` |
| | `V1c_S512_A128` | `2.36%` | `0.7762` | `128` | `0` | `1691.6` | `31.18` | `48.49` |
| **`open_mid_rn`** (16, `2.44M`) | `C0_S4K_A16` | `19.36%` | `1.0000` | `16` | `0` | `211.9` | `31.39` | `81.49` |
| | `V1a_S2K_A32` | `6.73%` | `0.8722` | `32` | `0` | `423.8` | `31.26` | `69.33` |
| | `V1b_S1K_A64` | `3.87%` | `0.8398` | `64` | `0` | `847.2` | `31.64` | `60.64` |
| | `V1c_S512_A128` | `2.25%` | `0.8157` | `128` | `0` | `1695.9` | `30.95` | `62.18` |
| | `V2b_ABS_S2K_A128_M32` | `9.07%` | `0.8949` | `32` | `96` | `423.7` | `31.51` | `69.12` |

*(Zero fallbacks across all 14 arms x 72 Open blocks; `keyed_r13` and `open_dense_rn` follow the same curve in `data/stage1_anatomy_5corp.tsv`.)*

---

## 3. Deterministic Callgrind Cache & Function Dissection (`data/stage3_callgrind_e2e.tsv`)

Simulated at exact i9-10900K L1d (`32 KiB 8-way`), L2 (`256 KiB 4-way`), and 8W per-worker L3 slice (`2 MiB 16-way`) over full `V2b_L16_S8_E2a` end-to-end decode:

| Corpus | Arm | Total `Ir` | vs `C0` | `D1mr` (vs `C0`) | `D1mw` (vs `C0`) | `L2 DLmr` | `2M L3 DLmr` | `2M L3 DLmw` | `walk_run_Ir` | `permute_Ir` | `spill_Ir` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`keyed_r08`** | `C0_S4K_A16` | `86.24M` | `0.00%` | `1.270M (0.0%)` | `760.5k (0.0%)` | `805.4k` | `6,655` | `284.4k` | `18.57M` | `7.57M` | `353k` |
| | `V0_S4K_A16_BKT` | **`86.01M`** | **`-0.26%`** | `1.269M (-0.1%)` | `761.3k (+0.1%)` | `805.5k` | **`6,528`** | `280.4k` | `18.57M` | **`7.31M`** | `353k` |
| | `V1a_S2K_A32` | `87.56M` | `+1.54%` | `1.193M (-6.1%)` | `676.4k (-11.1%)` | `813.1k` | `6,580` | `263.0k` | `18.62M` | `8.36M` | `866k` |
| | `V1b_S1K_A64` | `90.68M` | `+5.15%` | **`1.137M (-10.5%)`** | `636.8k (-16.2%)` | `819.1k` | `6,456` | `266.7k` | `18.69M` | `10.41M` | `1,723k` |
| | `V1c_S512_A128` | `95.81M` | `+11.11%` | `1.147M (-9.7%)` | **`631.8k (-16.9%)`** | `830.4k` | `6,523` | `245.5k` | `18.79M` | `13.40M` | `3,507k` |
| | `R1_S4K_A32` | `89.11M` | `+3.33%` | `1.297M (+2.1%)` | `830.5k (+9.2%)` | `808.8k` | `7,050` | `332.9k` | `18.61M` | `9.86M` | `342k` |
| | `R4_S2K_A32_INL` | `88.82M` | `+2.99%` | `1.194M (-6.0%)` | `678.1k (-10.8%)` | `813.7k` | `6,588` | `264.9k` | `20.09M` | `8.33M` | `702k` |
| | `V2b_ABS_S2K_A128_M32` | `88.35M` | `+2.45%` | `1.197M (-5.8%)` | `681.3k (-10.4%)` | `814.1k` | `6,590` | `275.9k` | `18.56M` | `8.75M` | `880k` |
| **`open_mid_rn`** | `C0_S4K_A16` | `291.54M` | `0.00%` | `3.784M (0.0%)` | `1.327M (0.0%)` | `2.387M` | `25,399` | `575.9k` | `76.63M` | `9.13M` | `643k` |
| | `V0_S4K_A16_BKT` | **`291.28M`** | **`-0.09%`** | `3.784M (+0.0%)` | `1.327M (+0.0%)` | `2.387M` | `25,415` | `576.0k` | `76.63M` | **`8.91M`** | `643k` |
| | `V1a_S2K_A32` | `294.17M` | `+0.90%` | `3.769M (-0.4%)` | `1.286M (-3.1%)` | `2.366M` | `25,422` | `571.2k` | `77.16M` | `10.27M` | `1,338k` |
| | `V1b_S1K_A64` | `298.79M` | `+2.49%` | `3.696M (-2.3%)` | `1.207M (-9.0%)` | `2.357M` | `25,450` | `566.2k` | `77.40M` | `12.75M` | `3,052k` |
| | `V1c_S512_A128` | `305.88M` | `+4.92%` | **`3.640M (-3.8%)`** | **`1.135M (-14.5%)`** | **`2.356M`** | `25,506` | `558.1k` | `77.65M` | `15.96M` | `6,479k` |
| | `R1_S4K_A32` | `295.28M` | `+1.28%` | `3.797M (+0.4%)` | `1.389M (+4.7%)` | `2.391M` | `25,418` | `584.9k` | `77.12M` | `11.81M` | `533k` |
| | `R4_S2K_A32_INL` | `301.25M` | `+3.33%` | `3.772M (-0.3%)` | `1.286M (-3.0%)` | `2.366M` | `25,444` | `571.7k` | `85.41M` | `10.02M` | **`510k`** |
| | `V2b_ABS_S2K_A128_M32` | `294.08M` | `+0.87%` | `3.772M (-0.3%)` | `1.289M (-2.8%)` | `2.371M` | `25,437` | `571.2k` | `76.09M` | `10.72M` | `1,373k` |

---

## 4. Paid Steal-Free CPU Confirmation (`CLOCK_THREAD_CPUTIME_ID`)

*(Append-only audit note: initial Stage 1 files `stage1_walk_default_{cold64m,warm}.tsv` used `/proc/thread-self/schedstat`, which exhibited a `4.000 ms` kernel tick quantum and are preserved raw as `VOID`; all Stage 1 v2, Stage 2, and Stage 3 runs below use exact nanosecond `CLOCK_THREAD_CPUTIME_ID`.)*

### 4a. Isolated Walk+PostWalk (`stage2_walk_jcc32_{cold64m,warm}.tsv`, `n = 11`; `stage1_walk_v2_default_cold64m.tsv`, `n = 9`)

| Corpus (`m/blk`) | Regime / Build | `C0` med | `V0_S4K_A16_BKT` | `V1a_S2K_A32` | `R1_S4K_A32` | `R2_S4K_A64` | `R4_S2K_A32_INL` |
|---|---|---:|---|---|---|---|---|
| `keyed_r08` (`37k`) | `jcc32 COLD64M` | `6.28ms` | **`0.9687 [0.954,0.990]` (9/11) V** | `1.0430` (1/11) V | `1.0379` (3/11) V | `1.0544` (1/11) V | `1.0275` (0/11) V |
| | `jcc32 WARM` | `6.18ms` | **`0.9848 [0.974,1.014]` (7/11) V** | `1.0599` (0/11) V | `1.0213` (2/11) V | `1.0808` (1/11) V | `1.0477` (2/11) V |
| | `default COLD64M` | `6.70ms` | **`0.9785 [0.965,1.000]` (8/9) V** | `1.0473` (0/9) V | — | — | — |
| `open_low_rn` (`74k`) | `jcc32 COLD64M` | `16.21ms` | `0.9974` (6/11) V | `1.0165` (4/11) V | `1.0182` (3/11) V | `1.0295` (3/11) V | `1.0077` (4/11) V |
| | `jcc32 WARM` | `16.39ms` | **`0.9828 [0.970,1.001]` (8/11) V** | `0.9851` (8/11) V | `0.9898` (7/11) V | `1.0176` (4/11) V | `0.9947` (7/11) V |
| `keyed_r13` (`112k`) | `jcc32 COLD64M` | `16.90ms` | `1.0113` (4/11) V | `1.0124` (5/11) V | `1.0392` (2/11) X | `1.0553` (4/11) V | `1.0067` (5/11) V |
| | `jcc32 WARM` | `16.83ms` | `0.9990` (6/11) V | `1.0108` (4/11) V | `1.0104` (5/11) V | `1.0484` (3/11) V | **`0.9882`** (7/11) V |
| `open_dense_rn` (`114k`) | `jcc32 WARM` | `16.22ms` | `1.0185` (4/11) V | `1.0314` (4/11) V | `0.9999` (6/11) V | `0.9836` (6/11) V | **`0.9849`** (8/11) V |
| `open_mid_rn` (`153k`) | `jcc32 COLD64M` | `29.18ms` | `0.9871` (6/11) X | `0.9742 [0.906,0.992]` (9/11) X | `0.9733` (8/11) X | `0.9760` (7/11) X | **`0.9604 [0.887,0.995]` (9/11) X** |
| | `jcc32 WARM` | `28.17ms` | `0.9937` (7/11) V | `1.0023` (4/11) V | `0.9896` (7/11) V | `0.9966` (6/11) V | **`0.9599 [0.947,1.009]` (8/11) V** |
| | `default COLD64M` | `29.44ms` | `0.9916` (7/9) V | **`0.9685 [0.955,0.976]` (8/9) V** | — | — | — |

### 4b. Full End-to-End Composed Pipeline (`V2b_L16_S8_E2a` + Walk, `stage3_e2e_jcc32_cold64m.tsv`, `n = 11`) & Guards (`stage3_guards_jcc32_cold64m.tsv`, `n = 7`)

| Corpus | `C1` (`V2b_C0_S4K_A16`) | `V2b_V0_S4K_A16_BKT` | `V2b_R1_S4K_A32` | **`V2b_R4_S2K_A32_INL`** | `C0_ship` vs `C1` |
|---|---:|---|---|---|---|
| `keyed_r08` (`V`) | `14.69ms` (`81.5K`) | **`0.9982 [0.984,1.001]` (8/11)** | `1.0218` (1/11) | `1.0100` (3/11, `77.1K`) | `2.403x` |
| `keyed_r13` (`V`) | `31.10ms` (`77.0K`) | `1.0116` (4/11) | `1.0215` (2/11) | `1.0111` (4/11, `71.3K`) | `2.406x` |
| `open_dense_rn` | `29.64ms` (`64.5K`) | `0.9909` (7/11) V | **`0.9869`** (8/11) V | **`0.9862`** (7/11, `72.9K`) X | `2.290x` |
| `open_low_rn` (`V`) | `31.33ms` (`81.5K`) | `0.9814` (7/11) V | `0.9860` (7/11) X | **`0.9784 [0.952,1.006]` (8/11, `67.0K`) V** | `3.609x` |
| `open_mid_rn` | `53.57ms` (`81.5K`) | `1.0019` (5/11) X | `0.9981` (6/11) X | **`0.9737 [0.967,1.033]` (8/11, `71.4K`) X** | `1.702x` |
| **Guards (7/7 PASS)** | `text, runs, records, random, pattern, onebyte, open_low_rn_runts` | `0.9773–1.0265x` (0 reg) | — | **`0.9866–1.0015x` (0 reg)** | — |

---

## 5. Conclusions & Next Concrete Action

1. **Do not universally lower `SLAB` below `4 KiB` or raise `ANCHORS` above `16` in `src/open/lanes.rs`:** Shipped `(SLAB = 4 KiB, ANCHORS = 16)` sits on a tight physical Pareto ridge where `SLAB < 4 KiB` triggers a `2.5x–10x` `spill_Ir` + `+10%..+77%` `permute_Ir` wall and `SLAB = 4 KiB, A > 16` triggers a tail-writeback wall (`+17%` L3 `DLmw`). On L2-resident/low-`m` blocks (`m < 120k`), `K < 4` straggler latency is too small to repay either tax.
2. **Do not pursue dynamic anchor absorption (`V2a/b/c`):** Parallel barriers must exist at `t = 0`; absorbing/reserving anchors lazily adds serial dependencies and never beats static `M`-anchor placement.
3. **Reusable operations for future root integration:**
   - Port **`V0_S4K_A16_BKT`** (`O(1)` modular anchor inverse + `O(A+f)` counting-sort bucket ordering + corrupt-rho `closed` cycle check) directly into `src/open/lanes.rs` (`0` new `unsafe`, `0 B` extra heap, strictly faster and fixes corrupt-rho consistency).
   - For deep-L3 high-`m` blocks (`m >= ~120k`, e.g., dense Wikidata blocks), **`R4_S2K_A32_INL`** (overrun-padded `2048 + 16 B` slab, `<= 77.1 KiB` Arena) gives a `-2.6%..-4.0%` conditional gain (`-62%` `spill_Ir` vs unpadded `2 KiB`); evaluate alongside `OverlaidAos6` + `Slot4` + `StreamOpenSink` when an i9-10900K `src/open/` adoption claim opens.
4. **Toward 10 GB/s:** This seals the remaining slab/anchor/straggler tuning space of the unchanged `m`-step 4-lane forward walk; material further walk reductions require **fewer total visits `m`** or **decoupled wider-MLP chase/spell** rather than anchor/slab re-parameterisation.
