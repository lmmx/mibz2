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

*(To be appended strictly after each stage completes.)*
