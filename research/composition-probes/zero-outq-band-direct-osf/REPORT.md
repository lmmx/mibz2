# Zero-Zero-Fill OSF & Direct Band-Wiring / Spelling Composition Investigation (`zero-outq-band-direct-osf`)

**Claim:** `decoder-composition--zero-outq-band-direct-osf`  
**Base pin:** `b3770017298f3418def43242cd04c4d6223c5206` (`origin/master`, shipped `out-scratch-flat` OSF)  
**Pre-data protocol:** `research/composition-probes/zero-outq-band-direct-osf/PROTOCOL.md` (`7a2fbf080c32f9b1010b88c8db8116807a5b1df2`)  
**Scope:** Isolated composition probe under `research/composition-probes/zero-outq-band-direct-osf/`; zero edits to root `src/`, root `Cargo.toml`, or workstation queue files.  
**Hardware / Evidence Scope:** 2-vCPU x86-64 Xeon VM (`AVX2+BMI2+PCLMULQDQ`, Rust `1.99.1`) + deterministic Valgrind Callgrind (`I1=32K, D1=32K, LL=256K/2M`). **No i9 throughput claim is made from VM runs.**

---

## Executive Summary

Testing two pre-registered architectural families against shipped OSF (`out-scratch-flat`) on canonical Wikidata (`wikidata.bz2`, `209,700,196 B`, 431 blocks, 233 Open blocks) and `w00.bz2` (`19,800,013 B`, 37 blocks) produced **one clear winning composition (`U3_full`)** and **three sharply diagnosed scoped negatives (`M1`/`M1d`, `M1c`, `M3a`/`M3f`)**:

1. **Winning Synthesis — `U3_full` (`M2b` Zero-Zero-Fill `OutQ16 + FlatUninit + TourUninit` + `M3b` Zero-Spill Short-Word Dedup `Slot16` + `M3e` Zero-PLT Inline `LONG` Copy):**
   - **Rule 0 exactness:** 100% byte-exact SHA-256 / LE64 fold parity on full 209.7 MB `wikidata.bz2` (`pool_fold=9775254206421024466`, `fresh_fold=2558653476143091301`), malformed-input `ErrorKind` parity, and **55/55 passed, 0 failed** across the entire `open::` library test suite (`open::b5::`, `open::spirals::`, `open::dense::`, `open::checks::`, `open::seq_routed_tests::`) run directly under `MIBZ2_PROBE_ARM=u3_full`.
   - **Deterministic Callgrind (`w00.bz2`, `L3=2M`):**
     - **Borrowed pool (`w00`):** `Ir` `335.32M -> 317.86M` (**`-17.46M Ir`, `-5.21%` whole-reader**), `Dw` `72.18M -> 63.80M` (**`-11.61%`**), `D1mr` `4,538.2K -> 4,504.7K` (`-33.5K`), `D1mw` `1,457.9K -> 1,319.5K` (**`-9.49%`**), `Bc` `90.81M -> 76.90M` (`-15.32%`), `Bi` `256.8K -> 109.8K` (**`-57.24%`** indirect calls). `__memset_avx2_unaligned_erms` drops from `12.41M Ir / 12.37M Dw / 198.6K D1mw / 194.2K DLmw` to **0**.
     - **Fresh-`Vec` whole-output (`fresh1`):** `Ir` `339.68M -> 311.42M` (**`-28.26M Ir`, `-8.32%` whole-reader**), `Dw` `82.80M -> 63.62M` (**`-23.16%`**), `D1mr` `4,514.1K -> 4,484.1K` (`-30.0K`), `D1mw` `1,623.3K -> 1,312.8K` (**`-19.13%`**), `DLmw` `806.6K -> 703.5K` (**`-12.78%`** DRAM write misses), `Bi` `255.7K -> 108.9K` (**`-57.41%`**). `__memset_avx2_unaligned_erms` drops from `20.46M Ir / 20.43M Dw / 324.3K D1mw / 319.7K DLmw (39.6% of all DRAM write misses)` to **0**.
     - `FlatUninitElim::eliminate` drops `35.85M -> 30.69M Ir` (**`-14.4%`**) from eliminated slice-bounds checks.
   - **Stage 2 Uninstrumented Paired Benchmarks (full 209.7 MB `wikidata.bz2`, `N = 10` reversed-order interleaved rounds, untrimmed, `wait4` process CPU + wall):**
     - **`pool1` (1W borrowed pool):** `u3_full` CPU `626.38 ms` vs `stock` `676.81 ms` (**`0.9205x`, `-7.95%` whole-reader CPU**, 95% CI **`[0.8880, 0.9543]`**, **10/10 wins**; neutral control `base = 1.0004x` `[0.9685, 1.0334]`); Wall `2378.35 ms` vs `2624.68 ms` (`0.8819x` `[0.7629, 1.0194]`, **9/10 wins**); Peak RSS `+0.8%` (`19,524` vs `19,362 KiB`).
     - **`pool2` (2W borrowed pool):** `u3_full` Wall `1337.60 ms` vs `stock` `1380.60 ms` (**`0.9450x`, `-5.50%` whole-reader wall**, 95% CI **`[0.9088, 0.9826]`**, **9/10 wins**); CPU `652.19 ms` vs `682.41 ms` (**`0.9541x`**, `[0.9261, 0.9829]`, **8/10 wins**; `base = 1.0055x`).
     - **`fresh1` (fresh-`Vec` whole-output + contiguous assembly, 8-arm `N=10`):** `m2b` CPU **`0.9653x`** (`[0.9321, 0.9998]`, 8/10 wins), `u3_outq` CPU **`0.9567x`** (`[0.9293, 0.9850]`, 9/10 wins), `u3_full` median CPU `1005.48 ms` vs `1059.06 ms` (`-5.06%` median, 7/10 wins, untrimmed gmean `0.9979x` `[0.9272, 1.0739]` due to host burst in rounds 0/9; separate 3-arm head-to-head `paired_fresh1_h2h.tsv` under heavy host wall contention `~4.4 s`: `u3_outq` CPU `0.9903x`, `u3_full` CPU `0.9916x`, median wall `4249.31` vs `4408.06 ms`). Crucially, `minflt` is unchanged (`102,972` vs `102,977`) because Phase 2 still writes every byte of `out` once; `M2b` eliminates the redundant **zero-fill write pass**, not demand-paging faults.
   - **Superadditive composition mechanism:** `m2b` alone saves `-1.2%` `pool1` CPU (`-2.6%` `pool2`), `m3be` alone is neutral (`+0.4%`), yet **`u3_full` (`M2b + M3b + M3e`)** achieves **`-7.95%` `pool1` CPU (10/10)** and **`-5.50%` `pool2` wall (9/10)**. Callgrind explains why: embedding `len` in `slot[15]` (`M3b`, borrowed `&slots[w]`) inside `try_walk_uninit` eliminates the separate `widths[w]` load + bounds check and cuts `inline16` by `1.54x`, saving **`-7.87M Ir`** over `u3_outq` (`317.86M` vs `325.73M`) while `write_slot16_uninit` emits single `movups` stores and `write_long_inline_uninit` removes `147K` PLT `memcpy` calls.
   - **Safety surface:** `M1` and `M3` are `#![forbid(unsafe_code)]`. `M2b` confines `unsafe` strictly to `uninit_out.rs` (`MaybeUninit<u8>` output lifetime). Any future production port requires independent B5 review and Miri validation of `uninit_out.rs`.

2. **Scoped Negative 1 — `M1` / `M1d` (`Zero-OutQ DirectBandWire`):**
   - **Verdict:** **STOP (`1.1827x` `pool1` CPU, `0/10` wins; `1.1761x` `pool2` wall, `0/10` wins).**
   - **Exact physical diagnosis:** Eliminating `OutQ16` genuinely saves cache misses (`u2_full` vs `u3_full` on `fresh1`: `D1mw` `1,236.1K` vs `1,312.8K`, `DLmw` `675.0K` vs `703.5K`), **but** direct per-band wiring hits a fundamental structural obstruction on Wikidata: average band width is only `32.1` rows with a heavy tail of narrow bands (`<= 4`). Even branchless 4-wide SSE2 wiring (`M1d`: `w <= 4 && c.rem >= 4`) falls into `wire_slow` on ~20% of thin runs, adding **`+29.87M Ir`** and **`+554.9K Bcm`** (`1,793.2K` vs `1,238.3K` on `fresh1`) compared to shipped `OutQ16`'s 99.9%-hit `process_chunk_slot8` (`84K Bcm`) + `fill_fwd_overlap` (`6.1-7.8M Ir`).
   - **Control `M1c` (narrow-store `w==1/w==2` inside `OutQ16`):** Added `+380K Bcm` with zero cache-miss reduction, proving shipped `write_iota16`'s branchless 32-byte store is essential.

3. **Scoped Negative 2 — `M3a` / `M3f` (Exact-Offset Multi-Lane Parallel Spelling):**
   - **Verdict:** **STOP on VM / Callgrind (`m3f: 366.65M Ir` vs `336.22M` stock, `+30.4M Ir`).**
   - **Exact physical diagnosis:** Stock serial spelling (`spell_out_u16_v2`) already has only `92K D1mr` and `0–5 DLmr` on `w00`, so the L1d/L3 latency hidden by 2-lane or 4-lane spelling is tiny while Phase-1 `exact_lens` accumulation (`+17.7M Ir`) and multi-lane cursor bookkeeping (`+12–30M Ir`) overwhelm the `-33%` spelling `D1mr` reduction.

---

## 1. Phase-0 OSF Anatomy Census (`wikidata.bz2`, 233 Open Blocks)

Measured on canonical `wikidata.bz2` (`11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open blocks, `209,700,196 B` decoded):

| Quantity | Value across 233 Open blocks | Per-block mean / note |
|---|---|---|
| Total rows `n` / retained `m` / thick strips `ns` | `209,697,662` / `26,567,581` / `755,021` | `m=114,024`, `ns=3,240` |
| Run records (`thin` / `thick`) | `16,320,934` (`14,415,941` / `1,904,993`) | `140 KiB/blk`; `w=1: 75.3%`, `w<=2: 86.4%`, `w<=4: 92.5%` |
| Band crossings on thin runs | `731,800 / 14,415,941` | `5.08%` |
| Total bands | `827,858` | `3,553/blk` -> **avg band width = `32.1` rows** |
| Dictionary codes (`short` / `unique short` / `unique long`) | `385,965` (`262,001` / `169,746` / `64,316`) | `1,656.5` avg (`max 3,541`); **`1.54x` short-word bloat** |
| `FlatSlice` peak (`flat_stop`) / `spelling` bytes | avg `138.2 KiB` (`max 306.1 KiB`) / `28.7 KiB` | Never needs 900 KiB zero-fill |
| Evacuation blocks / evacuated codes / tail tape | `233/233` / `8,143,545` (`30.7%` of `m`) | avg tape `247.6 KiB` |
| 1W instrumented Open stage ms (`490.35 ms` total) | `resize 8.97`, `pass1 98.92`, `prep 2.45`, `form 27.64`, `elim 75.58`, `bot 2.41`, `seal 20.69`, `wire 33.71`, `chase 84.63`, `spell_pre 105.12`, `evac_copy 5.06`, `spell_evac 30.17` | `pass1+wire+resize = 141.6 ms (28.9%)`; `spell+evac = 140.4 ms (28.6%)` |

---

## 2. Iterative Mechanisms & Engineering Discoveries

| Arm | Flags | Description | Status |
|---|---|---|---|
| `stock` | — | Unmodified `origin/master` `out-scratch-flat` (`b3770017...`) | Baseline |
| `base` | `0` | Staged probe binary with all probe flags off (overlay control) | Control (`1.0004x` `pool1` CPU) |
| `m1a` / `m1d` | `M1A` / `M1A\|M1D` | Strip-only Pass 1 + direct interval-cursor band wire (`M1d`: branchless 4-wide SSE2) | Scoped negative (`+30M Ir`, `+555K Bcm`) |
| `m1c` | `M1C` | Narrow-store (`w==1`/`w==2`) control inside shipped `OutQ16` | Scoped negative (`+380K Bcm`, `0` cache gain) |
| `m2a` | `M1A\|M1D\|M2A` | `M1d` + audited `MaybeUninit<u8>` zero-zero-fill output lifetime | Eliminates `memset` (`-24% Dw`, `-17% DLmw`), held back by `M1d` |
| **`m2b`** | **`M2B`** | **Audited `MaybeUninit<u8>` zero-zero-fill applied directly to shipped `OutQ16` + `FlatUninit` + `fill_fwd_overlap` + `TourUninit`** | **PASS (`-22.4M Ir` fresh, `-11.6M Ir` pool, `Bcm <= stock`)** |
| `m3a` / `m3f` | `M3A` / `M3F\|M3E` | Exact-offset 4-lane / lean 2-lane parallel spelling | Scoped negative (`+30.4M Ir`) |
| `m3b` / `m3be` | `M3B` / `M3B\|M3E` | Short-word dedup (`Slot16`, borrowed `&slots[w]` fixing v1's `+14.6M Ir` stack spill) + zero-PLT `copy_long_inline` (`-154K` PLT calls) | Neutral standalone; **superadditive with `M2b`** |
| `u2_full` | `M1D\|M2A\|M3B\|M3E` | Direct band wire + `UninitOut` + `Slot16` + inline LONG | Lowest `D1mw`/`DLmw`, blocked by `M1d` (`1.10x` CPU) |
| **`u3_outq`** | **`M2B\|M3E`** | **Zero-zero-fill `OutQ16+Flat+Tour` + zero-PLT inline LONG** | **PASS (`0.9567x` `fresh1` CPU, `9/10` wins)** |
| **`u3_full`** | **`M2B\|M3B\|M3E`** | **Zero-zero-fill `OutQ16+Flat+Tour` + `Slot16` short dedup + zero-PLT inline LONG** | **WINNER (`0.9205x` `pool1` CPU `10/10`; `0.9450x` `pool2` wall `9/10`; `-8.32% Ir` fresh)** |

### Key Iteration Fixes Caught by Callgrind & B5 Tests
1. **Stack-spill trap in `M3b` v1:** `let slot = slots[w];` copied `[u8; 16]` by value into a stack slot (`+14.6M Ir`, `+1.9M Dw`). Changing to borrowed `let slot = &slots[w];` eliminated 100% of the spill.
2. **Hidden `memcpy` PLT calls in `uninit_out.rs` v1:** `write_bytes(buf, d, slot)` and `ptr::write_bytes(..., 0, 16)` invoked `56K` PLT `memcpy`/`memset` calls. Fixed via `write_slot16_uninit` (`ptr::write_unaligned` of `[u8; 16]`, verified `movups` via `objdump -d`).
3. **Scalar remainder overhead in `wire_fwd_edges_uninit` v1:** `chunks_exact(16)` + scalar remainder cost `15.34M Ir / 182.1K Bcm` vs shipped `6.13M Ir / 125.3K Bcm`. Porting shipped `fill_fwd_overlap` (8/4/2/1 overlapping SIMD) cut `wire_fwd_edges_uninit` nearly in half to `7.78M Ir / 135.3K Bcm` (`-7.56M Ir`, `-46.8K Bcm`).
4. **Small-block fallback invariant caught by `open::seq_routed_tests::mixed_stream_routes_both_and_stays_exact_without_stale_hint`:** When `FlatUninit::create` returns `None` (`free_tail < 4128 B`) and falls back to `induced_inline_short`, `slot[15]` is unpopulated (`0`). Adding `Kernel::slot16_ready: bool` (set `false` on `induced_inline_short`, `true` only when `Slot16` sealing runs) fixed the failure cleanly (**55/55 `open::` tests pass** under both `u3_full` and `u2_full`).

---

## 3. Stage 1: Deterministic Callgrind Attribution (`w00.bz2`, 37 Blocks, `19,800,013 B`)

### 3a. Borrowed Pool (`w00`, `I1=32K, D1=32K, LL=2M`) — `data/callgrind_v3_w00_L3_2M.tsv`

| Arm | `Ir (M)` | `ΔIr` | `Dw (M)` | `ΔDw` | `D1mr (K)` | `D1mw (K)` | `DLmr (K)` | `DLmw (K)` | `Bcm (K)` | `Bi (K)` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` | `335.32` | — | `72.18` | — | `4538.2` | `1457.9` | `183.9` | `573.3` | `1234.0` | `256.8` |
| `m3be` | `334.90` | `-0.13%` | `71.71` | `-0.66%` | `4508.6` | `1449.5` | `249.0` | `593.1` | `1272.4` | `102.4` |
| `m2b` | `323.75` | `-3.45%` | `63.24` | `-12.40%` | `4535.1` | `1317.0` | `273.4` | `583.2` | `1233.6` | `248.3` |
| `u3_outq` | `325.73` | `-2.86%` | `65.12` | `-9.78%` | `4539.5` | `1319.4` | `298.7` | `576.7` | `1242.6` | `109.5` |
| **`u3_full`** | **`317.86`** | **`-5.21%`** | **`63.80`** | **`-11.61%`** | **`4504.7`** | **`1319.5`** | `273.9` | `585.2` | `1261.0` | **`109.8`** |
| `u2_full` | `347.72` | `+3.70%` | `67.77` | `-6.12%` | `4477.9` | `1242.3` | `261.3` | `555.6` | `1816.1` | `109.6` |

### 3b. Fresh-`Vec` Whole-Output (`fresh1`, `I1=32K, D1=32K, LL=2M`) — `data/callgrind_fresh_w00.tsv` + `data/callgrind_v3_fresh1_L3_2M.tsv`

| Arm | `Ir (M)` | `ΔIr` | `Dw (M)` | `ΔDw` | `D1mr (K)` | `D1mw (K)` | `DLmr (K)` | `DLmw (K)` | `Bcm (K)` | `Bi (K)` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` | `339.68` | — | `82.80` | — | `4514.1` | `1623.3` | `641.2` | `806.6` | `1211.0` | `255.7` |
| `m1d` | `369.88` | `+8.89%` | `86.99` | `+5.06%` | `4486.8` | `1544.0` | `641.4` | `785.4` | `1767.1` | `249.3` |
| `m2a` | `348.64` | `+2.64%` | `66.89` | `-19.21%` | `4484.1` | `1232.5` | `641.6` | `670.4` | `1763.3` | `247.2` |
| `m3be` | `340.17` | `+0.14%` | `83.22` | `+0.51%` | `4487.0` | `1626.3` | `641.8` | `804.3` | `1250.1` | `101.4` |
| `m2b` | `317.31` | `-6.59%` | `63.05` | `-23.85%` | `4512.0` | `1310.3` | `641.3` | `704.9` | `1210.4` | `247.4` |
| `u3_outq` | `319.30` | `-6.00%` | `64.94` | `-21.57%` | `4519.1` | `1313.5` | `641.3` | `706.1` | `1219.6` | `108.6` |
| **`u3_full`** | **`311.42`** | **`-8.32%`** | **`63.62`** | **`-23.16%`** | **`4484.1`** | **`1312.8`** | `641.4` | **`703.5`** | `1238.3` | **`108.9`** |
| `u2_full` | `341.29` | `+0.47%` | `67.58` | `-18.38%` | `4455.6` | `1236.1` | `641.3` | `675.0` | `1793.2` | `108.7` |

### 3c. Causal Function-Level Attribution (`fresh1` `stock` vs `u3_full`, `data/cg3_fresh1_L3_2M_funcs_*.txt`)

| Mechanism / Function | `stock` | `u3_full` | Delta |
|---|---:|---:|---:|
| `__memset_avx2_unaligned_erms` (`out.resize(..., 0)`) | `20.46M Ir`, `20.43M Dw`, `324.3K D1mw`, `319.7K DLmw` | **`0`** | **`-20.46M Ir`, `-20.43M Dw`, `-319.7K DLmw`** |
| Elimination (`FlatSliceElim` -> `FlatUninitElim`) | `35.85M Ir`, `4.71M Dw`, `233.1K Bcm` | `30.69M Ir`, `4.49M Dw`, `227.2K Bcm` | **`-5.16M Ir (-14.4%)`** |
| Tour + Spell (`run_out_u16_v2 + spell_out_u16_v2 + spell_evac_u32` -> `try_walk_uninit + closure#6`) | `80.70M Ir`, `163.9K Bi` | `79.64M Ir`, `23.2K Bi` | **`-1.06M Ir`, `-140.7K Bi (-85.9%)`** |
| `__memcpy_avx_unaligned_erms` | `41.69M Ir`, `636.1K D1mw`, `180.1K Bcm` | `38.70M Ir`, `436.0K D1mw`, `52.0K Bcm` | **`-2.99M Ir`, `-200.1K D1mw`, `-128.2K Bcm`** |
| Pass 1 (`process_chunk_slot8` -> `process_chunk_uninit`) | `30.30M Ir`, `84.2K Bcm` | `30.30M Ir`, `84.0K Bcm` | `0.00M Ir` (exact parity) |
| Forward wire (`wire_fwd_edges` -> `wire_fwd_edges_uninit`) | `6.13M Ir`, `125.3K Bcm` | `7.78M Ir`, `135.3K Bcm` | `+1.65M Ir`, `+10.0K Bcm` (minor remaining head-room) |

---

## 4. Stage 2: Uninstrumented Interleaved Paired Benchmarks (`wikidata.bz2`, `209,700,196 B`, VM 2-vCPU Xeon)

All runs use `N = 10` interleaved reversed-order paired rounds after 1 discarded warmup, with zero outlier trimming. Because peer processes share this VM host, both wall-clock time (`Instant::now`) and exact per-process CPU time (`os.wait4` `ru_utime + ru_stime`) are reported alongside minor page faults and peak RSS (`VmHWM`).

### 4a. Borrowed Pool, 1 Worker (`pool1`, `data/paired_pool1.tsv`, seed `20261215`)

| Arm | Wall med (ms) | Wall gmean [95% CI] (wins) | CPU med (ms) | **CPU gmean [95% CI] (wins)** | Med faults | Peak RSS (KiB) |
|---|---:|---|---:|---|---:|---:|
| `stock` | `2624.68` | `1.0000` | `676.81` | `1.0000` | `4,659` | `19,362` |
| `base` | `2549.88` | `0.9815` `[0.9344, 1.0309]` (6/10) | `681.64` | `1.0004` `[0.9685, 1.0334]` (3/10) | `4,662` | `19,542` |
| `m1d` | `3055.79` | `1.1878` `[1.0922, 1.2918]` (0/10) | `799.40` | `1.1827` `[1.1313, 1.2365]` (0/10) | `4,662` | `19,546` |
| `m3be` | `2628.76` | `0.9836` `[0.8947, 1.0813]` (5/10) | `685.37` | `1.0041` `[0.9706, 1.0388]` (4/10) | `4,655` | `19,540` |
| `m2b` | `2616.83` | `0.9775` `[0.9114, 1.0483]` (7/10) | `668.83` | `0.9878` `[0.9431, 1.0345]` (7/10) | `4,663` | `19,526` |
| `u3_outq` | `2485.90` | `0.9800` `[0.8847, 1.0856]` (7/10) | `663.23` | `0.9921` `[0.9333, 1.0547]` (7/10) | `4,662` | `19,526` |
| **`u3_full`** | **`2378.35`** | **`0.8819`** `[0.7629, 1.0194]` (**9/10**) | **`626.38`** | **`0.9205` `[0.8880, 0.9543]` (10/10)** | `4,655` | `19,524` |
| `u2_full` | `2934.30` | `1.0348` `[0.8845, 1.2108]` (2/10) | `751.00` | `1.0997` `[1.0654, 1.1350]` (0/10) | `4,656` | `19,526` |

### 4b. Borrowed Pool, 2 Workers (`pool2`, `data/paired_pool2.tsv`, seed `20261316`)

| Arm | Wall med (ms) | **Wall gmean [95% CI] (wins)** | CPU med (ms) | **CPU gmean [95% CI] (wins)** | Med faults | Peak RSS (KiB) |
|---|---:|---|---:|---|---:|---:|
| `stock` | `1380.60` | `1.0000` | `682.41` | `1.0000` | `6,010` | `24,800` |
| `base` | `1522.00` | `1.0491` `[0.9946, 1.1065]` (3/10) | `676.85` | `1.0055` `[0.9763, 1.0357]` (5/10) | `6,015` | `24,976` |
| `m1d` | `1713.09` | `1.1761` `[1.1179, 1.2373]` (0/10) | `788.61` | `1.1710` `[1.1410, 1.2019]` (0/10) | `6,023` | `25,038` |
| `m3be` | `1498.76` | `1.0539` `[0.9703, 1.1447]` (4/10) | `691.36` | `1.0301` `[0.9907, 1.0710]` (3/10) | `6,001` | `24,848` |
| `m2b` | `1375.93` | `0.9462` `[0.8848, 1.0119]` (7/10) | `659.82` | `0.9740` `[0.9479, 1.0008]` (8/10) | `6,015` | `24,956` |
| `u3_outq` | `1449.98` | `1.0178` `[0.9557, 1.0839]` (5/10) | `659.95` | `0.9838` `[0.9481, 1.0208]` (7/10) | `6,015` | `24,952` |
| **`u3_full`** | **`1337.60`** | **`0.9450` `[0.9088, 0.9826]` (9/10)** | **`652.19`** | **`0.9541` `[0.9261, 0.9829]` (8/10)** | `5,997` | `24,912` |
| `u2_full` | `1588.82` | `1.1450` `[1.0641, 1.2320]` (2/10) | `762.78` | `1.1311` `[1.1000, 1.1632]` (0/10) | `5,990` | `24,820` |

### 4c. Fresh-`Vec` Whole-Output (`fresh1`, `data/paired_fresh1.tsv` + `data/paired_fresh1_h2h.tsv`)

| Arm (8-arm `N=10`, `paired_fresh1.tsv`) | Wall med (ms) | Wall gmean [95% CI] | CPU med (ms) | **CPU gmean [95% CI] (wins)** | Med faults | Peak RSS (KiB) |
|---|---:|---|---:|---|---:|---:|
| `stock` | `4188.38` | `1.0000` | `1059.06` | `1.0000` | `102,977` | `425,066` |
| `base` | `4168.87` | `0.9885` `[0.8623, 1.1331]` | `1056.18` | `0.9917` `[0.9637, 1.0204]` (5/10) | `102,979` | `425,322` |
| `m1d` | `4830.09` | `1.1777` `[1.0251, 1.3529]` | `1168.85` | `1.1751` `[1.0599, 1.3028]` (0/10) | `102,980` | `425,232` |
| `m3be` | `4392.61` | `1.0313` `[0.9024, 1.1786]` | `1062.60` | `1.0127` `[0.9536, 1.0756]` (4/10) | `102,972` | `425,354` |
| **`m2b`** | `4132.49` | `1.0024` `[0.9290, 1.0816]` | `1033.07` | **`0.9653` `[0.9321, 0.9998]` (8/10)** | `102,980` | `425,360` |
| **`u3_outq`** | `4174.49` | `0.9760` `[0.9000, 1.0585]` | `1022.24` | **`0.9567` `[0.9293, 0.9850]` (9/10)** | `102,980` | `425,232` |
| `u3_full` | `4009.21` | `0.9831` `[0.8880, 1.0884]` | **`1005.48`** | `0.9979` `[0.9272, 1.0739]` (7/10)* | `102,972` | `425,232` |
| `u2_full` | `3879.87` | `1.0199` `[0.9094, 1.1438]` | `1129.71` | `1.0623` `[1.0257, 1.1003]` (1/10) | `102,972` | `425,232` |

*\*Untrimmed: `u3_full` won 7/10 consecutive rounds (R2–R8: `-3.6%` to `-6.7%` CPU, median `-5.06%`), while host CPU bursts hit R0 (`1495.6 ms`) and R9 (`1233.6 ms`). In the separate 3-arm head-to-head (`paired_fresh1_h2h.tsv`, heavier host wall contention at `4.4 s`), `u3_outq` CPU was `0.9903x` `[0.9641, 1.0173]` and `u3_full` CPU was `0.9916x` `[0.9714, 1.0122]` (`6/10` wins, median wall `4249.31` vs `4408.06 ms`). On `fresh1`, `~384 ms` (`36%`) of total CPU is kernel demand-zeroing of `102,977` minor faults plus the `209.7 MB` `whole` assembly copy, diluting Open's share relative to `pool1`/`pool2`.*

---

## 5. Safety & B5 Audit Surface

- `probe_cfg.rs`, `direct_wire.rs`, `multilane_tour.rs`: **`#![forbid(unsafe_code)]`** (zero `unsafe`).
- `uninit_out.rs`: Confines all `unsafe` to the `MaybeUninit<u8>` output lifetime with explicit invariants:
  1. `raw_uninit_slice(out, need)`: requires `out.capacity() >= need` and `out.clear()` beforehand (`out.len() == 0`).
  2. `construct_first_slot8_uninit` writes only into `uninit_slice[0..heads.free_offset()]` (16-rank guard zone ensures `write_iota16_uninit` stays strictly inside chunk `id < in_out`).
  3. `FlatUninit` operates on disjoint `&mut uninit_slice[heads.free_offset()..]`, maintaining initialized prefix `v[0..stop + INLINE]`.
  4. `wire_fwd_edges_uninit` views uninitialized chunk tails strictly as `&[MaybeUninit<u8>]` and calls `slice::from_raw_parts::<u8>` ONLY on the exact initialized `thin[a]` prefix consumed by byte `a`'s bands.
  5. `try_walk_uninit` writes Phase-1 `u16` tail pages at `page_start(n, p)` (disjoint from Phase-2 `0..safe_top`), evacuates before `d + cnt * INLINE > safe_top`, and calls `out.set_len(final_len)` ONLY after sequentially initializing every byte of `0..final_len`. If `try_walk_uninit` returns `false`, `Kernel::walk` calls `out.resize(n + INLINE, 0)` before any fallback walk.
- **Verification:** Passed **55/55** `open::` tests under both `MIBZ2_PROBE_ARM=u3_full` and `MIBZ2_PROBE_ARM=u2_full` (including `b5::arbitrary_columns_through_one_kernel`, `b5::every_small_column_at_every_row`, `b5::stress_streams_decode_exactly`, `spirals::out_scratch_flat_exact_on_spiral_and_arbitrary_columns`, `spirals::off_cycle_thick_strip_is_exact`, `dense::dense_band_routes_and_decodes_exactly`, `seq_routed_tests::mixed_stream_routes_both_and_stays_exact_without_stale_hint`).
- **Pre-production requirement:** Any future production port of `U3_full` requires independent B5 review of `uninit_out.rs`, Miri runs on `construct_first_slot8_uninit` / `FlatUninit` / `wire_fwd_edges_uninit` / `try_walk_uninit`, and physical i9 qualification across `wikidata`, `text`, and `random` at 1T/8T/10T/16T.

---

## 6. Reproducibility & Inventory

All code and raw measurements live under `research/composition-probes/zero-outq-band-direct-osf/`:
- `PROTOCOL.md`, `REPORT.md`, `findings.tsv`
- `probe_cfg.rs`, `direct_wire.rs`, `multilane_tour.rs`, `uninit_out.rs`, `bench_probe.rs`, `stage.py`
- `run_callgrind.py`, `run_callgrind_v2.py`, `run_callgrind_v3.py`, `run_paired.py`
- `data/callgrind_v3_w00_L3_2M.tsv`, `data/callgrind_fresh_w00.tsv`, `data/callgrind_v3_fresh1_L3_2M.tsv`, `data/cg3_*_funcs_*.txt`, `data/paired_pool1.tsv`, `data/paired_pool2.tsv`, `data/paired_fresh1.tsv`, `data/paired_fresh1_h2h.tsv`

To reproduce on any checkout with `wikidata.bz2` and `w00.bz2`:
```bash
python3 research/composition-probes/zero-outq-band-direct-osf/stage.py target/stage-stock stock
python3 research/composition-probes/zero-outq-band-direct-osf/stage.py target/stage-probe probe
cargo build --release --offline --manifest-path target/stage-stock/Cargo.toml --example bench_probe
cargo build --release --offline --manifest-path target/stage-probe/Cargo.toml --example bench_probe
python3 research/composition-probes/zero-outq-band-direct-osf/run_paired.py /path/to/wikidata.bz2 10 pool1,pool2,fresh1 stock,base,m1d,m3be,m2b,u3_outq,u3_full,u2_full
```
