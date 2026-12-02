# Investigation: `decoder-composition--rle2-bitmap-huff-scanner`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--rle2-bitmap-huff-scanner`
- **Mechanisms:** `rle2-run-collapsed-huff-lut`, `direct-bitmap-accumulator-huff-mtf`
- **Pinned base (`origin/master`):** `72233a073af72d8a5751af7864552bfce31c445b` (`mibz2 0.5.23`)
- **Draws on:** `src/huff.rs`, `src/runs.rs`, `research/compact-huff-lut/INVESTIGATION.md`, `research/fused-scan-mtf/INVESTIGATION.md`, `docs/notebook/2026-12-02-explore-machine-capacity/README.md`
- **Hardware / toolchain (local VM diagnostic, NOT physical i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (Haswell/Broadwell class, AVX2, BMI1, BMI2, LZCNT, POPCNT), Linux x86_64, `rustc 1.100.0`, `cargo 1.100.0`, Valgrind Callgrind.
- **Budget:** <= 3.5 active hours on local VM compute; zero edits to root `src/`, `Cargo.toml`, or workstation queue; no new spending.

---

## 1. Frozen Pre-Data Contract (Recorded Before Implementation & Data)

### 1.1 Problem & Architectural Hypothesis
`docs/notebook/2026-12-02-explore-machine-capacity/README.md` established that reaching **10 GB/s** on Wikidata x4 (`83.9 ms` vs `174.9 ms` shipped `v0.5.23`) requires cutting total CPU work from `18.75 Ir/B` (`8.9 cyc/B`) toward `<= 10.3 Ir/B` (`<= 4.9 cyc/B`), while also cutting serial scanner service `S` (`140 ms` on i9).

Two upstream stages account for **`3.64 Ir/B` (`19.4%` of all decoder instructions)** and the entire `140 ms` serial ceiling:
1. **Scanner (`src/huff.rs`, `src/block.rs`, `1.57 Ir/B`):** `Huff` (`B = 10`, `u32`, `4 KiB/table`) caps every 10-bit root lookup at **`K <= 3` symbols** because each byte symbol consumes 8 payload bits. On compressible blocks where `RUNA` (`0`) and `RUNB` (`1`) have 1–2 bit codes (`~60–75%` of Wikidata symbols), a 10-bit peek holds up to **10 consecutive symbols**, yet `K <= 3` consumes only 3–6 bits per 4-cycle L1d dependency chain and stages raw `RUNA`/`RUNB` bytes into `chunk` -> `syms: Vec<u16>` + `Patches` for symbol `256`.
2. **MTF/RLE2 (`src/runs.rs::front_avx2`, `2.07 Ir/B`):** Pass 1 scans the entire `syms: Vec<u16>` (`~500 MB` across `wikidata-x4`) with AVX2 purely to construct two bitmaps (`lit: Vec<u64>`, `one: Vec<u64>`) and find `EOB`; Pass 2 then indexes `syms[wi*64 + tz]` sparsely across `RUNA`/`RUNB` gaps, subtracting 1 and clamping to 255.

**Hypothesis:** A Huffman root LUT that decodes **run-collapsed `RUNA`/`RUNB` streaks (`<= 10` symbols/lookup)** and/or **branchless `(lit_mask, one_mask, dense_lits_u8)` bit-accumulator entries (`<= 10` symbols + `<= 3` literals per lookup)** directly produces `(lit: Vec<u64>, one: Vec<u64>, dense_lits: Vec<u8>, end: usize)` during scanning — eliminating:
- the `K <= 3` lookup cap on `RUNA`/`RUNB` streaks,
- the entire `syms: Vec<u16>` handover buffer (`4x–6x` smaller handover bytes),
- `Patches` for `SYM256` (since `RUNA=0`, `RUNB=1`, and `EOB` never enter `dense_lits`, every literal `s in 2..=256` maps bijectively to `mtf_idx = (s - 1) as u8 in 1..=255` directly inside the LUT!),
- Pass 1 of `runs::front_avx2` (`prescan` + EOB search = 0 instructions), and
- sparse random-stride `u16` loads in Pass 2 (replaced by sequential `*lp` `u8` reads already in `1..=255`).

### 1.2 Controls & Variants (Frozen Before Data)
All variants live in standalone crate `research/composition-probes/rle2-bitmap-huff-scanner/` with full paid cost accounting (`A2` table build + `A3` bitstream decode & staging + `M` MTF -> `Runs`/`ll` + `counts`):

- **`C0_shipped` (Control):** Verbatim `#1343` `B=10, K<=3, u32` (`4 KiB/table`) Huffman table build + coalesced `decode_run` -> `syms: Vec<u16>` -> verbatim `runs::front_avx2` (for `takes_runs` blocks) / `mtf::mtf` (for `Column` blocks).
- **`C1_u8_handover` (Matched `u8` Control):** Verbatim `#1343` `B=10, K<=3, u32` staging into `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` + `u8` AVX2 prescan -> `front_avx2` / `mtf_u8` (separates `Vec<u16>` widening savings from run-collapsing / bit-accumulator LUT savings).
- **`V1_rle_u32_b10` (`4 KiB/table` Run-Collapsed `u32` LUT):** Same `4 KiB` L1d footprint as `C0`. Pure `RUNA`/`RUNB` streaks of `1..=10` symbols collapse into one `u32` entry (`bits`, `k`, `one_mask`); mixed/literal entries hold `1..=3` symbols (`SYM256` encoded as `255` in `dense_lits`, zero `Patches`). Emits `(lit, one, dense_lits)` directly -> zero-prescan `front_avx2_dense` (with automatic `Column` fast-path on non-`takes_runs` blocks).
- **`V2_bmp_u64_b10` (`8 KiB/table` Branchless Bit-Accumulator `u64` LUT, `B=10`):** Single straight-line branchless fast path per 10-bit lookup consuming up to `10` total symbols (`RUNA`/`RUNB` + up to `3` literals `2..=256`, zero `Patches`), accumulating `lit_acc`, `one_acc`, and `dense_lits: Vec<u8>` directly -> zero-prescan `front_avx2_dense`.
- **`V3_bmp_u64_b9` (`4 KiB/table` Branchless Bit-Accumulator `u64` LUT, `B=9`):** Identical branchless engine at `B=9` (`512 * 8 B = 4 KiB/table`, matching `C0`'s exact L1d footprint) consuming up to `9` symbols + `3` literals per lookup -> zero-prescan `front_avx2_dense`.
- **`V4+` (Prospective Rescue / Composition Slots):** e.g., adaptive `B=10` (`<= 4` active tables) / `B=9` (`>= 5` tables), 4-step pipelined bit-accumulator unrolling, L1-fused streaming `BitmapHuff -> MTF` (zero intermediate `lit`/`one`/`dense_lits` Vec), or O(1) header-gated fallback to `C1` on incompressible (`random`/`records`) blocks. Logged append-only before timing.

### 1.3 Corpora, Split & Exactness Contract
- **Primary corpus:** Canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `209,700,196` B decoded):
  - **Dev split:** `blocks[0..215]` (used for Stage 0 census, ablation, and rescue design).
  - **Held-out split:** `blocks[215..431]` (reserved strictly for Stage 3 confirmation).
- **Guard corpora (`ab gen` deterministic, 4 MiB/scale):** `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
- **Adversarial & malformed suite:** `alpha == 258` (`SYM256` inside multi-symbol/run-mixed entries), `RUNA`/`RUNB` streaks crossing `64`-symbol `u64` word boundaries and `50`-symbol selector boundaries, `>= 22` run symbols (`RunTooLong`), `BlockTooLong`, `BadHuffmanCode`, `Truncated`, `SelectorOverrun`, empty/1-byte blocks.

### 1.4 Pre-Data Measurement & Decision Rules (Frozen)
- **Builds:** Both `BASE_BMI2` (`-C target-feature=+bmi2`) and `JCC32_BMI2` (`-C target-feature=+bmi2 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), `opt-level=3`, `codegen-units=1`, `lto="thin"`.
- **Timing:** Single thread pinned (`taskset -c 0`), steal-free Linux `CLOCK_THREAD_CPUTIME_ID` (plus wall time logged), `n = 11` rotating interleaved rounds in both `WARM` and `COLD32M` (32 MiB L3 eviction), paired median ratio `cand / C0`, percentile bootstrap 95% CI (`2,000` resamples), `[min, max]`, and `wins/11`.
- **Deterministic work & cache proof:** Valgrind Callgrind (`--cache-sim=yes`, `32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way LL`) measuring exact `Ir`, `D1mr`, `DLmr` for `S` (`A2+A3`) and `S+M` (`A2+A3+M`).
- **Frozen Decision Rules:**
  - **Rule 0 (Exactness & Safety):** 100% parity (`Runs`, `counts`, `ll`, `end_bit`, decoded SHA-256, and malformed `ErrorKind`) across all 431 Wikidata blocks, all 6 guard corpora, and all adversarial/malformed cases. Portable safe scalar MTF verified 100% identical to AVX2 MTF.
  - **Rule 1 (Scanner `S = A2 + A3` on held-out Wikidata):** Paid `S` paired median `<= 0.900x C0` (95% CI upper `<= 0.930`) in both `BASE_BMI2` and `JCC32_BMI2` (warm & cold), AND deterministic Callgrind `S` `Ir <= 0.90x C0`, with `<= 1.030x` on `random` and `records`.
  - **Rule 2 (Combined `S + M` paid speedup on held-out Wikidata & `text`):** Paid `S + M` paired median `<= 0.850x C0` (95% CI upper `<= 0.880`) on held-out Wikidata AND `<= 0.920x C0` on `text` in both `BASE_BMI2` and `JCC32_BMI2` (warm & cold), zero guard regressions `> 1.030x` on `runs`, `records`, `random`, `pattern`, `onebyte`, and handover bytes `<= 0.50x C0`.
  - **Partial / Obstruction rule:** Do not relax any frozen threshold after data. If a variant fails a conjunctive clause, price the exact phase (`A2`, `A3`, `M`, L1d misses, register spills) and either test a distinct justified rescue within budget or record the exact surviving capability and scoped obstruction honestly.

---

## 2. Append-Only Investigation Log

### 2.1 Stage 0 Structural Census & Exactness Verification (Pre-Rescue `C0`, `C1`, `V1`, `V2`, `V3`)
- **Rule 0 (Exactness):** **100% PASS** (`490/490` blocks across `wikidata_all` `431` blocks + `text`, `runs`, `records`, `random`, `pattern`, `onebyte`, `47,904,722` symbols, `20` `alpha == 258` blocks, plus adversarial `alpha == 258` / `SelectorOverrun` / `Truncated` / `RunTooLong`; `0` mismatches on `end_bit`, `to_u16_vec`, `Runs`, `ll`, `counts`, and portable safe scalar verifier).
- **Stage 0 census (`wikidata_dev` `blocks[0..215]` + guards):**
  - `wikidata_dev` (`215` blks, `3.73` active tables/blk, `12,330,901` syms): **`38.5%` `RUNA`/`RUNB`** (`61.5%` literals). `C0` (`K <= 3`) takes `5,935,109` lookups (`2.08` syms/lkp); `V2` (`B=10`, `K <= 10`, `<= 3` lits, exact `k <= rem_syms` tail) takes `5,647,892` lookups (**`0.952x`**, **`-4.84%` lookups**, `2.18` syms/lkp); `V3` (`B=9`) takes `6,400,465` (`1.078x`); `V1` (`u32` tagged, no `RUN+LIT`) takes `6,600,477` (`1.112x`). Handover bytes drop to **`0.433x`** (`10.42 MiB` vs `24.08 MiB`).
  - `text` (`15` blks, `6.00` active tables/blk, `5,260,894` syms): **`44.6%` `RUNA`/`RUNB`**. `V2` cuts lookups to **`0.933x`** (`2.30` vs `2.15` syms/lkp) and handover bytes to **`0.402x`**.
  - `runs`: `V2` `0.941x` lookups, `0.489x` handover bytes; `records`/`random`: `1.000x` lookups (`< 1%` runs).

### 2.2 Stage 1 Dev Screen (`BASE_BMI2` & `JCC32_BMI2`, Warm `n = 7`) & Callgrind Root-Cause Attribution
- **Observed Stage 1 (`wikidata_dev`, `JCC32_BMI2` warm `n = 7`):**
  - `C0_shipped`: `A2 = 2.67 ms`, `S = 31.42 ms`, `S+M = 63.02 ms` (implied `M = 31.60 ms`).
  - `C1_u8_handover`: `S = 30.55 ms` (`0.9697x`), `S+M = 64.06 ms` (`1.0165x`).
  - `V1_rle_u32_b10`: `S = 86.20 ms` (`2.7269x`), `S+M = 116.49 ms` (`1.8471x`). **Falsified:** 3-way tagged branch (`pr=17%, lr=36%, l23=34%`) causes catastrophic branch misprediction (`~55%` mispredict rate).
  - `V2_bmp_u64_b10`: `A2 = 10.10 ms` (`3.78x`), `S = 50.89 ms` (`1.6296x`), `S+M = 81.73 ms` (`1.2990x`), implied **`M = 30.84 ms` (`0.976x` vs `C0`, `-2.4%`!)**.
  - `V3_bmp_u64_b9`: `A2 = 5.09 ms` (`1.91x`), `S = 49.94 ms` (`1.6055x`), `S+M = 80.43 ms` (`1.2773x`), implied **`M = 30.49 ms` (`0.965x` vs `C0`, `-3.5%`!)**.
  - Across all corpora in `JCC32_BMI2`, zero-prescan `M` (`front_avx2_dense`) beats `C0` (`wikidata_dev` `-3.5%`, `text` `-4.6%`, `records` `-5.4%`, `random` `-2.1%`), whereas `BASE_BMI2` showed a `+12.5 ms` Haswell JCC-32B alignment swing in `front_avx2_dense`.
- **Deterministic Valgrind Callgrind attribution (`wikidata_dev`, `32K L1d / 2M LL`, `JCC32_BMI2`):**
  - `C0`: `decode_block_c0` = **`148.86M Ir`** (`15.98M Dr`, `11.99M Dw`, **`327k D1mr`**); `front_avx2_u16` = **`232.71M Ir`** (**`840k D1mr`**).
  - `V2`: `build_tables_bmp` = **`51.14M Ir`**; `decode_block_bmp` = **`295.46M Ir`** (`+146.6M Ir = 1.98x`, `34.74M Dr`, `24.25M Dw`, **`859k D1mr = 2.63x`**); `front_avx2_dense` = **`236.70M Ir`**, cutting `M` L1d read misses by **`-78.4%`** (`840k -> 181k`) and L3 misses by **`-36%`** (`20.2k -> 12.9k`).
- **Two exact diagnosed defects in `V2`/`V3` + one structural hypothesis to test:**
  1. `V2`/`V3` called `bmp.lit.push()`/`bmp.one.push()` inside the hot batch loop and held 6 extra live accumulator/Vec GPRs, causing massive stack spills (`+18.8M Dr`, `+12.3M Dw` = `~5` spills/lookup) and `2.63x` L1d read misses; and `build_tables_bmp` scanned all `u in 0..span` without `u_lim` or `TRIPLE_GATE_SEL`.
  2. `C0`'s AVX2 Pass 1 `prescan` costs only `~3.5–5M Ir` (`~1.0 ms`), whereas scalar bitmap accumulation inside `A3` pays `+9` scalar ALU instructions/lookup (`~+40–50M Ir`) even with zero spills.

### 2.3 Prospective Rescue Variants (Frozen Before Implementation & Data)
To separate fixable codegen/spill overhead from the fundamental scalar-bitmap-vs-AVX2-prescan law and the `4 KiB -> 8 KiB` L1d LUT footprint cost, we add two distinct surgical rescues under the same frozen rules (§1.4):
- **`V4a_bmp_staged_b10` (`8 KiB`) & `V4b_bmp_staged_b9` (`4 KiB`) — Zero-Spill L1-Staged Bitmap-Accumulator:**
  - Stages `lit`/`one` into fixed L1-hot `[u64; 24]` chunk buffers flushed once per `~1,024` symbols (zero `Vec::push` and zero `BitmapBuf` live GPRs inside the hot loop), uses fixed `&mut [u8; 20]` `lbatch` (zero bounds checks), single-accumulator tight GPR layout, and `u_lim`-pruned `A2` table build.
  - **Falsifier:** If zero-spill `V4a`/`V4b` still exceeds `C0`'s `A3` `Ir` and CPU time by `> 10%`, then moving bitmap construction upstream from 64-wide AVX2 Pass 1 (`~0.4 Ir/sym`) into the scalar Huffman loop (`>= 4 Ir/sym`) is a **fundamental work-conservation obstruction**, not a spill artefact.
- **`V5a_k6_u64_b10` (`8 KiB`) & `V5b_k6_u64_b9` (`4 KiB`) — Zero-Bitmap `K <= 6` `u64` Root LUT (`SymBuf` `u8` Handover):**
  - Keeps `C0`/`C1`'s exact 7-instruction single-cursor fast path (zero bitmap accumulation in scanner, keeping AVX2 Pass 1!), packing up to **`6` raw symbol bytes** (`bits 13..60`) + `cnt = e >> 61` (`1..=6`, zero mask) + zero-`and` `shlx` (`bits 0..3`, `4..5 = 00`) in one `u64` store (`&mut [u8; 36]` batch).
  - **Falsifier:** Captures `~100%` of the `K > 3` lookup reduction (`-4.8%` Wikidata, `-6.7%` `text`) at **zero extra ALU instructions/lookup** over `C0`/`C1`, cleanly isolating whether `-4.8%..-6.7%` fewer lookups repays doubling the LUT from `4 KiB` (`u32`) to `8 KiB` (`u64`) (`V5a` vs `C1`) or shrinking to `B=9` `4 KiB` (`V5b` vs `C1`).

### 2.4 Stage 2 Rescue Results (`V4a`, `V4b`, `V5a`, `V5b`), `objdump`, & Full 8-Arm Callgrind Proof
- **Rule 0 (Exactness for all 9 arms):** **100% PASS** on both `BASE_BMI2` and `JCC32_BMI2` binaries (`490/490` blocks across `wikidata_all` + 6 guards, `20` `alpha == 258` blocks, `47,904,722` total symbols, plus adversarial `alpha == 258`, `SelectorOverrun`, `Truncated`, `RunTooLong`; `0` mismatches).
- **Stage 2 `V5a`/`V5b` census (`wikidata_dev` + guards):**
  - `V5a` (`B=10, K<=6, 8 KiB`): `5,641,078` lookups on `wikidata_dev` (**`0.950x`**, `-5.0%`, `2.19` syms/lkp), **`0.932x`** on `text` (`2.30` syms/lkp), **`0.926x`** on `runs`, `1.000x` on `records`/`random`.
  - `V5b` (`B=9, K<=6, 4 KiB`): `6,395,704` lookups on `wikidata_dev` (`1.078x`), `1.042x` on `text`, `0.949x` on `runs`, `1.000x` on `records`/`random`.
- **Disassembly code-size & stack-access counts (`JCC32_BMI2`, `objdump -d -C`):**
  - `decode_block_c0`: `2,155` insns, `657` `(%rsp)` ops
  - `decode_block_v1`: `2,847` insns, `676` `(%rsp)` ops
  - `decode_block_bmp::<1024, 10>` (`V2`): `2,286` insns, `589` `(%rsp)` ops
  - `decode_block_bmp::<512, 9>` (`V3`): `2,572` insns, `662` `(%rsp)` ops
  - `decode_block_v4::<1024, 10>` (`V4a`): `1,718` insns, `488` `(%rsp)` ops (`-24.8%` insns vs `V2`)
  - `decode_block_v4::<512, 9>` (`V4b`): `1,839` insns, `541` `(%rsp)` ops
  - `decode_block_v5::<1024, 10>` (`V5a`): `1,639` insns, `459` `(%rsp)` ops (smaller & fewer stack ops than `C0`)
  - `decode_block_v5::<512, 9>` (`V5b`): `1,677` insns, `466` `(%rsp)` ops
- **Deterministic Valgrind Callgrind (`wikidata_dev`, `32 KiB 8-way L1d`, `JCC32_BMI2`, inclusive per-stage):**

| Arm | Stage | `Ir` (M) | `Dr` (M) | `Dw` (M) | `D1mr` (k) | `D1mw` (k) | `DLmr` (k) | `DLmw` (k) |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `C0_shipped` (`4K u32`) | `A2` / `A3` / `M` / **`S+M`** | `15.87` / `148.86` / `232.71` / **`397.43`** | `59.15` | `38.01` | `2.4` / `327.3` / `839.6` / **`1169.3`** | `761.8` | `103.3` | `24.7` |
| `C1_u8_handover` (`4K u32`) | `A2` / `A3` / `M` / **`S+M`** | `15.87` / `142.93` / `257.13` / **`415.93`** | `58.32` | `37.12` | `2.4` / `253.8` / `454.7` / **`710.9`** | `563.2` | `103.3` | `19.9` |
| `V1_rle_u32_b10` (`4K u32`) | `A2` / `A3` / `M` / **`S+M`** | `31.47` / `335.06` / `236.70` / **`603.23`** | `90.56` | `49.58` | `2.8` / `258.6` / `181.3` / **`442.7`** | `488.0` | `101.3` | `13.6` |
| `V2_bmp_u64_b10` (`8K u64`) | `A2` / `A3` / `M` / **`S+M`** | `51.14` / `295.46` / `236.70` / **`583.30`** | `80.98` | `51.62` | `2.6` / `859.4` / `181.3` / **`1043.4`** | `536.7` | `101.3` | `13.6` |
| `V4a_bmp_st_b10` (`8K u64`) | `A2` / `A3` / `M` / **`S+M`** | `50.71` / `283.88` / `228.59` / **`563.18`** | `77.82` | `49.73` | `2.8` / `858.7` / `180.7` / **`1042.2`** | `543.7` | `101.3` | `13.6` |
| `V4b_bmp_st_b9` (`4K u64`) | `A2` / `A3` / `M` / **`S+M`** | `27.99` / `317.87` / `228.59` / **`574.44`** | `82.70` | `51.40` | `2.6` / `248.0` / `180.7` / **`431.3`** | `489.7` | `101.3` | `13.6` |
| `V5a_k6_u64_b10` (`8K u64`) | `A2` / `A3` / `M` / **`S+M`** | `38.43` / **`134.50`** / `249.16` / **`422.09`** | `59.92` | `37.86` | `2.8` / **`867.5`** / `454.6` / **`1324.8`** | `612.1` | `103.3` | `19.9` |
| `V5b_k6_u64_b9` (`4K u64`) | `A2` / `A3` / `M` / **`S+M`** | `22.04` / `153.31` / `249.16` / **`424.51`** | `59.21` | `38.46` | `2.6` / **`249.8`** / `454.5` / **`707.0`** | `565.3` | `103.3` | `19.9` |

- **Mechanistic Proof of Both Falsifiers (§2.3):**
  1. **Scalar-vs-SIMD work-conservation obstruction (`V4a`/`V4b` vs `C0`/`C1`):** Eliminating Pass 1 (`prescan`) in `front_avx2_dense` genuinely wins on every `M` counter (`228.59M` vs `232.71M Ir` = **`-4.12M Ir`**, `180.7k` vs `839.6k D1mr` = **`-78.5%`**, `12.9k` vs `20.2k DLm` = **`-36.1%`**), saving `~1.0–1.1 ms` on Wikidata. However, building `(lit, one, dense_lits)` inside the scalar Huffman loop (`V4a`/`V4b`) — even with zero `Vec::push`, fixed `[u8; 20]`/`[u64; 24]` L1 staging, and `4 KiB` LUT (`V4b`, `248.0k D1mr` matching `C1`'s `253.8k`) — costs **`+141M` to `+175M` extra scalar `A3` instructions** (`+11.4` to `+14.2 Ir/sym`, `34x–43x` the `0.33 Ir/sym` AVX2 Pass-1 cost!) plus `+12.1M..+34.8M Ir` in `A2` build, paying **`+18.4..+19.0 ms`** in `S` to save **`~1.0 ms`** in `M`. On 6-table `!multi` `records` (`V4b` vs `V5b`, identical `4 KiB` LUT), scalar bitmap accumulation alone adds `+21.8 ms` (`+53.5%`).
  2. **`4 KiB` vs `8 KiB` L1d Pareto optimality (`V5a`/`V5b` vs `C1`):** `V5a` (`B=10, K<=6, 8 KiB`) genuinely captures `-5.0%` fewer lookups and **`-5.90%` fewer `A3` instructions (`134.50M` vs `C1`'s `142.93M Ir`)**, **yet** increases `A3` L1d read misses **`3.42x`** (`253.8k -> 867.5k D1mr`, `+613.7k` serial-path L1d misses!) and `A2` build `2.42x` (`15.87M -> 38.43M Ir`), leaving `S` **`1.131x` slower than `C1`** on `wikidata_dev` (`1.260x` on 6-table `records`, `1.160x` on `random`). Shrinking to `B=9` (`V5b`, `4 KiB`) completely eliminates the L1d misses (`249.8k` vs `253.8k D1mr`) and matches `C1` on `!multi` `records`/`random` (`1.006x`/`1.012x`), **yet** adds `+7.8%` lookups (`+10.38M Ir`), losing `1.146x` vs `C1` on `wikidata_dev`.

### 2.5 Stage 3 Held-Out Confirmation (`wikidata_heldout` `blocks[215..431]` + 6 Guards, `n = 11` Pinned CPU 0)
Raw paired TSVs archived in `research/composition-probes/rle2-bitmap-huff-scanner/data/` with SHA-256 manifest `data/MANIFEST.sha256` (binary SHA-256s: `BASE_BMI2` `88d42eca...651f84a8`, `JCC32_BMI2` `1676f221...881f718b`).
- **Held-out census (`wikidata_heldout`, `216` blocks, `3.73` active tables/blk, `12,647,967` syms, `40.2%` `RUNA`/`RUNB`):** `C0 = 6,078,644` lookups (`2.08` syms/lkp); `V2 = 5,775,510` (`0.950x`); `V5a = 5,771,670` (`0.949x`, `2.19` syms/lkp); `V3`/`V5b = 6,542,585` / `6,541,182` (`1.076x`); handover bytes = **`0.425x`** (`10.24 MiB` vs `24.12 MiB`).
- **Held-out `A2` build (`JCC32_BMI2` warm `n = 11`, `wikidata_heldout`):** `C0 = 2.42 ms`, `C1 = 2.43 ms`, `V1 = 3.78 ms` (`1.56x`), `V4a = 8.42 ms` (`3.48x`), `V4b = 4.32 ms` (`1.79x`), `V5a = 4.92 ms` (`2.04x`), `V5b = 2.84 ms` (`1.18x`).
- **Held-out `wikidata_heldout` `S` and `S+M` across all 4 regimes (paired median ratio vs `C0` [95% CI], `wins/11`, and implied `M = Full - Scan`):**

| Regime | Arm | `S` (ms) | `S / C0` [95% CI] (`w/11`) | `S+M` (ms) | `(S+M) / C0` [95% CI] (`w/11`) | `M` (ms) |
| :--- | :--- | ---: | :--- | ---: | :--- | ---: |
| `JCC32_WARM` | `C0_shipped` | `31.92` | `1.0000x` | `64.06` | `1.0000x` | `32.14` |
| `JCC32_WARM` | `C1_u8_handover` | `31.31` | `0.9815x [0.9674, 0.9888]` (`10/11`) | `64.55` | `0.9989x [0.9959, 1.0224]` (`6/11`) | `33.24` |
| `JCC32_WARM` | `V1_rle_u32_b10` | `85.61` | `2.6761x [2.6515, 2.6915]` (`0/11`) | `116.93` | `1.8174x [1.8054, 1.8355]` (`0/11`) | `31.32` |
| `JCC32_WARM` | `V4a_bmp_st_b10` | `50.90` | `1.5951x [1.5816, 1.6104]` (`0/11`) | `82.44` | `1.2896x [1.2787, 1.3022]` (`0/11`) | `31.54` |
| `JCC32_WARM` | `V4b_bmp_st_b9` | `50.28` | `1.5710x [1.5632, 1.5916]` (`0/11`) | `81.46` | `1.2732x [1.2546, 1.2883]` (`0/11`) | `31.18` |
| `JCC32_WARM` | `V5a_k6_u64_b10` | `35.12` | `1.0992x [1.0927, 1.1059]` (`0/11`) | `68.21` | `1.0643x [1.0414, 1.0691]` (`2/11`) | `33.10` |
| `JCC32_WARM` | `V5b_k6_u64_b9` | `35.82` | `1.1203x [1.1130, 1.1335]` (`0/11`) | `68.29` | `1.0649x [1.0505, 1.0735]` (`2/11`) | `32.46` |
| `JCC32_COLD32` | `C0_shipped` | `31.70` | `1.0000x` | `63.50` | `1.0000x` | `31.80` |
| `JCC32_COLD32` | `C1_u8_handover` | `31.04` | `0.9803x [0.9762, 0.9877]` (`9/11`) | `63.90` | `1.0053x [1.0004, 1.0081]` (`2/11`) | `32.85` |
| `JCC32_COLD32` | `V4a_bmp_st_b10` | `51.75` | `1.6331x [1.6041, 1.6446]` (`0/11`) | `81.88` | `1.2856x [1.2727, 1.2973]` (`0/11`) | `30.14` |
| `JCC32_COLD32` | `V4b_bmp_st_b9` | `50.47` | `1.5816x [1.5644, 1.6150]` (`0/11`) | `81.17` | `1.2741x [1.2676, 1.2830]` (`0/11`) | `30.71` |
| `JCC32_COLD32` | `V5a_k6_u64_b10` | `35.04` | `1.0937x [1.0863, 1.1075]` (`1/11`) | `67.66` | `1.0634x [1.0597, 1.0707]` (`0/11`) | `32.61` |
| `JCC32_COLD32` | `V5b_k6_u64_b9` | `35.32` | `1.1166x [1.0948, 1.1216]` (`1/11`) | `68.25` | `1.0746x [1.0677, 1.0792]` (`0/11`) | `32.93` |
| `BASE_WARM` | `C0_shipped` | `32.90` | `1.0000x` | `66.10` | `1.0000x` | `33.19` |
| `BASE_WARM` | `C1_u8_handover` | `31.85` | `0.9703x [0.9636, 0.9808]` (`11/11`) | `73.84` | `1.1120x [1.0713, 1.1279]` (`0/11`) | `41.99` |
| `BASE_WARM` | `V4a_bmp_st_b10` | `53.47` | `1.6269x [1.6133, 1.6600]` (`0/11`) | `85.21` | `1.2834x [1.2304, 1.3015]` (`0/11`) | `31.74` |
| `BASE_WARM` | `V4b_bmp_st_b9` | `53.65` | `1.6312x [1.6141, 1.7204]` (`0/11`) | `84.75` | `1.2790x [1.2232, 1.2969]` (`0/11`) | `31.10` |
| `BASE_WARM` | `V5a_k6_u64_b10` | `36.25` | `1.0847x [1.0632, 1.1246]` (`1/11`) | `78.19` | `1.1739x [1.1081, 1.2057]` (`0/11`) | `41.94` |
| `BASE_WARM` | `V5b_k6_u64_b9` | `36.48` | `1.1069x [1.0732, 1.1241]` (`1/11`) | `78.23` | `1.1848x [1.1637, 1.1893]` (`0/11`) | `41.75` |
| `BASE_COLD32` | `C0_shipped` | `33.11` | `1.0000x` | `67.08` | `1.0000x` | `33.97` |
| `BASE_COLD32` | `C1_u8_handover` | `32.10` | `0.9695x [0.9563, 0.9813]` (`11/11`) | `74.62` | `1.1054x [1.0948, 1.1559]` (`0/11`) | `42.52` |
| `BASE_COLD32` | `V4a_bmp_st_b10` | `53.33` | `1.6035x [1.5814, 1.6417]` (`0/11`) | `85.79` | `1.2811x [1.2402, 1.2954]` (`0/11`) | `32.46` |
| `BASE_COLD32` | `V4b_bmp_st_b9` | `53.63` | `1.6349x [1.6160, 1.6509]` (`0/11`) | `86.50` | `1.2766x [1.2617, 1.3020]` (`0/11`) | `32.87` |
| `BASE_COLD32` | `V5a_k6_u64_b10` | `35.86` | `1.0908x [1.0635, 1.1025]` (`0/11`) | `79.05` | `1.1717x [1.1475, 1.1786]` (`0/11`) | `43.20` |
| `BASE_COLD32` | `V5b_k6_u64_b9` | `36.45` | `1.1043x [1.0929, 1.1140]` (`0/11`) | `79.34` | `1.1729x [1.1434, 1.1885]` (`0/11`) | `42.89` |

- **Held-out guard corpora (`JCC32_WARM`, `S / S+M` paired median ratio vs `C0`):**
  - `text`: `C1` `0.963 / 0.991`, `V1` `2.881 / 1.936`, `V4a` `1.467 / 1.233`, `V4b` `1.515 / 1.245`, `V5a` `1.055 / 1.042`, `V5b` `1.109 / 1.068`.
  - `runs`: `C1` `0.985 / 0.992`, `V1` `2.090 / 1.325`, `V4a` `1.779 / 1.208`, `V4b` `1.930 / 1.249`, `V5a` `1.158 / 1.044`, `V5b` `1.401 / 1.128`.
  - `records`: `C1` `0.984 / 1.031`, `V1` `1.437 / 1.098`, `V4a` `1.688 / 1.170`, `V4b` `1.520 / 1.132`, `V5a` `1.214 / 1.082`, `V5b` `0.989 / 1.033`.
  - `random`: `C1` `0.979 / 1.033`, `V1` `1.460 / 1.178`, `V4a` `1.585 / 1.203`, `V4b` `1.479 / 1.183`, `V5a` `1.108 / 1.082`, `V5b` `0.990 / 1.041`.
  - `pattern`: `C1` `1.021 / 0.992`, `V1` `1.394 / 1.029`, `V4a` `1.545 / 1.034`, `V4b` `1.422 / 1.018`, `V5a` `1.300 / 1.015`, `V5b` `1.142 / 1.003`.
  - `onebyte`: `C1` `0.993 / 0.967`, `V1` `1.295 / 1.009`, `V4a` `1.622 / 1.068`, `V4b` `1.356 / 1.002`, `V5a` `1.433 / 1.049`, `V5b` `1.184 / 0.981`.

---

## 3. Final Verdicts Against Frozen Pre-Data Rules (§1.4)

| Rule | Criterion | Verdict | Exact Evidence |
| :--- | :--- | :--- | :--- |
| **Rule 0** | Exactness & Safety (`431` Wikidata + `6` guards + adversarial/malformed + safe scalar verifier) | **PASS** | `490/490` blocks (`20` `alpha==258`), `47,904,722` syms, `0` mismatches across all 9 arms in both `BASE_BMI2` and `JCC32_BMI2`. |
| **Rule 1** | Paid `S <= 0.900x C0` (CI `<= 0.930`) & Callgrind `S` `Ir <= 0.90x C0`, `random`/`records <= 1.030x` | **FALSIFIED** (all treatment arms) | Best treatment `S` on `wikidata_heldout`: `V5a = 1.085–1.099x` (`172.9M` vs `164.7M` `S` `Ir`), `V5b = 1.104–1.120x`, `V4b = 1.571–1.635x`, `V4a = 1.595–1.633x`, `V1 = 2.676–2.753x`. |
| **Rule 2** | Paid `S+M <= 0.850x C0` (CI `<= 0.880`) on held-out Wikidata & `<= 0.920x` on `text`, zero guard `> 1.030x`, handover `<= 0.50x` | **FALSIFIED** (all treatment arms) | Handover bytes pass (`0.425x` Wikidata, `0.402x` `text`), and `M` alone wins (`-1.0..-1.7 ms`, `-78.5% D1mr`), but paid `S+M` is `1.063–1.174x` (`V5a`), `1.065–1.185x` (`V5b`), `1.273–1.279x` (`V4b`), `1.281–1.290x` (`V4a`), `1.817–1.844x` (`V1`). |

### Reusable Capabilities & Proven Obstructions (Molecular Summary)
1. **Proven Obstruction 1 — Scalar-vs-64-wide-SIMD Work Conservation (`direct-bitmap-accumulator-huff-mtf`):** Shipped `runs::front_avx2` builds `(lit, one)` in `4.12M Ir` (`0.33 Ir/sym`, `~1.0 ms` on Wikidata half) via 64-wide AVX2 Pass-1 `prescan`. Lifting bitmap construction into the scalar Huffman loop (`V4a`/`V4b`) costs `+141M..+175M Ir` (`+11.4..+14.2 Ir/sym`, `34x–43x` more work/symbol) and `>= 18` live state values on 15 x86-64 GPRs, paying `+18..+19 ms` in `S` to save `~1.0 ms` in `M`. **Do not attempt to build MTF bitmaps inside scalar Huffman.**
2. **Proven Obstruction 2 — Strict `32 KiB` L1d Pareto Optimality of `(B=10, 4 B/entry, 4 KiB/table, K<=3)` (`rle2-run-collapsed-huff-lut`):** On canonical Wikidata (`38.5–40.2%` `RUNA`/`RUNB`, `3.73` active tables/blk), relaxing `K <= 3` to `K <= 10` at `B=10` has a hard information-theoretic ceiling of only **`-4.8%..-5.1%` fewer lookups** (`-6.8%` on `text`). Widening LUT entries from `32 bit` (`4 KiB`) to `64 bit` (`8 KiB`, `V5a`) captures `-5.9%` `A3` `Ir` (`134.5M` vs `142.9M`), **but** explodes `A3` L1d read misses `3.42x` (`253.8k -> 867.5k D1mr`) and `A2` build `2.42x`, losing `1.09–1.10x` vs `C0` (`1.12x` vs `C1`; `1.24x` on 6-table `records`). Shrinking to `B=9` (`4 KiB`, `V5b`) restores L1d misses (`249.8k`) but adds `+7.6–7.8%` lookups (`1.10–1.12x` slower). Tagging 3 variants into `4 KiB` `u32` (`V1`) incurs ~55% branch mispredictions (`2.68x` slower).
3. **Reusable Mechanism & Caveat:** `front_avx2_dense` (zero-prescan sequential `u8` MTF consumer with bijective `mtf_idx = s - 1 in 1..=255` eliminating `pos256`) cuts `M` `D1mr` by `-78.5%` and `DLm` by `-36.1%`, winning `M` by `3.5–5.4%` in `JCC32_BMI2` — useful **only** if a zero-extra-scalar-cost SIMD producer supplies `(lit, one, dense_lits)` (which scalar Huffman cannot). For **10 GB/s**, upstream `S+M` (`3.64 Ir/B`) should NOT spend further budget on single-cursor scalar LUT widening (`K > 3`) or scalar bitmap construction; real scanner leverage lies in **multi-block / multi-stream parallel scanning** (eliminating serial `S` via concurrent block workers) and **downstream BWT/RLE1/CRC work reduction** (`15.11 Ir/B`).
