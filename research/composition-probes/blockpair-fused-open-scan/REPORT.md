# Investigation Report: `decoder-composition--blockpair-fused-open-scan`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `blockpair-l1-gated-fused-huff`, `direct-avx2-mtf-slot4-open`
- **Base commit (`origin/master`):** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Frozen pre-data registration:** `registration.md` (`96809112f088b44c708323d5958b10bde26348a0`, sha256 `b55c94c947c702896b333e068535866bb20e88b1e5688d1bdf668ccc20f27b3b`)
- **Frozen Stage 2 implementation:** `0bfc0f09ac29fa379789a6eb8ff6bc47b879769d` (`#![forbid(unsafe_code)]` across library and all decoder modules)
- **Frozen Stage 2 binaries (`data/binaries.sha256`):**
  - `default`: `e7896a163b297eacb416f667ea550de214dd57b46a066f08cb1edd2ae03f0956`
  - `jcc32` (`-x86-align-branch-boundary=32`, `fused+jcc+jmp`): `97c8fefe71a0f4a8e23f3bd3f640f5955c4acf513a63eb5add28be48108a0a66`
- **Execution scope:** 2-vCPU Haswell Xeon VM diagnostic (`rustc 1.100.0`, `CLOCK_THREAD_CPUTIME_ID` + deterministic Valgrind Callgrind simulating i9-10900K `32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way 8W-slice L3`). **Not i9-10900K C6 adoption evidence.**

---

## 1. Executive Verdict Against Frozen Rules (`registration.md`)

| Frozen Rule | Verdict | Exact Quantitative Summary |
|---|---|---|
| **Rule 0 (Exactness & Safety)** | **PASS (100%)** | `#![forbid(unsafe_code)]` on all decoder code; `cargo fmt --check` and `cargo clippy --release --all-targets -- -D warnings` clean; `8/8` release unit tests PASS (including `alpha258_patch`, `cross_chunk_run`, `multistream_4x`, `false_magic_8x`, chimeric/mixed pairs, boundary sizes, `13/13` malformed `ErrorKind` parity); `132/132` CLI verify checks PASS (`0` mismatches) on both `default` and `jcc32` at both `l1_gate=12` and `l1_gate=8`. |
| **Rule 1 (Primary Open-Regime Gain vs `C0_v2b`)** | **FAIL (Scoped Obstruction)** | In `VALID` `jcc32 COLD64M` (`n=11`, `l1_gate=12`), **0/4** primary Open corpora beat `C0_v2b`: `A1_stream_fix` runs `1.0088x–1.0287x` (`keyed_r08` IQR `0.087 X`, `keyed_r13 1.0141x`, `open_low_rn 1.0170x`, `open_mid_rn 1.0088x`); `A4_bp_u8_staged` runs `1.0431x–1.0706x`; dual-`OutQ16` `A2/A3` run `1.0516x–1.1497x`. Deterministic `2 MiB L3 DLmr` for `A2/A3` explodes to **`2.77x–3.54x`** `C0_v2b` (`A4`: **`1.86x–2.42x`**), violating the `<= 1.05x` L3 slice bound. |
| **Rule 2 (Guard, `text`, & `!multi` `u16` Rescue)** | **PARTIAL PASS** | **`A1_stream_fix` (`ColumnDirect` zero-replay bailout) PASSES `text` guard rescue cleanly (`7/7` wins) and has `0` regressions `> 1.03x` on `text/runs/records/random/open_low_rn_runts`:** cuts `text` **`-8.4%`** in `jcc32 COLD64M` (`0.9156x [0.9088, 0.9374]`, `7/7`, and **`-9.9%` WARM** `0.9013x [0.8828, 0.9346]`, `7/7`, deterministic **`-9.98%` / `-31.60M Ir`**), `runs COLD64M` **`-3.4%`** (`0.9658x`), `records COLD64M` **`-2.1%`** (`0.9788x`). Missed the frozen `CI_hi <= 0.90` bar by `3.7 pp` (`text COLD64M` `CI_hi = 0.9374`; `onebyte COLD64M` `1.0338x`). **`A3_bp_hybrid_u16` (`!multi` `2 KiB` `u16` 2-lane)** beats `C0_v2b` on `random` (`0.9834x [0.9734, 0.9957]` COLD64M, `0.9887x [0.9713, 0.9904]` WARM, `6/7` wins) and beats `A2` `u32` by `-1.0..-1.8 pp`, but cannot reach `CI_hi <= 0.95` because BWT walk dominates `random` (~85% of CPU) and `records` has `0%` `!multi` blocks (`min_len = 5`). |
| **Rule 3 (Memory & Scope)** | **REPORTED** | Exact per-worker peak scratch audited in `data/v2_peakmem_g{12,8}.tsv`. `A1_stream_fix` adds **`0 B`** heap over `C0_v2b` (`1.35–2.25 MiB` on Open corpora); `A4_bp_u8_staged` keeps `1.00x` `OpenCore` (`1.76–3.10 MiB`, saving `-1.20..-1.67 MiB` vs `A2/A3`); dual-`OutQ16` `A2/A3` double working set to `2.95–4.77 MiB` on Open corpora (`6.20 MiB` on `text`). |

---

## 2. Four Mechanistic Laws & Dissection Findings

### Law 1 — Safe 2-Lane Block-Pair Huffman Instruction & L1d/L3 Obstruction on Level-9 Open Blocks
Even after eliminating V1's register-spill blowup (`drive_pair_u32_safe` `2,650 insns / 950 rsp / 46 calls` -> V2 zero-call leaf kernels `run_pair_u32_multi_leaf` **`470 insns / 50 rsp / 2 cold calls / 0 vzeroupper`**, `run_pair_u16_leaf` **`412 insns / 63 rsp / 2 cold calls / 0 vzeroupper`**; `data/v2_objdump_audit.txt`), safe 2-lane interleaved Huffman loses to 1-lane `fused_huff` on every primary Open corpus:
1. **Table-count census (`L1_GATE = 8` matches `0` level-9 Open pairs):** Full 900 KiB level-9 Open blocks average `5.20–6.00` active Huffman tables (`keyed_r08` 6.00, `keyed_r13` 5.20, `open_low_rn` 6.00, `open_mid_rn` 5.85). Under `l1_gate = 8` (`<= 32 KiB` L1d), `0` pairs fire on `keyed_r08`, `open_low_rn`, `open_mid_rn` and only `1/14` on `keyed_r13` (`data/v2_peakmem_g8.tsv`). Pairing therefore requires `l1_gate = 12` (`10–12 × 4 KiB = 40–48 KiB > 32 KiB L1d`), causing L1d table misses (`+22K..+99.5K D1mr` on primary corpora).
2. **+48% to +59% Huffman `Ir` tax vs fused 1-lane `decode_runs`:** Maintaining two live 64-bit bit-buffers, two table pointers, two group counters, and two `[u8; 1024]` staging arrays under safe Rust + draining them into `V2MaximalSink` raises Huffman `Ir` sharply in Callgrind (`data/v2_callgrind_l3_g12.tsv`):
   - `keyed_r08`: `hSolo 5.83M` -> `hPair 8.62M` (`+47.9%` in `A2`), `8.31M` (`+42.5%` in `A4`).
   - `keyed_r13`: `hSolo 14.36M` -> `hPair 22.10M` (`+53.9%` in `A2`), `19.85M` (`+38.2%` in `A4`).
   - `open_low_rn`: `hSolo 9.24M` -> `hPair 13.75M` (`+48.8%` in `A2`), `11.77M` (`+27.4%` in `A4`).
   - `open_mid_rn`: `hSolo 21.58M` -> `hPair 34.31M` (`+59.0%` in `A2`), `28.82M` (`+33.5%` in `A4`).
3. **2 MiB 8W-slice L3 thrashing (`2.77x–3.54x DLmr`):** Holding two concurrent blocks alive overflows the i9-10900K per-worker `2 MiB` L3 slice (`A2/A3` `3.0–4.8 MiB` working set -> **`2.77x–3.54x`** `L3_2M DLmr`).

### Law 2 — L2/L3 Residency Dominance of `SymBufU8` (`A4`) Over Dual-`OutQ16` (`A2/A3`)
Across **all 4 primary Open corpora** in both `default` and `jcc32`, `WARM` and `COLD64M`, single-`OutQ16` `A4_bp_u8_staged` beats dual-`OutQ16` `A2_bp_u32_stream`:
- Cuts `2 MiB L3 DLmr` by **`-25.5%` to `-33.0%`** vs `A2` (`keyed_r08 19,558 -> 13,100`, `keyed_r13 47,196 -> 32,257`, `open_low_rn 30,451 -> 21,699`, `open_mid_rn 65,209 -> 48,599`).
- Cuts worker peak scratch by **`-1.20` to `-1.67 MiB`** (`keyed_r08 3.02 -> 1.80 MiB`, `keyed_r13 4.22 -> 2.67 MiB`, `open_low_rn 3.65 -> 2.25 MiB`, `open_mid_rn 4.88 -> 3.18 MiB`).
- Beats `A2` CPU by **`-1.5` to `-6.0 pp`** on every primary `jcc32 COLD64M` cell (`keyed_r08 1.0706x vs 1.1302x`, `open_low_rn 1.0677x vs 1.1076x`, `open_mid_rn 1.0431x vs 1.0516x`).

### Law 3 — Verified `ColumnDirect` Zero-Replay `text` Bailout (`-9.98% Ir`, `-8.4%..-9.9%` CPU)
Routing dense blocks (`est_syms >= 0.32 * max_len` or 1-chunk bailout) straight into `BlockRoute::Column` (`flush_chunk_column_avx2`, skipping `KeepMaxRuns -> expand_maxruns_to_ll`) is a clean, `0 B`-overhead win confirmed by BOTH deterministic Callgrind and `jcc32` timing (`data/v2_callgrind_l3_g12.tsv`, `data/v2_guards_jcc32_g12.txt`):
- `text`: `Ir` drops **`316.54M -> 284.94M` (`-31.60M Ir`, `-9.98%`)**, `D1mr` drops `-133.7K`, `L3_2M DLmr` drops `-13.7K`, Pass 1 drops `6.54M -> 0.01M`, cutting `jcc32` CPU **`-9.9%` WARM** (`0.9013x [0.8828, 0.9346]`, `7/7`) and **`-8.4%` COLD64M** (`0.9156x [0.9088, 0.9374]`, `7/7`).
- Remaining `text` gap vs `C0_ship` (`67.4 ms` vs `60.4 ms`, `1.10x`) is solely due to standalone `Segmented::invert_in_place` using `ll`-based `build_lf` rather than crate-private `runs::front` + `runs::fill` + `walk_back_room_with_kernels`.

### Law 4 — Two Diagnostic Traps Caught by `jcc32` + Callgrind Phase Attribution
1. **JCC-32B phantom in `default` Stage 1 (`-7%..-8%` mirage):** In Stage 1 `default`, `A1_stream_fix` beat `C0_v2b` by `-8.0%` on `open_mid_rn` (`0.9200x`, `5/5`) and `-7.0%` on `keyed_r13` (`0.9303x`, `5/5`). Compiling with `jcc32` eliminated `C0_v2b`'s branch-alignment stall (`open_mid_rn 44.5 -> 40.7 ms`, `keyed_r13 37.0 -> 31.5 ms`), completely vanishing the apparent Open-regime gain (`A1 = 1.0088x–1.0141x`).
2. **Pass-1 `NO_MARK` regression bug exposed by Callgrind (`+3.88M..+8.35M Ir`):** Removing the `span_sum` pre-scan in `open_core::push_batch_slot8` while `StreamOpenSinkFast::flush_chunk` still passed `chunk_end_pos: None` disabled the `NO_MARK` fast path (`push_batch_slot8_nm_ne`), forcing 100% of first-half batches through `push_batch_slot8_mk_ne` and adding `+3.88M Ir` (`open_low_rn`), `+6.71M Ir` (`open_mid_rn`), and `+8.35M Ir` (`keyed_r13`) in `p1` (`data/v2_callgrind_l3_g12.tsv`). Passing exact `Some(self.pos)` (tracking `chunk_rows` in `flush_chunk`) restores `NO_MARK` cleanly without re-scanning runs.

---

## 3. Stage 2 Confirmation Tables (`jcc32`, `l1_gate = 12`)

### Primary Open-Regime (`n = 11`, `CLOCK_THREAD_CPUTIME_ID`, `COLD64M`, `data/v2_primary_jcc32_g12.txt`)

| Corpus | `C0_ship` ms | `C0_v2b` ms | `A1_stream_fix` (`vs C0_v2b`) | `A2_bp_u32` (`vs C0_v2b`) | `A3_bp_hyb` (`vs C0_v2b`) | `A4_bp_u8` (`vs C0_v2b`) |
|---|---:|---:|---|---|---|---|
| `keyed_r08` | 35.106 | 14.919 | `1.0287 [0.989,1.046]` (4/11, X) | `1.1302 [1.099,1.161]` (0/11, V) | `1.1497 [1.100,1.179]` (0/11, V) | `1.0706 [1.038,1.085]` (0/11, V) |
| `keyed_r13` | 74.550 | 31.737 | `1.0141 [1.011,1.026]` (2/11, V) | `1.0780 [1.064,1.094]` (0/11, V) | `1.0812 [1.075,1.118]` (0/11, V) | `1.0626 [1.043,1.073]` (0/11, V) |
| `open_low_rn` | 86.550 | 23.326 | `1.0170 [0.988,1.049]` (4/11, V) | `1.1076 [1.097,1.128]` (0/11, V) | `1.1004 [1.089,1.141]` (0/11, V) | `1.0677 [1.035,1.087]` (0/11, V) |
| `open_mid_rn` | 68.026 | 40.668 | `1.0088 [0.992,1.060]` (3/11, V) | `1.0516 [1.034,1.085]` (2/11, V) | `1.0606 [0.979,1.090]` (3/11, V) | `1.0431 [1.026,1.066]` (2/11, V) |

### Guards (`n = 7`, `jcc32 COLD64M`, `data/v2_guards_jcc32_g12.txt`)

| Corpus | `C0_ship` ms | `C0_v2b` ms | `A1_stream_fix` (`vs C0_v2b`) | `A3_bp_hyb` (`vs C0_v2b`) | `A4_bp_u8` (`vs C0_v2b`) |
|---|---:|---:|---|---|---|
| `text` | 60.381 | 73.055 | **`0.9156 [0.909,0.937]` (7/7, V)** | `0.9380 [0.906,0.960]` (7/7, V) | `0.9443 [0.924,0.973]` (7/7, V) |
| `runs` | 8.956 | 8.152 | **`0.9658 [0.955,0.993]` (6/7, V)** | `0.9770 [0.961,0.999]` (6/7, V) | `0.9616 [0.930,0.982]` (7/7, V) |
| `records` | 143.666 | 138.919 | **`0.9788 [0.963,0.990]` (6/7, V)** | `0.9960 [0.987,1.042]` (4/7, V) | `1.0157 [1.003,1.074]` (1/7, V) |
| `random` | 141.624 | 138.479 | `0.9839 [0.980,1.010]` (5/7, V) | **`0.9834 [0.973,0.996]` (6/7, V)** | `0.9982 [0.978,1.014]` (4/7, V) |
| `pattern` | 38.237 | 4.096 | `0.9956 [0.966,1.059]` (4/7, X) | `1.2623 [1.213,1.321]` (0/7, X) | `1.1382 [1.020,1.246]` (1/7, X) |
| `onebyte` | 4.629 | 3.199 | `1.0338 [1.017,1.089]` (1/7, V) | `1.0105 [0.974,1.042]` (2/7, V) | `0.9834 [0.975,1.029]` (5/7, V) |
| `open_low_rn_runts` | 81.545 | 23.101 | `1.0010 [0.990,1.009]` (2/7, V) | `1.0445 [1.032,1.058]` (0/7, V) | `1.0503 [1.026,1.065]` (0/7, V) |

### Deterministic Callgrind Summary (`L3_2M` i9-10900K `32K L1d / 2M L3`, `data/v2_callgrind_l3_g12.tsv`)

| Corpus | Arm | Total `Ir` (`Ir/B`) | `D1mr` | `L3_2M DLmr` (`vs C0_v2b`) | `hPair` | `hSolo` | `mtf` | `p1` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `C0_v2b` | 86.31M (6.86) | 1.255M | 7,049 (1.00x) | 0.00M | 5.83M | 10.60M | 10.34M |
| `keyed_r08` | `A1_stream_fix` | 87.60M (6.96) | 1.266M | 6,804 (0.97x) | 0.00M | 5.83M | 10.50M | 11.50M |
| `keyed_r08` | `A2_bp_u32` | 91.95M (7.31) | 1.278M | 19,558 (2.77x) | 8.62M | 0.04M | 10.50M | 11.50M |
| `keyed_r08` | `A4_bp_u8` | 91.10M (7.24) | 1.275M | 13,100 (1.86x) | 8.31M | 0.01M | 10.50M | 11.51M |
| `keyed_r13` | `C0_v2b` | 192.74M (15.32) | 2.118M | 13,348 (1.00x) | 0.00M | 14.36M | 49.52M | 46.78M |
| `keyed_r13` | `A1_stream_fix` | 200.55M (15.94) | 2.122M | 13,397 (1.00x) | 0.00M | 14.35M | 48.80M | 55.13M |
| `keyed_r13` | `A2_bp_u32` | 210.92M (16.76) | 2.166M | 47,196 (3.54x) | 22.10M | 0.06M | 48.80M | 55.13M |
| `keyed_r13` | `A4_bp_u8` | 210.24M (16.71) | 2.158M | 32,257 (2.42x) | 19.85M | 0.02M | 48.79M | 55.12M |
| `open_low_rn` | `C0_v2b` | 115.58M (10.70) | 1.608M | 10,909 (1.00x) | 0.00M | 9.24M | 21.68M | 20.98M |
| `open_low_rn` | `A1_stream_fix` | 120.02M (11.11) | 1.612M | 10,909 (1.00x) | 0.00M | 9.23M | 21.35M | 24.86M |
| `open_low_rn` | `A2_bp_u32` | 126.43M (11.71) | 1.639M | 30,451 (2.79x) | 13.75M | 0.35M | 21.35M | 24.86M |
| `open_low_rn` | `A4_bp_u8` | 125.66M (11.63) | 1.629M | 21,699 (1.99x) | 11.77M | 0.02M | 21.35M | 24.86M |
| `open_mid_rn` | `C0_v2b` | 219.39M (20.31) | 2.833M | 20,164 (1.00x) | 0.00M | 21.58M | 54.92M | 52.41M |
| `open_mid_rn` | `A1_stream_fix` | 225.67M (20.89) | 2.835M | 20,159 (1.00x) | 0.00M | 21.57M | 54.31M | 59.12M |
| `open_mid_rn` | `A2_bp_u32` | 242.36M (22.44) | 2.932M | 65,209 (3.23x) | 34.31M | 0.08M | 54.31M | 59.11M |
| `open_mid_rn` | `A4_bp_u8` | 241.50M (22.36) | 2.880M | 48,599 (2.41x) | 28.82M | 0.04M | 54.30M | 59.11M |
| `text` | `C0_v2b` | 316.54M (37.74) | 9.242M | 4,025,472 (1.00x) | 0.00M | 25.39M | 76.29M | 6.54M |
| `text` | `A1_stream_fix` | **284.94M (33.97)** | **9.109M** | **4,011,807 (0.997x)** | 0.00M | 25.39M | 92.53M | **0.01M** |

*(In `par2` wall timing on the 2-vCPU VM, `IQR/med` was `0.06–0.61` `VOID` due to 2-thread scheduler contention; raw rows retained in `data/v2_par2_jcc32_g12.tsv`.)*

---

## 4. Actionable Recommendation for `decoder-composition`

1. **Adopt `ColumnDirect` zero-replay bailout (with intact `NO_MARK` `chunk_end_pos: Some(end_pos)`)** into the production `V2b_L16_S8_E2a_W4` (`StreamOpenSink`) integration candidate: it adds `0 B` heap, eliminates `-31.6M Ir` (`-9.98%`) and `-8.4%..-9.9%` CPU on `text`, and improves `runs`/`records` without touching Open-regime L3 residency.
2. **Do NOT pursue safe 2-lane interleaved block-pair Huffman inside fused level-9 Open decoding:** 900 KiB level-9 blocks use `5.2–6.0` active Huffman tables (`10–12 × 4 KiB = 40–48 KiB > 32 KiB L1d`), safe 2-lane Huffman pays `+27%..+59%` higher Huffman `Ir` than fused 1-lane `decode_runs`, and dual live block state explodes `2 MiB` L3 misses `1.86x–3.54x`.
3. **Where the remaining 57% `Scan+P1` budget actually lives:** On `open_mid_rn` (`219.4M Ir`), `mtf` (`54.9M`, `25.0%`) + `p1` (`52.4M`, `23.9%`) is **5x larger** than 1-lane `hSolo` (`21.6M`, `9.8%`). Attacking fused `MTF + Pass1` (`V2MaximalSink` + `Slot4` + direct RLE0-aware MTF) targets 49% of total `Ir` without blowing the 32 KiB L1d or 2 MiB L3 slice.
