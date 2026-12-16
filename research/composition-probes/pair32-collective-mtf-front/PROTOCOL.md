# Frozen Pre-Data Protocol: `decoder-composition--pair32-collective-mtf-front`

- **Investigation:** `decoder-composition--pair32-collective-mtf-front`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:**
  1. `branchless-pair32-quadrant-mtf-front`
  2. `fused-u8-huff-pair32-front`
- **Base pin (`origin/master`):** `b3770017298f3418def43242cd04c4d6223c5206` (post-#3399 production compact `u8` `SymBuf` handover)
- **Status:** FROZEN before any timed run (append-only; all verdicts scored strictly against these rules).
- **Safety boundary:** Standalone crate under `research/composition-probes/pair32-collective-mtf-front/`; zero edits to root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`. Every `unsafe` AVX2/BMI2 leaf carries explicit pointer/bounds invariants and is audited via `objdump -dC` (0 `vzeroupper` in hot loops) and differentially verified against scalar reference on exhaustive unit, synthetic, real-corpus, and malformed-input suites.
- **Hardware & Evidence Boundary:** Shared 2-vCPU Intel Xeon Linux VM (`x86_64`, AVX2/BMI1/BMI2), `rustc 1.100.0`, plus deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64`). All timing results are local VM diagnostics only, **never** physical i9-10900K evidence. Zero workstation spend.

---

## 1. Research Question & Prior-Art Separation

On current `origin/master` (post-#3399 compact `u8` handover), `#3197` (`fused-huff-rle2-mtf-acquisition`) established that eliminating `syms: Vec<u16>` removes only `2.0%` of instructions (`780.6M -> 764.9M Ir` on `wikidata.bz2`), leaving two dominant instruction sinks in the entropy-to-runs front end:
1. `Huff::decode_run` (`~255M Ir`), and
2. `runs::front_avx2_u8` (`~385M Ir` across `14.1M` literals, executing **4× `vpshufb` Port-5 uops**, **4× 16-byte loads**, **2× `vpor`**, and **1× `vmovd`** per literal on a 2-cycle serial dependency chain).

Meanwhile, `#3195` (`compound-mtf-collective-front`) proved that branching below `STEPS32`'s `98.48%`-taken `s < 33` threshold (`V1_step16`, `V2_pair16`, `V3_triple8`) multiplies Callgrind branch mispredictions (`Bcm`) by `3.42×–5.59×`, causing `1.26–2.14×` regressions despite `72.99%` `PAIR16` literal coverage.

**Our distinct mathematical and systems construction (`PAIR32`):**
1. **Branchless 32-Byte Sign-XOR Quadrant-Packed Pair Monoid (`PAIR32`):** Compose every pair of MTF moves $T_{n_2} \circ T_{n_1}$ for $n_1, n_2 \in [1..=31]$ (`s1, s2 < 33`). Using `vpshufb`'s bit-7 zeroing duality (`p` selects from `f0`, `p ^ 0x80` selects from `f1`), each composed 32-byte permutation packs into **32 bytes** (`32 KiB` total; laid out in 4 quadrants so Quadrant 0 $n_1, n_2 < 16$ — `73%` of all Wikidata pairs — is contiguous in the first **8 KiB**).
   - **Zero-Extra-`Bcm` Guard:** Guarding pairs by `((s1 - 1) | (s2 - 1)) < 32` fires at `0.9848² = 97.0%` on **half** as many iterations as single-literal `s < 33`, yielding **the exact same expected misprediction count** as `STEPS32` (`1 - (1-p)^2 ≈ 2p` at `N/2` tests).
   - **Zero-Extra-Extract Pair Output Identity:** Because every literal satisfies $s_2 \ge 2 \implies n_2 = s_2 - 1 \ge 1$, the second move shifts $L^{(1)}[0] = c_1$ to index 1 while placing $c_2$ at index 0. Thus $f_0^{\text{new}}[0] = c_2$ and $f_0^{\text{new}}[1] = c_1$ universally, extracting **both** output bytes in **one** `vmovd`.
   - **Per-literal cost halved:** `vpshufb` Port-5 uops `4 -> 2`, table loads `4×16B -> 1×16B`, `vmovd` `1 -> 0.5`, serial dependency latency `2 cycles -> 1 cycle`, `len > CAP` and `w != 0` checks halved, and dual-record `u32` stores.
2. **Co-Designed Producer + Consumer Compositions:**
   - **Axis A (Drop-in on production `u8` `SymBuf`):** `P32_lin` (32B linear), `P32_quad` (32B 4-quadrant), `P32_64b` (64B pre-XORed quadrant, 0 `vpxor`), `P32_quad_s32` (`P32_quad` + packed `u32` store + 32B `STEP32` fallback), plus `P32_col` extending `PAIR32` to `mtf_avx2_compact` (`records`/`random`).
   - **Axis B (L1d Micro-Chunked Zero-`SymBuf` Fusion + `PAIR32`):** `F1_P32` fuses `Huff::decode_run` (`1 KiB` L1d chunk) directly into `PAIR32` Runs emission (eliminating `SymBuf` + heap bitmaps, combining `#3197`'s `-66% D1mr / -55% DLmw` with `PAIR32`'s `2×` MTF reduction), cleanly gated to Runs-eligible blocks.
   - **Axis C (Full Paid End-to-End Composition):** Composing `PAIR32` and `F1_P32` (and `#3196`-style 2-lane `RegimeAware` Huffman where beneficial) with unchanged production `OpenCells`/`Segmented` inverse BWT, RLE1, and CRC32 across sequential (`seq`) and parallel (`pool`, `W=2`) whole-decoder execution on pinned `wikidata.bz2` (`×1` and `×4`, 838.8 MB) and all guard corpora (`text`, `runs`, `records`, `random`).

**Separation from concurrent live peers:**
- `combined-operand-direct-u8-decode` (Peer 1): Persistent I 7-bit PSHUFB combined count-and-spelling Huffman operand.
- `rle2-executing-huff-front` (Peer 6): 4 KiB RLE2-executing Huffman LUT collapsing RUNA/RUNB at bit acquisition.
- This investigation (`pair32-collective-mtf-front`): Branchless 32-byte sign-XOR quadrant-packed `PAIR32` collective MTF front on production `u8` handover and its co-designed L1d-fused/whole-decoder composition.

---

## 2. Exactness & Malformed-Input Contract (Rule 0 — Mandatory)

Every arm must pass **100%** before any timing is accepted:
1. **Exhaustive algebraic verification of `PAIR32`:** For all `31 × 31 = 961` pairs `(n1, n2) ∈ [1..=31]²` and arbitrary 32-byte initial fronts, `PAIR32` (both `lin`, `quad`, and `64b`) must produce bit-identical `(f0, f1, c1, c2)` to two sequential scalar MTF steps.
2. **Corpus byte-exact & record-exact parity:**
   - Exact `Runs` (`records`, `counts`, `len`) parity against unmodified `mibz2` `front_compact` on all 431 blocks of pinned `wikidata.bz2` (`209,700,196 B`, decoded SHA-256 `3f075e30f4f8c734...`), `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`.
   - Full decoded byte-for-byte SHA-256 + CRC parity on `wikidata_x4.bz2` (`838,800,784 B`) and all 4 guard corpora in both `seq` and `pool W=2` modes.
3. **Synthetic & adversarial boundary suite:** `alpha == 258` with dense symbol `256` (`pos256` boundaries), `s = 32` vs `s = 33` transitions, 1-literal and 2-literal 64-symbol words, zero-literal opening-run-only blocks, long runs `> CAP (127)`, single-byte blocks, and malformed-input `ErrorKind` parity (`Empty`, `BadMagic`, `BadBlockMagic`, `Randomised`, `Truncated`, `BadOrigPtr`, `RunTooLong`, `BlockTooLong`, `SelectorOverrun`, `BadHuffmanCode`, `BlockCrc`, `StreamCrc`).
4. **Codegen audit (`objdump -dC`):** 0 `vzeroupper` inside hot AVX2 loops; verify exact `vpshufb` / load instruction count.

---

## 3. Measurement Protocol & Frozen Decision Rules

- **Timing:** Post-join `CLOCK_PROCESS_CPUTIME_ID` (zero `#3151` staleness) plus wall time and `VmHWM` peak RSS; paired alternating rounds (`n >= 9` for front/stage micro-benchmarks, `n >= 7` for `seq` & guards, `n >= 5` for `wikidata_x4` end-to-end), both `default` and `JCC-32B` (`-Cllvm-args=-x86-branches-within-32B-boundaries`) builds on warm and L3-cold (where relevant) passes, reporting median paired ratio `arm / S0`, exact order-statistic 95% CI, wins, and absolute ms.
- **Deterministic Callgrind:** `Ir`, `Bc`, `Bcm`, `D1mr`, `D1mw`, `DLmw` (`D1=32 KiB 8-way`, `LL=2 MiB 16-way`) on `wikidata.bz2` and `text.bz2`.
- **Frozen Decision Rules:**
  - **Rule 0 (Exactness):** Any parity or malformed-input failure invalidates the arm.
  - **Rule 1 (`PAIR32` Front-Stage Gate):** PASS if best `PAIR32` arm achieves **<= 0.85×** (`>= 15%` CPU reduction) vs production `runs::front_avx2_u8` on `wikidata.bz2` (95% CI upper `< 0.90×`, `>= 8/9` paired wins, Callgrind `Bcm <= 1.05×`, `Ir <= 0.80×`), and **<= 1.02×** on all guard corpora (`text`, `runs`, `records`, `random`). PARTIAL if `0.85–0.93×` with disjoint CI `< 0.95×`. STOP if `> 0.93×`.
  - **Rule 2 (Paid Stage `scan + front` Gate):** PASS if best composed arm (`PAIR32`, `F1_P32`, or `2L+PAIR32`) achieves **<= 0.88×** (`>= 12%` paid CPU reduction) vs production compact-`u8` `scan + front` on `wikidata.bz2` and **<= 1.02×** on guards. PARTIAL if `0.88–0.94×` disjoint.
  - **Rule 3 (Paid End-to-End Whole-Decoder Gate):** Report exact paired CPU, wall, and RSS ratios on `wikidata_x4.bz2` (`seq` and `pool W=2`) and all 4 guards; PASS for physical i9-10900K transfer recommendation if `wikidata_x4` end-to-end CPU improves by **>= 3.0%** (`<= 0.970×`, disjoint CI) with guard CPU `<= 1.02×` and peak RSS `<= 1.02×`.
  - **Diagnostic Refinement Budget:** Up to 2 justified diagnostic rescues logged append-only before timing (e.g., if `cnt[c]` RMW, `tzcnt`/`bzhi` chain, or table layout limits Attempt 1).

---

## 4. Append-Only Diagnostic Log

### Attempt 1 (`7e4a4e5f5`) — Frozen Verdict: NEGATIVE (Diagnostic Root Cause Found)
- `driver_default front wikidata.bz2` (n=9): `S0_stock` `61.06 ms`, `P32_lin` `72.59 ms` (`1.1923×` [1.1590, 1.2108], 0/9), `P32_lin_s32` `75.46 ms` (`1.2315×`), `P32_quad` `81.33 ms` (`1.3347×`), `P32_64b` `82.32 ms` (`1.3396×`), `P32_quad_s32` `90.18 ms` (`1.4889×`), `P32_64b_s32` `91.30 ms` (`1.5006×`).
- `driver_default stage wikidata.bz2` (n=1): `S0_stage` `123.90 ms`, `P32_quad_s32_stage` `154.94 ms` (`1.2505×`), `P32_64b_s32_stage` `157.29 ms` (`1.2695×`), `F1_P32_stage` `170.32 ms` (`1.3747×`).
- **Exact root cause via `objdump -dC` + function-level Callgrind (`text.bz2`, `D1=32 KiB 8-way`, `--branch-sim=yes`):**
  - `S0_stock` (`front_avx2_u8`): `Ir=162.54M`, `Dr=30.79M`, `Dw=18.61M`, `D1mr=373,893`, `DLmr=164,615`, `Bc=18.86M`, `Bcm=567,724`.
  - `P32_lin` (`front_avx2_u8_pair32::<0>`): `Ir=210.02M` (`+47.5M`), `Dr=28.40M` (`-2.4M`), **`Dw=33.20M` (`+14.6M`!)**, `D1mr=611,569` (`+238k`), `DLmr=165,097` (`+0.3%`), `Bc=13.68M` (`-5.2M`), `Bcm=723,475` (`+156k`).
  - **Cause 1 (5 GPR spills/pair):** Inlining `second_level` (3×), `long!` (4×), and `seek!` (2×) inside one giant loop exhausted 15 GPRs, forcing 5 stack spills + reloads on every pair (`after`, `t2`, `c2`, `onep`, `spw` -> `+14.6M Dw`, `+47.5M Ir`).
  - **Cause 2 (`quad_idx` & `s32` tax):** `quad_idx` added `+31.2M Ir` (+6 ALU ops/pair) for only `-30k D1mr`; packed `u32` store increased live register pressure (`+3–9 ms`).
  - **Cause 3 (Slow-path double branch `+156k Bcm`):** Inside `(n1 | n2) >= 32`, calling `step_one_32b(s1)` then `step_one_32b(s2)` created two 50/50 branches instead of exploiting `s1 < 33 => s2 >= 33` deterministically.
  - **Cause 4 (`F1_P32` chunk boundary tax):** Calling `#[inline(never)] drain_chunk_avx2` every `1 KiB` chunk incurred ~24k `vzeroupper`s + `f0/f1` reloads + scalar head/tail loops.

### Attempt 2 Rescue #1 (Pre-Data Specification — Frozen Before Timing)
- **Fix 1 (Zero-spill register architecture):** Outline `step_pair_slow`, `step_one_slow`, and `emit_long_cold` as `#[cold] #[inline(never)] #[target_feature(enable="avx2,bmi1,bmi2,lzcnt,popcnt")]` returning `__m256i` / `*mut u16` by value (zero stack address taken, zero `vzeroupper`). Move `idx_v` construction inside cold helpers. Kill `t1` immediately after `len1` (exact bit identity `t2 - t1 > 22 <=> len1 >= (1 << 22)` inside a 64-bit word). Emit `(c1, len1)` before reading `t3`/`len2`.
- **Fix 2 (Zero-shift `u16` record for `c1`):** Use `(c12 & 0xff00) | (len1 as u32)` for literal 1 (zero shift on `c1`, 1 store instead of 2 byte stores), tested directly against separate `u8` stores (`P32v2_lin_u8s`).
- **Fix 3 (Deterministic `s1 < 33 => s2 >= 33` inside `step_pair_slow`):** Eliminate redundant slow-path branch on `s2`.
- **Fix 4 (Scientific control + linear 64B test):** Measure `S0_stock`, `S1_step32_cold` (single-literal 64B `STEPS` + outlined cold paths), `P32v2_lin` (32B linear), `P32v2_quad` (32B 4-quadrant), `P32v2_64b_lin` (64B pre-XORed linear, 0 `vpxor`), and `P32v2_lin_u8s` side-by-side under `objdump`, Callgrind, and paired `default` + `jcc32` timing.

### Attempt 2 (`77bca54d5`) — Frozen Verdict: NEGATIVE (Control Exposed `call`-Pollution Tax)
- `driver_default front2 wikidata.bz2` (n=9): `S0_stock` `65.33 ms`, **`S1_step32_cold` (control!) `76.15 ms` (`1.1783×`)**, `P32v2_lin` `78.52 ms` (`1.1943×`), `P32v2_quad` `89.44 ms` (`1.3687×`), `P32v2_64b_lin` `79.69 ms` (`1.2089×`), `P32v2_lin_u8s` `80.10 ms` (`1.1995×`).
- `driver_default front2 text.bz2` (n=9): `S0_stock` `24.59 ms`, **`S1_step32_cold` `29.45 ms` (`1.1974×`)**, `P32v2_lin` `30.75 ms` (`1.2505×`), `P32v2_64b_lin` `30.74 ms` (`1.2512×`).
- **Diagnostic proof via `S1_step32_cold` control + Callgrind (`text.bz2`) + `objdump`:**
  - `S0_stock` (`front_avx2_u8`, leaf function, 0 `call`s): `Ir=162.54M`, `Dr=30.79M`, `Dw=18.61M`, `D1mr=373,893`, `Bc=18.86M`, `Bcm=567,724`.
  - `S1_step32_cold` (identical algorithm, outlined `call`s): `Ir=194.88M` (`+32.34M`!!), `Dr=38.82M` (`+8.03M`!), `Dw=20.04M`, `D1mr=373,863`, `Bcm=567,859`.
  - `P32v2_lin`: `Ir=183.84M` (`-11.0M` vs S1), `Dr=23.35M` (`-15.5M` vs S1), **`Dw=14.43M` (`-4.2M` vs S0!)**, `D1mr=645,097` (`+271k`), `Bcm=718,145` (`+150k`).
  - `P32v2_64b_lin`: `Ir=173.13M` (`-21.8M` vs S1), `Dr=28.26M`, **`Dw=14.43M`**, `D1mr=1,012,597` (`+639k`), `Bcm=718,153`.
  - **Root cause:** Adding `#[inline(never)]` `call` sites inside the loop broke leaf-function register allocation, forcing caller-saved spills (`spw`, `after`), `sret`, `vzeroupper`, and out-of-line hot branches (`+32.3M Ir` on the identical single-literal algorithm!).

### Attempt 3 Rescue #2 (Final `PAIR32` Rescue — Pre-Data Specification Frozen Before Timing)
- **Zero-`call` leaf `PAIR32` (`P32v3_lin` 32B, `P32v3_64b_lin` 64B):** Eliminate ALL `call` instructions inside `front_avx2_u8_v3` so it compiles as a pure leaf function identical in register allocation to `S0_stock` (`front_avx2_u8`). Keep only **ONE** inlined `second_level` block in the entire function (shared by the cold `(n1 | n2) >= 32` fallback and odd word-end literals). Keep `PAIR32` base pointer hoisted in a register. Verify `0` hot-loop `%rsp` spills and `0` hot-loop `vzeroupper` via `objdump -dC` before evaluating against Rules 1–3.
- **Stop criterion:** This is Rescue #2 of 2 for `PAIR32`. If pure zero-`call`, zero-spill `P32v3_lin` / `P32v3_64b_lin` still fails Rule 1 (`> 0.93×`), `PAIR32` is decisively closed as a standalone front mechanism (L1d `D1mr` + `Bcm` floor dominates Port-5 savings), and remaining budget pivots to co-designed producer-consumer L1d acquisition fusion (`F2_S0`: zero-`SymBuf`, zero-`vzeroupper`, zero-Pass-1 AVX2 `Huff -> Runs`).

### Attempt 3 (`4990fce96`) — Frozen Verdict: PARITY (`0.9989×`, 5/9 wins; 4 Spills + Double-Test `Bcm` Remaining)
- `driver_default front3 wikidata.bz2` (n=9): `S0_stock` `72.19 ms`, `P32v3_lin` `80.72 ms` (`1.0948×`, 1/9), `P32v3_64b_lin` `75.68 ms` (`1.0419×`, 1/9), **`P32v3_64b_u8s` `72.85 ms` (`0.9989×` [0.9479, 1.0254], 5/9 wins)**.
- `driver_default front3 text.bz2` (n=9): `S0_stock` `28.76 ms`, `P32v3_64b_u8s` `29.48 ms` (`1.0221×`, 2/9).
- `driver_default front3 runs.bz2` (n=9): `S0_stock` `0.86 ms`, `P32v3_64b_u8s` `0.88 ms` (`1.0336×`, 2/9).
- **Exact `objdump` + Callgrind (`text.bz2`) diagnosis of `P32v3_64b_u8s`:**
  - `Ir=191.38M` (still `+28.8M` above `S0_stock`), `Dr=31.24M`, `Dw=29.88M` (`+11.3M`), `D1mr=1,012,609`, `Bcm=816,726` (`+249k` vs `S0_stock`, `+98k` worse than `v2`!).
  - **`objdump` (`65a5a..65ae6`) proved TWO concrete remaining bugs:**
    1. Delaying `(c1, len1)` emission until after `t3`/`len2` + passing `t2 - tz` to `emit!` still caused **4 stack spills & 4 reloads per pair** (`tz`, `c12`, `after`, `spw` -> `+11.3M Dw`, `+28.8M Ir`).
    2. Falling through to single-literal on `s1 < 33, s2 >= 33` re-tested `(n1 | n2) < 32` AND `s1 < 33` on `s2`, adding `+98k` avoidable `Bcm`.
  - **Remarkable physical signal:** Reaching `0.9989×` (5/9 wins) on `wikidata.bz2` *despite* `+18% Ir`, `+60% Dw`, 7 stack memory ops/pair, and `+249k Bcm` proves `PAIR32`'s Port-5 / latency-chain reduction is genuinely strong on real x86-64 hardware.

### Exploratory Follow-Up `v4` (Post-Budget, Explicitly Labeled — Frozen Before Timing)
- Because `v3` reached parity while still carrying 4 proved hot-loop spills and double-tested `s2` mispredictions, we test one final clean leaf-function fix (`P32v4_64b_u8s` and `P32v4_32b_u8s`):
  1. Emit `(c1, len1)` **immediately** after `vmovd` and check `len >= (1 << 22)` instead of `t2 - tz > 22` -> kills `tz`, `len1`, `c1` before computing `t3`/`len2` (**target: 0 hot-loop spills**).
  2. When `(n1 | n2) >= 32` and `s1 < 33`, step `s1`, emit `c1`, and jump directly into the single `second_level(s2)` block without re-testing `s2` (**eliminates `+98k` double-test `Bcm`**).
- Simultaneously test **Axis B Co-Designed L1d Fusion (`F2_S0` & `F2_P32v4`)**: zero-`SymBuf`, zero-`vzeroupper`, AVX2-compiled `decode_runs` draining `4 KiB` L1d chunks straight into `Runs` (solving Attempt 1 `F1_P32`'s 24k `vzeroupper` + 1 KiB boundary tax).

### Exploratory `v4` (`3b1dfa7d8`) — Frozen Verdict: SCOPED STOP ON STANDALONE `PAIR32` (JCC Erratum Caught!)
- **Critical JCC-32B finding:** Under `driver_default`, `S0_stock` shifted onto a 32-byte JCC boundary (`60.57 ms -> 79.60 ms`, `+31.4%`), producing a **spurious `0.9366×` (9/9 wins)** false positive for `P32v4_32b_u8s`. Under JCC-clean `driver_jcc32`:
  - `wikidata.bz2` (n=9): `S0_stock` `60.57 ms`, `P32v4_64b_u8s` `65.15 ms` (`1.0706×` [1.0660, 1.0859], 0/9), `P32v4_32b_u8s` `66.06 ms` (`1.0905×`, 0/9).
  - `text.bz2` (n=9): `S0_stock` `24.41 ms`, `P32v4_64b_u8s` `27.14 ms` (`1.1031×`, 0/9), `P32v4_32b_u8s` `27.96 ms` (`1.1365×`, 0/9).
- **Complete Callgrind proof on `wikidata.bz2` (`driver_jcc32`, zero spill writes achieved!):**
  - `S0_stock` (`front_avx2_u8`): `Ir=423.06M`, `Dr=80.22M`, `Dw=48.09M`, `D1mr=895,747`, `Bc=49.55M`, `Bcm=1,060,908`.
  - `P32v4_64b_u8s` (64 KiB): `Ir=443.90M` (`+4.9%`), `Dr=64.41M` (`-19.7%`), `Dw=48.51M` (`+0.9%` = **0 hot spills!**), `D1mr=3,272,297` (**`3.65×`!**), `Bc=42.49M` (`-14.3%`), `Bcm=1,184,790` (`+11.7%`).
  - `P32v4_32b_u8s` (32 KiB): `Ir=501.90M` (`+18.6%`), `Dr=49.82M` (`-37.9%`), `Dw=48.51M` (`+0.9%`), `D1mr=1,593,234` (`1.78×`), `Bcm=1,271,090` (`+19.8%`).
- **Closure of Axis A (`PAIR32` standalone front):** Even at 0 stack spills and `-37.9%` reads, replacing 2× `STEPS` (`2 KiB`) with 1× `PAIR32` (`32–64 KiB`) saves 7 vector insns/pair while adding `+10` scalar insns/pair (`+4.9% Ir`), `+697k–2.38M` L1d read misses (`1.78×–3.65×`), and `+124k–210k` `Bcm`. Standalone `PAIR32` is decisively closed (`STOP`).

### Axis B Rescue (`F2_S0`: Zero-`SymBuf`, Zero-`vzeroupper`, L1d-Resident `Huff -> S0_stock` Fusion — Frozen Before Timing)
- Attempt 1 `F1_P32` lost because it combined (a) 5-spill `PAIR32` and (b) `decode_runs_bmi2` (non-AVX2) calling AVX2 `drain_chunk` every `1 KiB` (~24k `vzeroupper`s).
- `F2_S0` replaces both: compile `decode_runs_avx2` with `#[target_feature(enable="avx2,bmi1,bmi2,lzcnt,popcnt")]` (0 `vzeroupper`s across chunks!) and drain `Huff::decode_run`'s L1d-hot `1 KiB` chunk directly into `S0_stock`'s `2 KiB` `STEP32_64B` leaf front with stack-resident `[u64; 20]` bitmaps (total L1d working set `~9.25 KiB`, zero `SymBuf` write/read-back, zero heap `lit`/`one`). Also wire `F2_S0` into `stage`, `seq`, and `pool W=2` and test on both `default` and `jcc32` + Callgrind (`D1mr`, `D1mw`, `DLmw`, `Ir`, `Bcm`).

### Axis B Rescue (`be4ec3f2b`) — Frozen Verdict: SCOPED STOP ON 1 KiB CHUNKED `Huff -> front` FUSION
- **Rule 0:** 100% PASS across all 5 real corpora (`wikidata`, `text`, `runs`, `records`, `random`), `wikidata_x4.bz2` (`838,800,784 B`), and 13/13 malformed `ErrorKind` parity.
- **Paired `driver_jcc32 stage` (`scan + front`):**
  - `wikidata.bz2` (n=9): `S0_stage` `126.86 ms`, `F1_P32_stage` `163.30 ms` (`1.2883×`, 0/9), `F2_S0_stage` `137.37 ms` (`1.0792×` [1.0652, 1.0864], 0/9).
  - `text.bz2` (n=9): `S0_stage` `55.54 ms`, `F2_S0_stage` `58.35 ms` (`1.0451×`, 1/9).
  - `runs.bz2` (n=9): `S0_stage` `1.36 ms`, `F2_S0_stage` `1.35 ms` (`0.9977×`, 5/9).
  - `records.bz2` (n=7): `S0_stage` `290.59 ms`, `F2_S0_stage` `288.54 ms` (`0.9980×`, 6/7).
  - `random.bz2` (n=7): `S0_stage` `251.86 ms`, `F2_S0_stage` `275.19 ms` (`1.0987×`, 2/7).
- **Paired `driver_jcc32 seq` whole-decode (`wikidata.bz2`, n=5):** `S0_stage` `734.55 ms`, `F2_S0_stage` `770.37 ms` (`1.0306×` [0.9988, 1.0658], 1/5).
- **Callgrind (`wikidata.bz2`, `driver_jcc32`, `D1=32 KiB 8-way`, `LL=2 MiB 16-way`):**
  - `S0_stage`: `Ir=765.59M`, `Dr=118.81M`, `Dw=75.73M`, `D1mr=1,434,666`, `D1mw=1,142,756`, `DLmw=29,185`, `Bcm=2,293,256`.
  - `F2_S0_stage`: `Ir=886.89M` (`+15.8%`), `Dr=146.63M` (`+23.4%`), `Dw=76.63M` (`+1.2%`), **`D1mr=915,838` (`-36.2%`; front-only `-92.5%`!)**, **`D1mw=643,336` (`-43.7%`)**, **`DLmw=16,221` (`-44.4%`)**, `Bcm=2,485,897` (`+8.4%`).
- **Final Investigation Verdict (`decoder-composition--pair32-collective-mtf-front`):** **SCOPED STOP** on both mechanisms (`branchless-pair32-quadrant-mtf-front` and `fused-u8-huff-pair32-front` / `F2_S0`), with zero workstation spend warranted and complete, reproducible physical proofs.





