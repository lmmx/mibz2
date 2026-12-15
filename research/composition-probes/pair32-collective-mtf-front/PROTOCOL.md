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
