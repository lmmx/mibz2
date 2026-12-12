# Pre-Data Protocol: Collective Compound-Permutation MTF+RLE2 Front (`compound-mtf-collective-front`)

- **Investigation:** `decoder-composition--compound-mtf-collective-front`
- **Base pin:** `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d` (`origin/master`, 2026-12-12)
- **Mechanisms:**
  1. `compound-pair16-triple8-mtf-permutation`: collective 2-move (`PAIR16`, 4 KiB) and 3-move (`TRIPLE8`, 8 KiB) single-`vpshufb` MTF permutation composition plus `STEP16` `f1`-bypass.
  2. `single-pass-regbitmap-mtf-front`: single-pass 64-symbol register-only bitmap streaming (eliminating Pass-1 heap `lit`/`one` `Vec<u64>` writes and Pass-2 re-reads of `syms`), over both shipped `Vec<u16>` and compact `u8+pos256` symbol streams, and fused into `Runs`, `mtf::mtf` (`Column`), and `OpenCells::FoldSink`.
  3. `two-chain-equivariant-avx2-mtf`: exact right-equivariant split MTF (`0..mid` real + `mid..end` symbolic slots renamed by `π_A`), evaluated both interleaved on 1 core (settling `dead-ends.tsv:105`'s open `two-chain mtf_avx2` question) and parallel across 2 cores on large blocks.
- **Scope & constraints:**
  - Zero edits to repository production `src/`; standalone crate under `research/composition-probes/compound-mtf-collective-front/` depending on the pinned workspace crate `mibz2` (plus exact read-only copies of `runs::front_avx2` / `mtf::mtf_avx2` controls where needed for matched same-binary controls).
  - Local VM diagnostic only (2-vCPU Intel Xeon @ 2.30 GHz Haswell-EP class, 32 KiB L1d, 256 KiB L2, AVX2/BMI1/BMI2/LZCNT/POPCNT); no workstation queue row, no i9 timing claims, no new spend.
  - Budget: <= 1.25 active hours (hard custody cutoff well before `2026-12-12T18:39:52Z`).

## 1. Exactness & Safety Contract (Mandatory Gate)

Every candidate arm MUST satisfy 100% parity with shipped `mibz2::runs::front_scalar`, `mibz2::runs::front`, and `mibz2::mtf::mtf_scalar` on:
1. **All 7 pinned corpora** (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` 431 blocks, `text.bz2`, `random.bz2`, `records.bz2`, `runs.bz2`, `onebyte.bz2`, `pattern.bz2`):
   - Exact `runs: Vec<u16>` byte-for-byte equality, exact `counts: [u32; 256]` equality, exact `n` length equality, and exact end-to-end decoded output SHA-256 equality (including full `OpenCells` + `Segmented` + `Column` decode).
2. **Exhaustive algebraic unit tests:**
   - All `15 × 15 = 225` `PAIR16` compositions verified against two sequential scalar MTF moves on distinct 16-byte alphabets, including exact `(c2, c1) == (f0''[0], f0''[1])` identity.
   - All `7 × 7 × 7 = 343` `TRIPLE8` compositions verified against three sequential scalar MTF moves on distinct 16-byte alphabets, including exact `c1 = if k3 == 1 { c3 } else { f0'''[2] }` identity.
   - Chunk-boundary RLE2 carry torture tests: runs straddling 64-symbol boundaries at every offset `0..63`, runs of 1..21 digits spanning 2 chunks, opening runs of length 0..21 digits, blocks with 0 literals (opening run only), 1 literal, 2 literals, 3 literals, EOB at every offset `0..63`, and `syms.len()` not a multiple of 64.
3. **Malformed-input & adversarial error parity:**
   - `RunTooLong` (22+ consecutive RUNA/RUNB digits at start, middle, chunk boundary, and end).
   - `BlockTooLong` (`n > max_len`, both via literal count and via long run > 127).
   - Missing `eob` symbol.
   - Symbol `256` (`alpha == 258`, `nn == 255`) and non-injective `seq_to_unseq`.
   - `max_len >= 1 << 31` and `m >= 1 << 24` bailout to exact scalar path.
4. **Safety & codegen audit:**
   - Any `unsafe` AVX2 kernel documents exact B5 safety invariants and passes `cargo test --release` plus `objdump -dC` audit (confirming `0 vzeroupper` stalls in hot loops and verifying actual `vpshufb` instruction counts).

## 2. Frozen Experimental Arms

### Stage A — `runs::front` (Run-route MTF+RLE2 producing `(runs: Vec<u16>, counts: [u32; 256])`, `Vec<u16>` input)
- **`C0_shipped`**: exact `mibz2::runs::front` (`STEPS[32]`, 2-pass heap `lit`/`one`, 4 shuffles/literal).
- **`C1_samebin_ctrl`**: verbatim copy of `front_avx2` inside the probe crate (measures any cross-crate/layout delta vs `C0_shipped`).
- **`V1_onepass_step16`**: single-pass 64-symbol register-bitmap streaming (0 heap `lit`/`one` writes/reads) + `STEP16` `f1`-bypass (`nn < 16` -> 1 `vpshufb`, `16..32` -> 4 `vpshufb`, `>= 32` -> `second()`).
- **`V2_pair16`**: `V1` + compound `PAIR16` (`4 KiB`, 2 consecutive `nn < 16` literals executed in 1 `vpshufb`).
- **`V3_triple8_pair16`**: `V2` + compound `TRIPLE8` (`8 KiB`, 3 consecutive `nn < 8` literals executed in 1 `vpshufb`, falling back to `PAIR16` / `STEP16`).
- **`V4_twochain_1t`**: single-thread interleaved 2-chain equivariant `PAIR16` + exact `π_A` rename pass (charged in full).
- **`V5_twochain_2t`**: 2-thread parallel equivariant `PAIR16` + exact `π_A` rename pass (charged in full, evaluated on large-block corpora).

### Stage B — Compact `u8+pos256` Input & Direct `FoldSink` / `Column` (`mtf::mtf`) Composition
- **`U0_u8_ctrl`**: single-pass `STEPS[32]` consuming compact `u8+pos256` symbols (isolating `u8` bandwidth gain from compound MTF).
- **`U2_u8_pair16`**: `V2_pair16` consuming compact `u8+pos256` symbols (64 syms = 1 cache line, 2 AVX2 loads, no `packs_epi16`/`permute4x64`).
- **`U3_u8_triple8`**: `V3_triple8_pair16` consuming compact `u8+pos256` symbols.
- **`F0_fold_ctrl`** vs **`F2_fold_pair16`**: direct emission into a real maximal-run `OpenCells` `FoldSink` consumer (zero `runs: Vec<u16>` materialisation, zero 127-cut/re-merge).
- **`M0_col_ctrl`** vs **`M2_col_pair16`**: `Column`-route `mtf::mtf` (writing `ll: Vec<u8>` + `counts: [u32; 256]`) using `PAIR16` + `STEP16` on `random` and `records` (plus `wikidata`/`text` column test).

### Stage C — End-to-End Whole-Decode Composition (Paid Scanner + Front + OpenCells/Tour/Flat+Tour + RLE1/CRC)
- Plug winning front arm into full end-to-end single-thread (`1T`) and 2-thread (`2T`) whole decode of `wikidata.bz2` (all 431 blocks, 209.7 MB) and `text.bz2` against exact `mibz2` control, measuring total CPU, wall, and `VmHWM` peak RSS.

## 3. Measurement Contract & Frozen Decision Rules

- **Builds:** Both `default` (`opt-level = 3`, `codegen-units = 1`, `lto = "fat"`) AND `jcc32` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).
- **Cache regimes:** `warm` (L3-warm) AND `cold64` (64 MiB L3 eviction scrub before every timed arm).
- **Metric:** Paired alternating rotated repeats (`n = 13` for Stage A/B, `n = 9` for Stage C), reporting `CLOCK_THREAD_CPUTIME_ID` (and wall + process `ru_utime`/`ru_stime` + `VmHWM` for parallel/end-to-end), paired median ratio (`arm / C1_samebin_ctrl` and `arm / C0_shipped`), exact binomial 95% CI, and `wins/n`.
- **Frozen Decision Rules:**
  - **R1 (Compound MTF standalone viability on `Vec<u16>` `runs::front`):** **PASS** if best Stage A arm (`V1`/`V2`/`V3`) achieves paired median CPU ratio `<= 0.85x` vs `C1_samebin_ctrl` (and `<= 0.85x` vs `C0_shipped`) on `wikidata` across BOTH `default` and `jcc32` (warm and `cold64`) with `0` regressions (`<= 1.01x` median) on `text` and `runs`, and 100% exactness/error parity. **PARTIAL** if `0.85x < ratio <= 0.95x` (disjoint CI `< 1.0`). **STOP** if `ratio > 0.95x` or CI includes `1.0` on `wikidata`.
  - **R2 (`PAIR16` vs `V1_onepass_step16` marginal compound gain):** quantify exact attribution separating (i) single-pass register-bitmap elimination of `lit`/`one`, (ii) `STEP16` `f1`-bypass, (iii) `PAIR16` 2-in-1 compound shuffle, and (iv) `TRIPLE8` 3-in-1 compound shuffle.
  - **R3 (Two-chain equivariant AVX2 MTF `V4`/`V5`):** **PASS (1T)** if `V4_twochain_1t <= 0.95x V2_pair16` on `wikidata` and `text` after charging full `π_A` rename; else **STOP (1T)** (closing `dead-ends.tsv:105`'s open `two-chain mtf_avx2` question with exact attribution of rename vs latency). **PASS (2T)** if `V5_twochain_2t <= 0.70x V2_pair16` wall on large blocks (`text`/`wikidata` >= 200k syms).
  - **R4 (`u8` SymBuf & `FoldSink` composition):** measure exact additive/super-additive ratio of `U2_u8_pair16 / C0_shipped` and `F2_fold_pair16 / F0_fold_ctrl`.
  - **R5 (No false hardware claims):** all timings are explicitly reported as 2-vCPU Haswell-EP VM diagnostics; any i9-10900K implication is clearly labelled derived arithmetic from pinned `lowest-measured-decoding-floors.md` (`+16.20 ms` / `+336 MB` real MTF/RLE2 floor) and `DECODER.md` transfer priors.
