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

---

## 4. Append-Only Attempt 2: Frozen Rescue, Callgrind Attribution & Stage C Contract (2026-12-13)

*Recorded after Attempt 1 (all 4 matrices: `default`/`jcc32` × `warm`/`cold64`, `n = 13`) returned unambiguous **STOP** under R1, R3, and R4 (`V1_step16` 1.26–1.32×, `V2b_2p_pair16` 1.54–1.71×, `V2_pair16` 1.62–1.86×, `V3_triple8` 1.93–2.14×, `U0_u8_ctrl` 1.01–1.18×, `F2/F0` 1.22–1.60×, `M2/M0` 1.23–1.33× vs `C0`/`C1` on `wikidata`), and before compiling or timing any rescue arm.*

### 4.1 Mechanism Diagnosis & Confounder Removal
Attempt 1's results identify two testable hypotheses and two confounders in Attempt 1's arms:
1. **Branch-misprediction wall (hypothesis to verify deterministically):** `C0`/`C1` (`STEPS32`) branches only at `s < 33` (`98.48%` taken on `wikidata`) and runs `s < 33` branchlessly (`4 vpshufb + 2 vpor`). By contrast, `V1_step16` (`s < 17`, `84.83%`), `V2_pair16` (`(s1|s2) < 17`, `72.99%`), and `V3_triple8` (`(s1|s2|s3) < 9`, `22.48%`) introduce high-entropy data-dependent branches. We measure deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes`) `Ir`, `D1mr`, `D1mw`, `Bc`, and `Bcm` (branch mispredictions) on `text.bz2` (all 15 blocks) and a 25-block `wikidata.bz2` slice across `C1`, `V1`, `V2b`, `V2`, `V3`, `U0`, and the rescue arms.
2. **Confounder 1 (`U0_u8_ctrl`):** `U0` coupled compact `u8+pos256` input with single-pass register-bitmap streaming (which itself lost `+6.6..+9.7 ms` vs 2-pass comparing `V2` vs `V2b`).
3. **Confounder 2 (`V4_2ch_1t` and `V5_2ch_2t`):** Both two-chain equivariant arms used branched `PAIR16` inside their inner loops, and `V5` spawned `std::thread::scope` per block (`431` OS thread spawns on `wikidata`), confounding `dead-ends.tsv:105`'s open `two-chain mtf_avx2` question.

### 4.2 Frozen Attempt 2 Rescue Arms (All 100% Exact Against `front_scalar` on 7 Corpora + Malformed Tests)
- **`R1_u8_2p_steps32`:** 2-pass `u8+pos256` (`classify64_u8` writing `lit`/`one`) + branchless `STEPS32` (0 `s < 17` branches; isolates compact `u8` bandwidth and Pass-1 reduction cleanly from 1-pass spills).
- **`R2_2ch_steps32_1t`:** Unconfounded 2-pass **branchless `STEPS32`** single-thread interleaved 2-chain equivariant MTF + exact `π_A` rename pass (charged in full, plus separate diagnostic timing of the rename phase). Settles `dead-ends.tsv:105`'s `two-chain mtf_avx2` question cleanly.
- **`R3_2ch_steps32_2t_pool`:** Persistent reusable 2-thread worker (0 per-block OS thread spawns) running 2-pass **branchless `STEPS32`** equivariant MTF + exact `π_A` rename on blocks with `end >= 2048` (and evaluated separately on `text.bz2` and `wikidata` large blocks `>= 200k` syms), charging synchronization and rename in full and reporting both wall and total process CPU.

### 4.3 Frozen Attempt 2 Decision Rules
- **R1-rescue (`R1_u8_2p_steps32`):** **PASS** if paired median CPU `<= 0.950×` vs `C0_shipped` and `C1_samebin` on `wikidata` in BOTH `default` and `jcc32` (`warm` and `cold64`, `n = 13`) with `<= 1.010×` on guard corpora; **PARTIAL** if `0.950× < ratio <= 0.985×` (disjoint CI `< 1.000×`); **STOP** otherwise.
- **R2-rescue (`R2_2ch_steps32_1t`):** **PASS (1T)** if paired median CPU `<= 0.950×` vs `C1_samebin` on `wikidata` and `text` after charging full `π_A` rename (both `default` and `jcc32`); else **STOP (1T)** (closing `dead-ends.tsv:105` cleanly).
- **R3-rescue (`R3_2ch_steps32_2t_pool`):** **PASS (2T)** if paired median wall `<= 0.700×` vs `C1_samebin` on `text.bz2` (all 15 blocks `>= 200k` syms) and large `wikidata` blocks (`>= 200k` syms) with full sync + rename charged; report total 2T CPU ratio (`2T CPU / 1T CPU`) alongside wall.
- **Stage C (End-to-End Whole Decode, `n = 9` paired alternating rounds, `wikidata.bz2` 431 blocks / 209.7 MB and `text.bz2`):** Verify byte-exact SHA-256 parity against `mibz2::decode` for every arm, measure wall ms, process CPU (`ru_utime + ru_stime`), `VmHWM` peak RSS, and per-stage breakdown (`Scanner`, `Front`, `Inverse`, `RLE1+CRC`), comparing shipped `mibz2::decode` (`1T`), `mibz2::decode_parallel(2)` (`2T`), stage-decomposed `C0` (`1T`), `V2_pair16` (`1T`), `R1_u8_2p_steps32` (`1T`, both with charged `u16->u8` conversion and isolating front-only delta), and `R3_2ch_steps32_2t_pool` (`2T` intra-block vs `2T` block-parallel).

