# Direct-Compiled Combined Count-and-Spelling Operand (`combined-operand-direct-u8-decode`)

- **Investigation:** `decoder-composition--combined-operand-direct-u8-decode`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `fixed-window-combined-operand-direct-u8`
- **Base `origin/master`:** `b3770017298f3418def43242cd04c4d6223c5206` (includes `#3399` production `u8` `SymBuf` handover)
- **Frozen protocol commit:** `84f8fd37c` (Attempt 1), `4b81ecb41` (append-only Attempt 2 Rescue)
- **Confirmation pin:** `b572a809b9017b300bff0a01de9b4205746c3840`
- **Verdict:** **SCOPED STOP** (Rule 0 PASS; Attempt 1 and Attempt 2 Rescue both decisively fail frozen Rule 1 on `BASE` and `JCC-32B` across `wikidata`, `wikidata_x4`, and `text`, with airtight Callgrind + `diag-split` causal attribution; zero edits to repository `src/`, root `Cargo.toml`, or `bench/workstation-queue.txt`; zero i9 workstation spend).
- **Host / Evidence Boundary:** Local 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2`, `AVX`, `SSSE3`, `BMI1`, `BMI2`, `POPCNT`, `32 KiB` L1d, `256 KiB` L2, `45 MiB` L3), `rustc 1.99.1`, Valgrind Callgrind `3.22.0` (`I1=32 KiB 8-way`, `D1=32 KiB 8-way`, `LL=16 MiB 16-way`, `--branch-sim=yes`), `objdump -dC`. All wall/CPU timings are local VM diagnostics, **not** physical i9-10900K adoption evidence.

---

## 1. Summary

This investigation realised Persistent I's combined count-and-spelling operand (`45939f64a08db583b0d6ca61c4124495ac0c28cc:research/synthesis/operands/`) inside a fully paid, byte-exact bzip2 entropy scanner emitting directly into the production `#3399` `u8` `SymBuf` handover (`bytes: Vec<u8>` + sparse `pos256: Vec<u32>`).

**What succeeded (reusable constructions):**
1. **Zero-search canonical prefix-DFS direct compiler & single 2 KiB bank:** Dropping `population()` (using free `n = ck - start_ck` from inline `SymBuf` writes) eliminates 8-aligned count rounding so a **single 2 KiB `[u64; 256]` bank** fits 100% of active Wikidata/text books with `0.27%–0.52%` escapes, zero Pareto search, and zero heap maps (`std::map`). Treating `sym == 256` alongside `EOB` as an escape keeps every dictionary symbol strictly `u8`.
2. **Fast guarded compilation & exact synthetic fallback:** Starting ceiling probes at `h0 = min(max_l, 12)` with compact shape counting, `min_l >= 7` early reject, `book_sels >= 16`, and Kraft escape-mass `<= 2.0%` cut `text.bz2` build `Ir` `3.2×` (`31.15M -> 9.84M Ir` for `W=6`, `15.25M` for `W=7`) and brought uniform 8-bit `records` from `9.15×` (`78.1%` escapes) down to `1.014×` (`0/132` operand books). Persistent I's 88-symbol 307-token synthetic counterexample compiles automatically at `H=8, 227` tokens (`W=7`) and `H=9, 146` tokens (`W=6`) and passes exhaustive verification.
3. **Zero-spill, zero-`vzeroupper` AVX+BMI2 leaf (`decode_groups_leaf`):** Switching `ssse3,bmi2` to `avx,bmi2` (128-bit VEX `vpshufb`/`vmovd` only, no 256-bit YMM) and hoisting cold flushes/escapes out of the leaf eliminated every hot-loop stack spill and every `vzeroupper` (`0` in both `BASE` and `JCC-32B`, `292–317` instructions total, `16` `vpshufb` per 8-tile group).

**Why the mechanism fails decisively (scoped obstruction):**
1. **Inline combined-operand decoding is `1.59–1.64×` slower than matched production `S0_stock_u8` (`B=10 K<=3` BMI2) on `wikidata` and `wikidata_x4`, and `1.55–1.60×` slower on `text` (`0/11` wins in both `BASE` and `JCC-32B`), even after cutting L1d read misses `5.6×` (`R2_w6`):**
   - `diag-split` (`n=11` paired `CLOCK_THREAD_CPUTIME_ID`) on `wikidata.bz2` (`64.87 ms` `S0_stock_u8`):
     - Pure zero-spelling `vpshufb` recurrence (`next` + `give`) is fast: **`16.84 ms` (`0.260×` full `S0`)** at `W=7` and **`19.52 ms` (`0.301×`)** at `W=6`.
     - Direct compilation still costs **`26.00 ms` (`4.64×` `S0` build, `40.1%` of full `S0`)** at `W=7` and **`18.98 ms` (`3.39×`, `29.3%`)** at `W=6`.
     - **Spelling + selector-boundary cut replay + escapes alone cost `63.46 ms` (`0.978×` full `S0`) at `W=7` and `67.83 ms` (`1.046×` full `S0`) at `W=6`** (and `1.186×` / `1.231×` full `S0` on `text.bz2`).
   - Deterministic Callgrind (`D1=32 KiB 8-way`) proves this is **not** a cache artefact: shrinking `W=7` (`10.5 KiB/book`) to `W=6` (`6.5 KiB/book`) slashed `wikidata.bz2` `D1mr` by **`4.52×`** (`5.74M -> 1.27M`) and `text.bz2` `D1mr` by **`5.51×`** (`4.37M -> 794k`), yet `R2_w6_ov1_leaf` remained `1.59–1.61×` slower than `S0_stock_u8` because the combined-operand spelling path executes **`2.02–2.18×` more instructions (`678M–731M` vs `335.7M Ir` on `wikidata`)**, **`3.40–3.60×` more loads (`129M–137M` vs `38.0M Dr`)**, and **`1.82–1.93×` more stores** than `S0_stock_u8`'s single-load `B=10 K<=3` 4 KiB LUT.
   - Per tile (`~1.85` symbols at `W=7`), the 3-indirection spelling step (`give -> bank[tok] -> low[s] -> perm[lo + rel]` + `u64` store) plus 1-in-9 selector-run boundary-cut replay (`63.5M–67.5M Ir`, `~9.3%` of total on `wikidata`; `14.5–15.3%` on `text`) intrinsically costs more instructions and loads than direct canonical prefix-table decoding (`S0_stock_u8`: `13.4 Ir/sym`, `1.52 Dr/sym` end-to-end on `wikidata`).
2. **Split scanner/worker delivery is strictly dominated post-#3399:**
   - With production `#3399` (`u8` `SymBuf`), `wikidata.bz2` already hands over **`24,978,868 B` (`23.82 MiB`, `pos256 = 0`)** of decoded symbols.
   - Persistent I's `(enters, tokens)` 2-byte-per-tile receipt stream requires **`27,083,676 B` (`1.084×` `SymBuf`)** at `W=7` and **`31,597,622 B` (`1.265×` `SymBuf`)** at `W=6` *before* per-block tables, escapes, or selector-run metadata (`1.034×` / `1.206×` on `text.bz2`).
   - Meanwhile, worker-side spelling + cut replay alone consumes `~0.98×–1.19×` of a full `S0_stock_u8` decode in CPU, and the production block-parallel pool (`src/pooled.rs`) already eliminates the serial scanner bottleneck by decoding whole blocks independently in parallel without an intermediate receipt stream.

---

## 2. Rule 0 Verification & Disassembly Audit (`b572a809b`)

Both `BASE` and `JCC-32B` binaries (`results/verify_base.txt`, `results/verify_jcc.txt`, diff empty) passed 100% of Rule 0 checks:

| Check | Scope | Result |
|---|---|---|
| Synthetic counterexample | Persistent I's 88-symbol 307-token codebook (`depths 1..9: [0,3,0,0,0,3,0,22,60]`, EOB len 8) | **PASS**: `W7_ov1` (`H=8, tok=227, 4,096` checks), `W7_noov` (`H=8, tok=227, 3,968`), `W6_ov1` (`H=9, tok=146, 5,632`), `W6_noov` (`H=8, tok=109, 704`) |
| Exhaustive `(a, s, key)` self-checks | All 7 corpora (every used codebook × 4 table configs) | **PASS**: **`27,732,928`** exact checks (`21,709,312` on `wikidata`, `3,131,520` on `text`, `1,897,664` on `random`, `773,056` on `records`, `143,616` on `pattern`, `76,032` on `runs`, `1,728` on `onebyte`) |
| `SymBuf` + `bit_pos` parity | All 4 arms (`S0`, `C1`, `R1`, `R2`) vs `mibz2::block::read_item` | **PASS**: `0` mismatches across `547` blocks / `70,848,982` symbols (`wikidata`: `431` blocks, `24,978,868` syms, FNV-1a hash `5daf1282c9f0dee0`) |
| End-to-end byte + CRC parity | Operand scan -> `mibz2::decode_block` -> block & stream CRC | **PASS**: byte-exact on `onebyte`, `pattern`, `runs`, `text`, `wikidata` |
| Malformed-input `ErrorKind` parity | 10 cases (empty, short/bad magic, bad block magic, truncated header/payload, randomised bit, bad `orig_ptr`) across all 4 arms | **PASS**: `10/10` exact `ErrorKind` parity |

**Disassembly audit (`results/objdump_audit.txt`, `objdump -dC`):**

| Function | Build | Insns | `vzeroupper` | `vpshufb` | `%rsp` refs (prologue/args only) |
|---|---|---:|---:|---:|---:|
| `FastOperandTable<7, 256>::decode_groups_leaf` | `BASE` / `JCC-32B` | `292` / `307` | **`0` / `0`** | `16` / `16` | `10` / `10` (`0` loop spills) |
| `FastOperandTable<6, 128>::decode_groups_leaf` | `BASE` / `JCC-32B` | `317` / `316` | **`0` / `0`** | `16` / `16` | `10` / `10` (`0` loop spills) |
| `FastOperandTable<7, 256>::diag_recurrence_only_leaf` | `BASE` / `JCC-32B` | `116` / `116` | **`0` / `0`** | `16` / `16` | `0` / `0` |
| `FastOperandTable<6, 128>::diag_recurrence_only_leaf` | `BASE` / `JCC-32B` | `116` / `116` | **`0` / `0`** | `16` / `16` | `0` / `0` |

---

## 3. Confirmation Timings (`n = 11` Paired Alternating Rounds, `CLOCK_THREAD_CPUTIME_ID`)

All arms are fully paid (header parse + table build + execution + escapes + fallback -> `SymBuf`), executed in rotating order per round inside one binary (`results/bench_scan_base_n11.txt`, `results/bench_scan_jcc_n11.txt`). Frozen Rule 1 gate: `<= 0.850x` on `wikidata` / `wikidata_x4` (`>= 9/11` wins in both `BASE` and `JCC-32B`) and `<= 1.030x` on all guards.

### 3.1 `BASE` Build (`b572a809b`, Local 2-vCPU Xeon VM Diagnostic)

| Corpus | `S0_stock_u8` (ms) | `C1_w7_ov1_pshufb` vs `S0` [CI] (wins) | `R1_w7_ov1_leaf` vs `S0` [CI] (wins) | `R2_w6_ov1_leaf` vs `S0` [CI] (wins) |
|---|---:|---|---|---|
| **`wikidata`** | `65.646` | `1.6659x` `[1.6360, 1.6781]` (`0/11`) | **`1.6267x`** `[1.6017, 1.6472]` (`0/11`) | **`1.6099x`** `[1.6007, 1.6256]` (`0/11`) |
| **`wikidata_x4`** | `263.847` | `1.6648x` `[1.5824, 1.6961]` (`0/11`) | **`1.6370x`** `[1.5290, 1.7286]` (`0/11`) | **`1.6341x`** `[1.5731, 1.6535]` (`0/11`) |
| `text` | `28.456` | `1.5040x` `[1.4913, 1.5113]` (`0/11`) | `1.5609x` `[1.5459, 1.6392]` (`0/11`) | `1.6014x` `[1.5894, 1.6079]` (`0/11`) |
| `runs` | `0.521` | `5.2274x` `[5.1577, 5.4910]` (`0/11`) | `1.2468x` `[1.1851, 1.3272]` (`0/11`) | `1.2096x` `[1.1619, 1.2750]` (`0/11`) |
| `records` | `82.844` | `9.1545x` `[8.9198, 9.3264]` (`0/11`) | `1.0136x` `[0.9815, 1.0291]` (`4/11`) | `1.0184x` `[0.9849, 1.0299]` (`2/11`) |
| `random` | `67.124` | `1.8896x` `[1.8206, 2.0327]` (`0/11`) | `1.2924x` `[1.2740, 1.5577]` (`0/11`) | `1.3595x` `[1.3433, 1.4560]` (`0/11`) |
| `pattern` | `0.166` | `1.0126x` `[0.8951, 1.2221]` (`4/11`) | `0.9951x` `[0.8815, 1.0361]` (`6/11`) | `1.0005x` `[0.8532, 1.2121]` (`5/11`) |
| `onebyte` | `0.125` | `0.9990x` `[0.8212, 1.0458]` (`6/11`) | `0.9996x` `[0.8176, 1.0424]` (`6/11`) | `1.0064x` `[0.8908, 1.2219]` (`5/11`) |

### 3.2 `JCC-32B` Build (`-x86-align-branch-boundary=32 -x86-align-branch=jcc+fused+jmp`, `b572a809b`)

| Corpus | `S0_stock_u8` (ms) | `C1_w7_ov1_pshufb` vs `S0` [CI] (wins) | `R1_w7_ov1_leaf` vs `S0` [CI] (wins) | `R2_w6_ov1_leaf` vs `S0` [CI] (wins) |
|---|---:|---|---|---|
| **`wikidata`** | `63.079` | `1.6099x` `[1.5990, 1.6232]` (`0/11`) | **`1.5860x`** `[1.5674, 1.6046]` (`0/11`) | **`1.5879x`** `[1.5650, 1.5951]` (`0/11`) |
| **`wikidata_x4`** | `252.092` | `1.6237x` `[1.6074, 1.6494]` (`0/11`) | **`1.5970x`** `[1.5675, 1.6106]` (`0/11`) | **`1.6009x`** `[1.5839, 1.6122]` (`0/11`) |
| `text` | `27.578` | `1.4813x` `[1.4710, 1.5138]` (`0/11`) | `1.5513x` `[1.5163, 1.5775]` (`0/11`) | `1.5969x` `[1.5572, 1.6326]` (`0/11`) |
| `runs` | `0.497` | `5.0481x` `[4.7653, 5.4309]` (`0/11`) | `1.2930x` `[1.1267, 1.3514]` (`0/11`) | `1.2104x` `[1.1751, 1.3368]` (`0/11`) |
| `records` | `81.896` | `8.5031x` `[8.4127, 8.5709]` (`0/11`) | `1.0135x` `[1.0019, 1.0201]` (`0/11`) | `1.0193x` `[1.0092, 1.0957]` (`0/11`) |
| `random` | `65.697` | `1.8012x` `[1.7778, 1.8268]` (`0/11`) | `1.2730x` `[1.2596, 1.3161]` (`0/11`) | `1.3376x` `[1.3159, 1.3423]` (`0/11`) |
| `pattern` | `0.140` | `1.0015x` `[0.8401, 1.4542]` (`5/11`) | `0.9694x` `[0.8138, 1.0079]` (`8/11`) | `0.9957x` `[0.7749, 1.1997]` (`6/11`) |
| `onebyte` | `0.097` | `1.0016x` `[0.9496, 1.3147]` (`4/11`) | `1.0194x` `[0.9982, 1.2516]` (`2/11`) | `1.0049x` `[0.9508, 1.1492]` (`2/11`) |

*(Note: Attempt 1 screen on `84f8fd37c` also tested `C2_w7_ov1_scalar_give` `1.75x`, `C3_w7_noov` `1.79x`, `C4_w6_ov1` `1.78x`, and `C5_w6_noov` `1.86x` on `wikidata`; all were strictly slower than `C1_w7_ov1_pshufb`.)*

---

## 4. Causal Attribution: `diag-split` & Deterministic Callgrind (`b572a809b`)

### 4.1 Phase Decomposition & Post-#3399 Receipt Accounting (`results/diag_split_base.txt`, `n=11`)

| Component | `wikidata.bz2` (ms) | `%` / `×` of full `S0` | `text.bz2` (ms) | `%` / `×` of full `S0` |
|---|---:|---:|---:|---:|
| `full_S0_stock_u8` | `64.870` | `1.000×` | `28.839` | `1.000×` |
| `full_R1_w7_ov1_leaf` | `106.301` | `1.639×` | `44.650` | `1.548×` |
| `full_R2_w6_ov1_leaf` | `106.334` | `1.639×` | `45.971` | `1.594×` |
| `build_S0` (pure `Huff::build_into`) | `5.606` | `8.6%` (`1.00×`) | `0.918` | `3.2%` (`1.00×`) |
| `build_R1` (`W=7` + fallback) | `26.003` | `40.1%` (`4.64×` `build_S0`) | `3.849` | `13.3%` (`4.19×` `build_S0`) |
| `build_R2` (`W=6` + fallback) | `18.983` | `29.3%` (`3.39×` `build_S0`) | `2.724` | `9.4%` (`2.97×` `build_S0`) |
| `recurrence_only_W7` (pure `vpshufb` `next`+`give`, 0 spelling) | `16.836` | **`0.260×`** | `6.603` | **`0.229×`** |
| `recurrence_only_W6` (pure `vpshufb` `next`+`give`, 0 spelling) | `19.521` | **`0.301×`** | `7.745` | **`0.269×`** |
| `implied_R1_spell+cut+esc` (`full_R1 - build_R1 - rec_W7`) | `63.462` | **`0.978×`** | `34.198` | **`1.186×`** |
| `implied_R2_spell+cut+esc` (`full_R2 - build_R2 - rec_W6`) | `67.830` | **`1.046×`** | `35.502` | **`1.231×`** |

**Receipt volume vs production `#3399` `u8` `SymBuf`:**
- `wikidata.bz2` (`431` blocks, `24,978,868` syms, `pos256 = 0`, `94,792,865` payload bits):
  - `SymBuf`: **`24,978,868 B`** (`23.82 MiB`)
  - `W=7` 2-byte `(enters, tokens)` receipt alone: **`27,083,676 B` (`1.084×` `SymBuf`)**
  - `W=6` 2-byte `(enters, tokens)` receipt alone: **`31,597,622 B` (`1.265×` `SymBuf`)**
- `text.bz2` (`30` blocks, `10,536,709` syms, `pos256 = 0`, `38,117,576` payload bits):
  - `SymBuf`: **`10,536,709 B`** (`10.05 MiB`)
  - `W=7` 2-byte receipt: **`10,890,736 B` (`1.034×` `SymBuf`)**
  - `W=6` 2-byte receipt: **`12,705,860 B` (`1.206×` `SymBuf`)**

### 4.2 Deterministic Callgrind (`I1=D1=32 KiB 8-way`, `LL=16 MiB 16-way`, `--branch-sim=yes`, `results/callgrind_summary.txt`)

| Corpus | Arm | `Ir` (vs `S0`) | `Dr` (vs `S0`) | `Dw` (vs `S0`) | `D1mr` (vs `S0`) | `Bcm` (vs `S0`) |
|---|---|---:|---:|---:|---:|---:|
| **`wikidata`** | `S0_stock_u8` | `335.67M` (`1.00×`) | `37.99M` (`1.00×`) | `27.77M` (`1.00×`) | `520.4k` (`1.00×`) | `1.167M` (`1.00×`) |
| **`wikidata`** | `C1_w7_ov1_pshufb` | `761.50M` (`2.27×`) | `154.58M` (`4.07×`) | `90.19M` (`3.25×`) | `5,742.4k` (`11.03×`) | `2.624M` (`2.25×`) |
| **`wikidata`** | `R1_w7_ov1_leaf` | `678.11M` (`2.02×`) | `129.09M` (`3.40×`) | `53.64M` (`1.93×`) | `3,879.3k` (`7.45×`) | `2.281M` (`1.95×`) |
| **`wikidata`** | `R2_w6_ov1_leaf` | `731.10M` (`2.18×`) | `136.84M` (`3.60×`) | `50.40M` (`1.82×`) | **`1,270.9k` (`2.44×`)** | `2.110M` (`1.81×`) |
| `text` | `S0_stock_u8` | `141.93M` (`1.00×`) | `17.28M` (`1.00×`) | `13.04M` (`1.00×`) | `247.9k` (`1.00×`) | `549.1k` (`1.00×`) |
| `text` | `C1_w7_ov1_pshufb` | `295.43M` (`2.08×`) | `62.33M` (`3.61×`) | `35.84M` (`2.75×`) | `4,370.4k` (`17.63×`) | `970.4k` (`1.77×`) |
| `text` | `R1_w7_ov1_leaf` | `280.04M` (`1.97×`) | `57.99M` (`3.36×`) | `23.42M` (`1.80×`) | `2,767.8k` (`11.17×`) | `864.5k` (`1.57×`) |
| `text` | `R2_w6_ov1_leaf` | `312.42M` (`2.20×`) | `62.07M` (`3.59×`) | `23.67M` (`1.81×`) | **`793.7k` (`3.20×`)** | `812.6k` (`1.48×`) |

**Key Callgrind breakdown on `wikidata.bz2` (`R1_w7_ov1_leaf` `678.11M Ir` vs `S0_stock_u8` `335.67M Ir`):**
- `decode_groups_leaf` (including inlined intrinsics/stores): `~382.9M Ir` (`56.5%` of total — **already `1.14×` of all of `S0_stock_u8`**!).
- `build_from_lens` (+ closure): `116.0M Ir` (`17.1%` of total vs `17.7M Ir` for `S0`'s `Huff::build_into` + `fill_lut`).
- `replay_boundary_group` (exact 50-symbol selector-run cut replay): `63.5M Ir` (`9.4%` of total; `313.5k` branch mispredicts).
- Outer loop + escape + fallback dispatch: `~115.7M Ir` (`17.0%`).

---

## 5. Reproduction

```bash
cd research/composition-probes/combined-operand-direct-u8-decode
cargo build --release -j 1
./target/release/combined-operand-direct-u8-decode verify /path/to/corpora
./target/release/combined-operand-direct-u8-decode census /path/to/corpora
./target/release/combined-operand-direct-u8-decode diag-split /path/to/corpora/wikidata.bz2 11
./target/release/combined-operand-direct-u8-decode bench-scan /path/to/corpora --rounds 11
```

Raw confirmation logs for `BASE`, `JCC-32B`, `verify`, `objdump_audit`, `census`, `diag-split`, and Callgrind are archived in `results/`.
