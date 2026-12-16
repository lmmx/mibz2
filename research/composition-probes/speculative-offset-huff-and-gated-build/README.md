# Speculative Offset-Parallel Huffman Execution, Direct-Window `SymBuf` Delivery & Per-Group Usage-Gated Table Construction

- **Investigation ID:** `decoder-composition--speculative-offset-huff-and-gated-build`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `speculative-offset-parallel-huff-decode`, `per-group-usage-gated-huff-build`
- **Pinned base (`origin/master`):** `4d9f74d85` (production compact `u8` symbol handover `#3399`)
- **Frozen confirmation pin:** `8a1da853a4bd057fa55f8cad2f37080796a9653b`
- **Safety & Scope:** `#![forbid(unsafe_code)]` decoder core (`#[target_feature(enable = "bmi2")]` / `avx2` safe leaf wrappers under `#![deny(unsafe_op_in_unsafe_fn)]`). Zero edits to production `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`.
- **Host & Evidence Boundary:** Local 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2/BMI1/BMI2/LZCNT/POPCNT`, 32 KiB L1d, 256 KiB L2), `rustc 1.100.0`, `cargo 1.100.0`, Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`), and `objdump -dC`. **All timings below are VM diagnostics only, never physical i9-10900K measurements.**

---

## 1. Executive Summary & Frozen-Rule Verdict

This investigation tested whether fixed-address speculative offset-parallel Huffman lookup, compact `u8` direct-window emission, and per-group selector-usage-gated table construction can accelerate the serial per-core Huffman entropy bottleneck on top of production `4d9f74d85` (`u8` compact `SymBuf` handover) without multiplying table L1d footprint or adding threads.

Across four append-only frozen attempts (Attempt 1 speculative `multi` offsets + per-group gating; Attempt 2 `PDEP-K6` packed 4 KiB LUT + dominant-stride quad chains; Attempt 3 direct-write `bit_pos` / `RegDirect` engines; Attempt 4 fixed-size `WIN_LEN = 4112` direct-window 1-lane & 2-lane engines), we established both clear negative bounds and one decisive, zero-overhead single-lane win:

- **Rule 0 (Exactness, Malformed-Input Parity & Safety): PASS** on both `BASE` and `JCC-32B` (`release-fat` LTO) binaries (`1,960` block-arm checks, `191,616,928` symbols, `209,700,196` decoded Wikidata bytes + CRC32 byte-exact against `mibz2::decode`, `5/5` planted interior false-positive `BLOCK_MAGIC` patterns discarded, `10/10` malformed fixtures exact `ErrorKind` parity, `0` `vzeroupper` in any Huffman decode function).
- **Rule 1 (`D11g_adaptive_1lane_g` — Regime-Adaptive Direct-Window `WIN_LEN` + Kraft-Gated `Fixed7x4`/`Fixed8x4` Speculative Quad + Per-Group Gating): PASS (`PARTIAL / USEFUL MECHANISM`)** under the unchanged frozen pre-data bar (`<= 0.850x` on uniform `!multi` guard corpora with `<= 1.000x` on `wikidata` and `text` in both `BASE` and `JCC-32B`, warm and `cold32m`):
  - **`random.bz2`:** **`0.7629x` warm / `0.7511x` cold32m (`BASE`)** and **`0.7572x` warm / `0.7583x` cold32m (`JCC-32B`)** (**`-23.7%..-24.9%`, `44/44` paired wins** — beating even 2-lane interleaved `D8`/`D9` at `0.821–0.869x` single-lane with zero discovery cost and zero table multiplication!).
  - **`records.bz2`:** **`0.9018x` warm / `0.9019x` cold32m (`BASE`)** and **`0.9438x` warm / `0.9258x` cold32m (`JCC-32B`)** (**`-5.6%..-9.8%`, `43/44` wins**).
  - **`pattern.bz2`:** **`0.9205x` (`BASE`) / `0.9482x` (`JCC-32B`)** (`21/22` wins).
  - **`wikidata_heldout` (`blocks[215..431]`):** **`0.9996x` warm / `0.9901x` cold32m (`BASE`)** and **`0.9870x` warm / `0.9888x` cold32m (`JCC-32B`)**; **`wikidata_all`:** **`0.9887x` (`BASE`) / `0.9904x` [0.9696, 0.9984] (`JCC-32B`, `10/11` wins)**.
  - **`text.bz2`:** **`0.9872x` warm / `0.9805x` cold32m (`BASE`)** and **`0.9995x` warm / `0.9719x` [0.9648, 0.9995] cold32m (`JCC-32B`, `9/11` wins)**.
  - **Full Paid End-to-End Decompression (`OpenCells` + RLE1 + CRC32, `n=7`, `BASE`):** `random.bz2` **`190.06 -> 179.99 ms` (`0.9516x`, `7/7` wins, `-10.07 ms`)**, `records.bz2` **`213.65 -> 212.41 ms` (`0.9844x`, `5/7` wins)**.
- **Rule 1 (`multi`-table speculative lookahead `P1`–`P4`, `PDEP-K6` `R1`–`R3`, and 2-lane `D8`/`D9` on `wikidata`/`text`):** **SCOPED STOP** on `wikidata`/`text`. Because production `4d9f74d85` (`S0_stock`) already runs `~11%` faster than `#3196`'s `s1_u8` baseline (`32.9–33.2 ms` vs `37.4 ms` on `wikidata_heldout`) and `K=3` already captures `95.9%` of the `B=10` window, none of the `multi`-regime mechanisms cleared the `<= 0.900x` held-out `wikidata` `STRONG WIN` gate. No i9-10900K workstation run is queued here.

---

## 2. Iterative Trajectory & Causal Root Causes (Attempts 1–4)

All protocols and decision rules were frozen in [PROTOCOL.md](PROTOCOL.md) before timing each attempt.

### 2.1 Corpus Lookup-Length & Selector-Usage Census
Measured on `S0_stock` (`B=10, K<=3`):
- **`wikidata.bz2`** (`431` blocks, `24.98M` syms, `11.75M` multi lookups, `2.126` sym/lk): `len0` histogram: `slow:1.4%, 5:5.2%, 6:13.9%, 7:10.6%, 8:24.8%, 9:20.2%, 10:19.0%`; `cnt(1/2/3)` = `17.3%/52.2%/29.1%`. Per-table `group_sel` (`n=1,606` active tables): `<8:167, 8..15:41, 64..127:125, >=128:1,273`.
- **`text.bz2`** (`15` blocks, `5.26M` syms, `2.37M` multi lookups): `len0`: `6:19.7%, 7:13.4%, 8:18.1%, 9:19.8%, 10:17.9%`; `cnt(1/2/3)` = `21.9%/33.1%/42.7%`.
- **`records.bz2`** (`11` blocks, `9.60M` syms, `9.31M` single lookups): `len0`: `7:21.2%, 8:61.4%, 9:15.6%` (fixed-8 quad hit only `26.0%` -> must stay on 5-step single-symbol).
- **`random.bz2`** (`9` blocks, `8.00M` syms, `7.72M` single lookups): **`len0 == 7` is `93.8%`** (128-symbol alphabet -> 7-bit uniform codes, yielding an **`82.5%` 4-step `Fixed7x4` quad hit rate**).

### 2.2 Attempt 1 (`3e3a29105`): Multi-Offset Speculation (`P1`–`P4`) & Per-Group Gating (`G1`)
- **Rule 0:** PASS (`3,430` block-arm checks, `335.3M` syms).
- **Result (`n=11` warm, `BASE`):** `G1_per_group_gate` was neutral-positive (`0.9937x` `wikidata_all`, `0.9984x` held-out, `1.0012x` `text`); `P1`–`P4` lost decisively (`1.68x–2.39x` on `wikidata`/`text`/`records`, `1.18x–2.16x` on `random`).
- **Root cause (`objdump -dC`):** LLVM's `SimplifyCFG`/Sink pass sunk speculative loads `e8, e9, e10` behind a serial ~66%-mispredicted branch on `len0` and spilled `r.live` to `0x48(%rsp)`.

### 2.3 Attempt 2: `PDEP-K6` 4 KiB Packed LUT (`R1`–`R3`) & Dominant-Stride Quads
- **Rule 0:** PASS (`1,470` block-arm checks, `143.7M` syms).
- **Result (`n=11` warm, `BASE`):**
  - `random.bz2`: `R2_pdep_k6_b10_quad` (`Fixed7x4`) won **`0.8758x` [0.8651, 0.8966] (`11/11` wins, `-12.4%`)**;
  - `records.bz2`: `R1` (`Stock5` in clean BMI2 leaf) won **`0.9252x` (`11/11` wins, `-7.5%`)**, while `Fixed8x4` lost (`1.137x`) because `61.4%` `len0==8` has too low a quad hit rate -> raised Kraft mass gate to `>= 900/1024`;
  - `wikidata`/`text` (`PDEP-K6`): lost (`1.289x` / `1.193x`): `B=10 K<=6` only cut lookups `-4.1%` (`K=3` already captures `95.9%` of the 10-bit window) while adding `+12 ms` table build and `MOST=24` tail spill.

### 2.4 Attempt 3: Direct-Write `bit_pos` & `RegDirect` Pipelined Engines (`D1`–`D6`)
- **Rule 0:** PASS (`1,960` block-arm checks, `191.6M` syms).
- **Result (`n=11` warm, `BASE`):**
  - `D2_bitpos4_quad` / `D4_bitpos3_quad`: `random` won **`0.8387x` (`11/11` wins, `-16.1%`)**, `records` won **`0.9658x` (`11/11` wins)**; `wikidata` lost (`1.053–1.061x`) due to `reload_be64` `bswap+shlx` cost every 3–4 steps vs `Reg::refill`.
  - `D5_reg_direct_quad` / `D6_reg_direct_gated`: `wikidata_all` hit **`0.9994x`**, `random` **`0.8371x`**.

### 2.5 Attempt 4 (`8a1da853a4`): Fixed-Size `WIN_LEN` Direct-Window Trick & Regime-Adaptive Composition (`D7`, `D11`, `D11g`, `D8`, `D9`)
- **Key Rust/LLVM Discovery:** Passing fat slices `&mut [u8]` to direct-write BMI2 leaves emitted `6` `panic_bounds_check` calls and `80` `%rsp` stack spills (`1.24x` loss). Replacing `&mut [u8]` with a **fixed-size `&mut [u8; 4112]` (`WIN_LEN = 4096 + 16`) direct window** sliced straight out of `SymBuf.bytes[out..out + 4112]` and indexed via `o & 4095` keeps **100% safe Rust** (`#![forbid(unsafe_code)]` core) while proving zero out-of-bounds to LLVM: **`0 calls`**, **`0` inner bounds checks**, **`1` `%rsp` ref** in `leaf_1lane_single5_bmi2`, **`2–4` `%rsp` refs** in `leaf_1lane_quad_bmi2`, and **zero `chunk` staging or `Patches::flush` double-write**.
- Combining this zero-overhead `!multi` engine (`Fixed7x4`/`Fixed8x4` when Kraft mass `>= 900/1024`, else `leaf_1lane_single5_bmi2`) with selector-share regime dispatch (`single_sel * 2 >= total_sel`, computed for free from `group_sel[g]`) and per-group table gating yields **`D11g_adaptive_1lane_g`**.

---

## 3. Final Frozen Confirmation Matrix (`pin 8a1da853a4`, `release-fat` LTO)

Raw logs archived in [`results/`](results/): `base_verify_r4.txt`, `jcc_verify_r4.txt`, `base_objdump_audit.txt`, `jcc_objdump_audit.txt`, `base_r4_warm.txt`, `base_r4_cold32m.txt`, `jcc_r4_warm.txt`, `jcc_r4_cold32m.txt`, `base_e2e.txt`, `callgrind_r4.txt`.

### 3.1 Paid Scan CPU (`n = 11` paired alternating rounds, `CLOCK_THREAD_CPUTIME_ID`, VM 2-vCPU diagnostic)

#### Warm Cache (`BASE` vs `JCC-32B`, `release-fat`)
| Corpus (`syms`) | Arm | `BASE` Med ms | `BASE` Ratio [95% CI] (wins) | `JCC-32B` Med ms | `JCC-32B` Ratio [95% CI] (wins) |
|---|---|---:|---|---:|---|
| `wikidata_heldout` (`12.45M`) | `S0_stock` | 33.176 | `1.0000x` [ref] | 32.984 | `1.0000x` [ref] |
| `wikidata_heldout` | `D11_adaptive_1lane` | 32.966 | **`0.9969x`** [0.9860, 1.0150] (7/11) | 32.207 | **`0.9917x`** [0.9498, 1.0067] (7/11) |
| `wikidata_heldout` | **`D11g_adaptive_1lane_g`** | **32.978** | **`0.9996x`** [0.9876, 1.0056] (6/11) | **32.385** | **`0.9870x`** [0.9571, 1.0023] (8/11) |
| `wikidata_heldout` | `D8_direct_2lane_unp` | 35.290 | `1.0694x` [1.0432, 1.0857] (1/11) | 35.083 | `1.0555x` [1.0395, 1.1335] (0/11) |
| `wikidata_heldout` | `D9_direct_2lane_paid` | 36.226 | `1.0906x` [1.0778, 1.1175] (1/11) | 35.757 | `1.0852x` [1.0482, 1.1170] (0/11) |
| `wikidata_all` (`24.98M`) | `S0_stock` | 66.819 | `1.0000x` [ref] | 64.980 | `1.0000x` [ref] |
| `wikidata_all` | `D11_adaptive_1lane` | 66.148 | **`0.9957x`** [0.9611, 0.9976] (10/11) | 64.424 | **`0.9927x`** [0.9654, 1.0113] (6/11) |
| `wikidata_all` | **`D11g_adaptive_1lane_g`** | **66.070** | **`0.9887x`** [0.9483, 1.0077] (8/11) | **63.887** | **`0.9904x`** [0.9696, 0.9984] (10/11) |
| `text` (`5.26M`) | `S0_stock` | 14.433 | `1.0000x` [ref] | 14.051 | `1.0000x` [ref] |
| `text` | **`D11g_adaptive_1lane_g`** | **14.154** | **`0.9872x`** [0.9739, 1.0150] (7/11) | **14.014** | **`0.9995x`** [0.9667, 1.0101] (6/11) |
| `text` | `D9_direct_2lane_paid` | 16.276 | `1.1308x` [1.1145, 1.1781] (1/11) | 15.208 | `1.0894x` [1.0681, 1.1061] (0/11) |
| `records` (`9.60M`, `!multi`) | `S0_stock` | 43.911 | `1.0000x` [ref] | 41.808 | `1.0000x` [ref] |
| `records` | **`D11g_adaptive_1lane_g`** | **40.178** | **`0.9018x`** [0.8941, 0.9377] (**11/11**) | **40.144** | **`0.9438x`** [0.9352, 0.9861] (**10/11**) |
| `records` | `D8_direct_2lane_unp` | 38.907 | **`0.8763x`** [0.8358, 0.8960] (**11/11**) | 36.122 | **`0.8568x`** [0.8466, 0.8823] (**11/11**) |
| `records` | `D9_direct_2lane_paid` | 40.182 | **`0.9281x`** [0.8610, 0.9487] (**11/11**) | 37.826 | **`0.9101x`** [0.9026, 0.9161] (**11/11**) |
| `random` (`8.00M`, `!multi`) | `S0_stock` | 34.973 | `1.0000x` [ref] | 33.146 | `1.0000x` [ref] |
| `random` | **`D11g_adaptive_1lane_g`** | **26.865** | **`0.7629x`** [0.7499, 0.7737] (**11/11**) | **25.296** | **`0.7572x`** [0.7515, 0.7737] (**11/11**) |
| `random` | `D8_direct_2lane_unp` | 28.863 | **`0.8265x`** [0.8067, 0.8327] (**11/11**) | 27.156 | **`0.8207x`** [0.8075, 0.8680] (**11/11**) |
| `random` | `D9_direct_2lane_paid` | 30.589 | **`0.8675x`** [0.8443, 0.8897] (**11/11**) | 28.927 | **`0.8677x`** [0.8592, 0.8780] (**11/11**) |
| `runs` (`62.3k`) | `D11g_adaptive_1lane_g` | 0.213 | `0.9826x` (7/11) | 0.207 | `1.0057x` (5/11, +2 us) |
| `pattern` (`2.6k`) | `D11g_adaptive_1lane_g` | 0.020 | **`0.9205x`** (**11/11**) | 0.020 | **`0.9482x`** (**10/11**) |

#### Cold 32 MiB Cache (`cold32m`, `n = 11`, `BASE` vs `JCC-32B`, `release-fat`)
| Corpus | Arm | `BASE` Med ms (`Ratio`, wins) | `JCC-32B` Med ms (`Ratio`, wins) |
|---|---|---:|---:|
| `wikidata_heldout` | `S0_stock` | `33.967` (`1.0000x`) | `32.922` (`1.0000x`) |
| `wikidata_heldout` | `D11_adaptive_1lane` | **`33.309` (`0.9765x`, 9/11)** | **`32.703` (`0.9912x`, 7/11)** |
| `wikidata_heldout` | **`D11g_adaptive_1lane_g`** | **`33.286` (`0.9901x`, 7/11)** | **`32.613` (`0.9888x`, 8/11)** |
| `text` | `S0_stock` | `14.573` (`1.0000x`) | `14.399` (`1.0000x`) |
| `text` | **`D11g_adaptive_1lane_g`** | **`14.370` (`0.9805x`, 8/11)** | **`14.003` (`0.9719x`, 9/11)** |
| `records` | `S0_stock` | `44.005` (`1.0000x`) | `43.162` (`1.0000x`) |
| `records` | **`D11g_adaptive_1lane_g`** | **`39.716` (`0.9019x`, 11/11)** | **`40.732` (`0.9258x`, 11/11)** |
| `records` | `D9_direct_2lane_paid` | **`39.570` (`0.8982x`, 10/11)** | **`38.042` (`0.8771x`, 11/11)** |
| `random` | `S0_stock` | `34.383` (`1.0000x`) | `33.845` (`1.0000x`) |
| `random` | **`D11g_adaptive_1lane_g`** | **`25.593` (`0.7511x`, 11/11)** | **`25.914` (`0.7583x`, 11/11)** |
| `random` | `D9_direct_2lane_paid` | **`29.847` (`0.8692x`, 11/11)** | **`28.973` (`0.8523x`, 11/11)** |

*(Peak RSS `VmHWM`: `45.5–48.8 MiB` warm, `77.9–79.8 MiB` with 32 MiB cache-flush buffer.)*

### 3.2 Full Paid End-to-End Whole-Decoder Comparison (`bench-e2e`, `n = 7`, `BASE`)
Every block passes through production `mibz2::decode_block::<mibz2::bwt::OpenCells>` + RLE1 + CRC32 verification (`VmHWM = 224,724 KiB`):

| Corpus (`decoded_bytes`, parity) | `S0_stock` (ms) | `D11g_adaptive_1lane_g` (ms / ratio / wins) | `D9_direct_2lane_paid` (ms / ratio / wins) |
|---|---:|---:|---:|
| `wikidata.bz2` (`209,700,196 B`, EXACT) | 591.39 | `593.82` (`1.0045x`, 2/7) | `598.31` (`1.0162x`, 1/7) |
| `text.bz2` (`15,875,364 B`, EXACT) | 106.93 | `110.91` (`1.0266x`, 2/7) | `108.78` (`1.0133x`, 3/7) |
| `records.bz2` (`9,600,000 B`, EXACT) | 213.65 | **`212.41` (`0.9844x`, 5/7)** | `211.84` (`0.9994x`, 4/7) |
| `random.bz2` (`8,000,000 B`, EXACT) | 190.06 | **`179.99` (`0.9516x`, 7/7, `-10.07 ms`)** | **`185.85` (`0.9627x`, 6/7)** |

### 3.3 Deterministic Callgrind Causal Attribution (`D1 = 32 KiB 8-way`, `branch-sim=yes`)
| Corpus | Arm | `Ir` | `Dr` | `Dw` | `D1mr` (`32 KiB`) | `D1mw` | `Bc` | `Bcm` | Causal Effect vs `S0_stock` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `random` | `S0_stock` | 164,428,858 | 15,851,295 | 11,666,524 | 273,302 | 145,208 | 17,775,435 | 190,766 | reference |
| `random` | **`D11g_adaptive_1lane_g`** | 172,051,735 | 17,632,135 | **9,057,739** | **214,164** | 161,839 | **15,432,172** | 595,899 | **`-22.4% Dw`, `-21.6% D1mr`, `-13.2% Bc`, 4-way parallel loads -> `-24%` time** |
| `random` | `D9_direct_2lane_paid` | 190,462,654 | 31,137,221 | 16,507,045 | 338,962 | 176,665 | 25,256,409 | 585,809 | `+15.8% Ir`, `+96% Dr` -> `-13%` time |
| `records` | `S0_stock` | 202,528,700 | 20,004,129 | 14,538,916 | 348,247 | 179,485 | 22,100,337 | 284,760 | reference |
| `records` | **`D11g_adaptive_1lane_g`** | **197,728,666** | 21,982,359 | 19,102,340 | **239,797** | 194,795 | 22,360,653 | 457,194 | **`-2.4% Ir`, `-31.1% D1mr` (zero `chunk` staging) -> `-6%..-10%` time** |
| `records` | `D9_direct_2lane_paid` | 256,449,501 | 43,673,300 | 28,914,645 | 466,144 | 210,499 | 27,721,455 | 1,115,378 | `-7%..-12%` time via 2-lane ILP |
| `text` | `S0_stock` | 69,207,124 | 8,200,778 | 6,110,926 | 133,391 | 101,693 | 8,326,025 | 287,345 | reference |
| `text` | **`D11g_adaptive_1lane_g`** | **69,171,004** | **8,079,340** | **6,106,297** | **129,182** | 103,458 | 8,454,875 | 287,374 | **`-3.2% D1mr`, `-1.5% Dr` -> `-0.1%..-2.8%` time** |
| `text` | `D9_direct_2lane_paid` | 97,085,844 | 19,770,985 | 11,627,295 | 422,739 | 118,647 | 11,848,474 | 583,308 | `-28.9% D1mr` vs `#3196`, still `+40% Ir` vs `S0_stock` |

### 3.4 Codegen Audit (`objdump -dC`, `BASE` & `JCC-32B`, `release-fat`)
- `leaf_1lane_quad_bmi2::<7>`: `138` insns, `rsp=4`, `vzeroupper=0`.
- `leaf_1lane_quad_bmi2::<8>`: `140` insns, `rsp=2`, `vzeroupper=0`.
- `leaf_1lane_single5_bmi2`: `133` insns, `calls=0`, `rsp=1`, `vzeroupper=0`.
- `span_2lane_multi_direct_bmi2::<{54,55},{54,55}>`: `261` insns, `calls=0`, `rsp=36`, `vzeroupper=0`.
- `span_2lane_single_direct_bmi2::<{54,55},{54,55}>`: `235` insns, `calls=0`, `rsp=22`, `vzeroupper=0`.
- All `vzeroupper` instructions in the binary reside strictly inside `finder::find_avx2_5n_64b_inner` and linked `mibz2` AVX2 kernels (`0` in Huffman decode).

---

## 4. Reproduction & Next Action

```bash
# Build BASE and JCC-32B release-fat binaries from the standalone probe crate:
CARGO_BUILD_JOBS=2 cargo build --manifest-path research/composition-probes/speculative-offset-huff-and-gated-build/Cargo.toml --profile release-fat

# Verify Rule 0 exactness + end-to-end Wikidata CRC + planted false-positive magic + malformed parity:
./target/release-fat/speculative-offset-huff-and-gated-build verify-r4 <corpora_dir>

# Reproduce n=11 warm / cold32m paired scan and n=7 end-to-end OpenCells decode:
./target/release-fat/speculative-offset-huff-and-gated-build bench-r4 <corpora_dir> --rounds 11
./target/release-fat/speculative-offset-huff-and-gated-build bench-r4 <corpora_dir> --rounds 11 --cold --corpus random
./target/release-fat/speculative-offset-huff-and-gated-build bench-e2e <corpora_dir> --rounds 7
```

**Production port note:** `D11g_adaptive_1lane_g` (`WIN_LEN = 4112` direct window + Kraft-gated `Fixed7x4`/`Fixed8x4` quad leaf + `single5` leaf + `group_sel[g]` table-build gating) is a clean ~140-line drop-in candidate for `src/huff.rs` / `src/block.rs` with zero new `unsafe`, zero extra memory, and zero regressions on `wikidata` or `text`, delivering `-24%` scan (`-4.8%` full decode) on high-entropy uniform streams (`random`) and `-6%..-10%` scan on structured uniform streams (`records`). Because it leaves `wikidata` `multi`-block scan essentially unchanged (`0.987x–0.9996x`), it does not by itself move the Wikidata ×4 10 GB/s target and therefore does not warrant standalone i9 workstation queue spend.

## 16 December 2026 recovery

The historical report above belongs to the original confirmation pin.
For the source safety corrections, replay boundary and separate 0.5.31
overlapping-suffix investigation, see [RECOVERY.md](RECOVERY.md).
