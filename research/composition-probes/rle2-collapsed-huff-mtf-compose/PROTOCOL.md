# Prospective Protocol: `decoder-composition--rle2-collapsed-huff-mtf-compose`

- **Investigation ID:** `decoder-composition--rle2-collapsed-huff-mtf-compose`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Session:** `0bfdd2856101` (`antigravity`, acquired `2026-12-03T09:12:56Z`)
- **Base `origin/master`:** `751d69dac94c33e12ef3c9896687599262cd2848`
- **Owned path:** `research/composition-probes/rle2-collapsed-huff-mtf-compose/`
- **Mechanisms:**
  1. `rle2-collapsed-multisym-huff` (**M1**)
  2. `zero-rle2-branch-u128-mtf-compose` (**M2**)
- **Provenance (`--draws-on`):**
  - `docs/journal/2026-12-03-composition-transfer/results.md@751d69dac94c33e12ef3c9896687599262cd2848`
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool@751d69dac94c33e12ef3c9896687599262cd2848`
  - `research/composition-probes/packed-word-direct-slab-open@751d69dac94c33e12ef3c9896687599262cd2848`
- **Scope boundary:** Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Zero duplicate workstation queue entries; all existing validation holds (`dense-anchor-crossover`, `openlf-obstruction-dmtf-v2-compose`, `zero-handover-high-concurrency-pipeline`, `direct-mtf-fwd-dense-anchor-pool`, `zero-outq-forward-dense-anchor`, `rle-certified-packed-direct-out`, `a6a-v2-wall-screen`, `forward-slot4-i9-transfer-run`, `segmented-u24-i9-transfer`) respected.
- **Finite budget:** `<= 110` active minutes in this session, local 2-vCPU Xeon VM compute only, `0` workstation runs, `0` new spend.

---

## 1. Question & Mechanistic Motivation

Physical i9-10900K results in `#2422` (`docs/journal/2026-12-03-composition-transfer/results.md`) established that:
1. `#2391`'s dense-anchor `V2_a32_k12_{inllong,dual2inl}` slab-SIMD Open backend transfers to physical wall time (`0.928x` at 1T, `0.946x` at 4T, `0.962x` at 8T, `0.969x` at 10T vs matched `C2`; `0.831x–0.915x` vs matched 4-lane `C1_v2b`), eliminating `878.9 KiB` `bwt_out` and cold-L3 RLE1+CRC32 passes.
2. `#2392`'s direct AVX2 MTF into Forward (`C3` vs `C1`) transfers to physical i9 Wikidata wall time (`0.972x` 1T down to `0.857x` 10T), proving that front-end `Huffman + MTF + Pass1` (`scan_p1`, which is **41%–56% of total Open `Ir`** in `#2396` and **50%–65% of Non-Open `Ir`**, and the **140 ms serial wall** in production `BzReader::parallel`) is now the dominant remaining cost.
3. Prior front-end attempts (`fused-scan-mtf`, `#2392` `DirectMtf`, dead-ends `#30` and `#33`) still decode `RUNA (0)` and `RUNB (1)` into symbol chunks and branch on `s <= 1` / `run != 0` inside MTF, suffering `37%–50%` branch misprediction on `text`/`prose`/`elf` and `+10%..+16%` regressions on `records`/`random` and `runs`.

**Exact bzip2 structural bijection:** Because the bzip2 MTF list is a permutation of `n_in_use <= 256` distinct bytes, every literal symbol `s in 2..=n_in_use` selects `mtf_idx = s - 1 in 1..=255` (strictly distinct from `mtf[0]`), moves `c = mtf[mtf_idx]` to `mtf[0]`, and is followed by `0` or more `RUNA`/`RUNB` digits encoding `R >= 0` extra copies of `c`. Every `(s >= 2, R >= 0)` pair is **1-to-1 identical to one maximal BWT run `(c, 1 + R)`** (plus an optional leading run `(mtf_init[0], R_0)` before the first literal):
- **Zero `c == prev_c` merging** is ever needed.
- **Zero `Patches` struct** is needed for `alpha == 258` because `mtf_idx = s - 1` fits in `u8` (`1..=255`), leaving `0` free as the leading-run sentinel.
- **Zero `RUNA`/`RUNB` symbols** ever enter the MTF stage.

**Question:** Can composing:
- **M1 (`rle2-collapsed-multisym-huff`)**: a `4 KiB/table` (`LUT_BITS = 10`, `<= 24 KiB` for 6 tables, 100% L1d-resident) `#![forbid(unsafe_code)]` RLE2-collapsing multi-symbol Huffman table that folds up to `K_RUN = 6` consecutive `RUNA`/`RUNB` digits (`RUN_ONLY`), or `1..=5` `RUNA`/`RUNB` digits + immediate literal (`RUN_LIT`), or `1..=3` consecutive literals (`LITS`) per single 10-bit lookup across 50-symbol group boundaries (with exact `has_runs` pure-literal chunk bypass), AND
- **M2 (`zero-rle2-branch-u128-mtf-compose`)**: a `#![forbid(unsafe_code)]` zero-RLE2-branch MTF + run consumer using register-resident `u128` `front16`/`front32` (for Open / low-index regimes) and adaptive `[u8; 256]` + branchless 8-byte run-splat (`[c; 8]` for `run <= 8`, eliminating `s <= 1`/`run != 0` mispredicts on `text`, and zero-`run` pure-literal loop on `records`/`random`) directly feeding `#2391`'s `V2_a32_k12_{inllong,dual2inl}` + `#2396`'s `PackedWord16` Open backend and `Segmented` non-Open fallback,

materially cut `scan_p1` `Ir`, `Bcm`, and paid end-to-end 1T/2T CPU and elapsed wall time across both Open and non-Open corpora with zero guard regressions?

---

## 2. Exact Semantics, Safety Contract & Matched Controls

- **Exactness & parity:** Bit-for-bit identical decoded output bytes, block CRCs, combined stream CRC32, and all `13/13` malformed-input `ErrorKind` variants (`Empty`, `BadStreamMagic`, `BadBlockSize`, `BadBlockMagic`, `BadEndMagic`, `Randomised`, `BadOrigPtr`, `NoSymbols`, `BadGroups`, `BadSelectors`, `BadSelector`, `BadCodeLength`, `BadHuffmanCode`, `SelectorOverrun`, `Truncated`, `BlockTooLong`, `BlockCrc`, `StreamCrc`, `TrailingGarbage`) vs `mibz2::BzReader`.
- **Safety:** `#![forbid(unsafe_code)]` across 100% of our new decoder library crate (`src/lib.rs`, `src/rle2_huff.rs`, `src/u128_mtf.rs`, `src/pipeline.rs`, and Open/pool modules). `unsafe` is confined strictly to `clock_gettime` in `src/main.rs`. Zero new `unsafe` in any decoder path.
- **Matched Controls (same crate, same corpora, same output `Vec<u8>` delivery, same binary):**
  - `C0_ship`: shipped `mibz2::BzReader` (`new` at 1T, `parallel(2)` at 2T).
  - `C1_v2_base`: `#2391` `V2_a32_k12_dual2inl` with `fused_scan_mtf` (`fused_huff` + AVX2 `V2MaximalSink`), exact `#2391` physical-i9 transfer winner.
  - `C2_v2_inllong`: `#2391` `V2_a32_k12_inllong` with `fused_scan_mtf` (guard-clean `#2391` variant).
- **Challenger Arms (incremental ablations + full composition):**
  - `A1_m1_huff_only`: **M1 (`rle2-collapsed-multisym-huff`)** emitting exact maximal runs `(c, w)` via safe `[u8; 256]` MTF into `#2391` `V2_a32_k12_dual2inl` (isolates M1 + maximal-run bijection without `u128` front or branchless splat).
  - `V1_m1_m2_dual2inl`: **M1 + M2 (`u128` `front32` MTF + adaptive `records`/`random` `[u8; 256]` + branchless 8B run-splat on `text`/non-Open + direct maximal-run `StreamOpenSink` into `V2_a32_k12_dual2inl`)**.
  - `V2_m1_m2_inllong`: **M1 + M2** into `V2_a32_k12_inllong` (guard-clean slab spelling).
  - `V3_m1_m2_direct_outq`: **M1 + M2** bypassing `v2.maximal: Vec<u32>` completely — emitting maximal runs from `u128` MTF directly into `OutQ16` / `Open::StreamPass` (zero `v2.maximal` materialization on Open blocks!) + `V2_a32_k12_dual2inl` / `V2_a32_k12_inllong` (with exact zero-replay chimeric fallback if Open cap overflows).
  - *(Rescue allowance within budget: if Stage 1 Callgrind/objdump exposes a concrete mechanistic bottleneck — e.g., `u128` register spilling, LUT build overhead on small blocks, or `K_RUN` tuning — one bounded V2 rescue round is permitted and must be recorded append-only alongside Stage 1 data.)*

---

## 3. Corpora, Builds & Measurement Discipline

- **Primary Open Corpora** (deterministic `gen_corpora.py`, matching `#2391`/`#2392`/`#2396`): `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.
- **Full 8-Corpus Guard & Non-Open Panel:** `text` (non-Open high-RLE2-mispredict regime), `records`, `random` (high `mtf_idx >= 32` guards), `runs` (long-run guard), `pattern`, `onebyte` (short-stream setup guard), `open_low_rn_runts`, `rle_dense_open`.
- **Mixed Chimeric Stream:** `mixed_open_text` (interleaved Open + `text` blocks simulating Wikidata's 54% Open / 46% Non-Open mix).
- **Builds (Toolchain `rustc 1.99.1`, `--release --locked`):**
  - `default`: no `RUSTFLAGS` (baseline x86-64 codegen).
  - `JCC-32B`: `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
- **Wall vs CPU Distinction (Mandatory):**
  - Every 1T and 2T timed benchmark records **BOTH** elapsed wall time (`CLOCK_MONOTONIC` / `Instant`) **AND** CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T pinned to CPU 0; `CLOCK_PROCESS_CPUTIME_ID` at 2T).
  - Throughput labels explicitly distinguish `wall MB/s` from `CPU MB/s`. No VM CPU measurement is ever claimed as physical i9 wall speedup.
- **Validity & Statistics:**
  - 1T confirmation: `n = 11` interleaved rounds (`taskset -c 0`), `COLD64M` (64 MiB LLC thrash before every decode) and `WARM`, per-round paired ratio `cand / base`, median + 95% bootstrap CI (`10,000` resamples, fixed seed), win count, and `IQR/median <= 0.05` (`VALID`).
  - 2T parallel confirmation: `n = 9` interleaved rounds, `COLD64M`, overlapping zero-handover pool (`SafeF4`), reporting both elapsed wall and total process CPU.
  - Guards: `n = 7` interleaved rounds, `COLD64M`, both `default` and `JCC-32B`.
  - Deterministic Valgrind Callgrind (`D1=32K / L2=256K / L3=2M` + `--branch-sim=yes`) on all 4 primary Open corpora + `text` + `records` + `random` + `runs`.
  - `objdump` audit of hot Huffman and MTF loops (`insns`, `%rsp` spills, `calls`, `vzeroupper`).

---

## 4. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — Hard Gate):**
  - `#![forbid(unsafe_code)]` across 100% of decoder library; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` clean; all unit tests pass (exhaustive synthetic BWT, multi-group `RUNA`/`RUNB` spanning 50-symbol boundaries, `alpha == 258` / literal 256, leading-run-only / `onebyte`, chimeric Open->Column fallback, `13/13` malformed `ErrorKind` parity, multi-stream, false-magic); `0` SHA-256 parity mismatches across all 13 corpora × 2 builds × all arms.
- **Rule 1 (Deterministic Callgrind & Branch Gate):**
  - **PASS** if our lead composed arm (`V*`) cuts `scan_p1` (Huffman+MTF+Pass1) `Ir` by `>= 10%` on `>= 3/4` primary Open corpora AND cuts `Bcm` on `text` by `>= 15%` vs `C1_v2_base`, while keeping `L3_2M DLmr <= 1.02x` and `L3_2M DLmw <= 1.02x` of `C1_v2_base` and worker heap `<= 1.02x` of `C1_v2_base`.
- **Rule 2 (Paid End-to-End 1T & 2T Performance Gate):**
  - **PASS** if our lead composed arm beats matched `C1_v2_base` disjointly (`CI_hi < 1.000`) on `>= 3/4` primary Open corpora in `JCC-32B COLD64M` 1T CPU (and median `< 0.97x` on `>= 2/4` primary Open corpora) AND wins `text` disjointly (`CI_hi <= 0.960`) without losing on 2T process CPU (`<= 1.00x C1_v2_base` on `4/4`).
- **Rule 3 (Guard Panel Gate — Zero Secondary Regressions):**
  - **PASS** if `0/16` (`8` guard corpora × `2` builds) `VALID` cells regress (`CI_lo > 1.030` vs `C1_v2_base`), specifically verifying zero regression on `records`, `random`, `runs`, `pattern`, `onebyte`, `text`, `open_low_rn_runts`, and `rle_dense_open`.
- **Verdict & §2c/#2397 Next Action:**
  - **ADVANCE TO §2c PHYSICAL SCREEN** if Rules 0–3 pass (or Rule 0 + Rule 3 pass with a strong disjoint win on either Open or `text`/non-Open without regressing the other): prepare an exact, actionable §2c physical i9 validation handoff (targeting Wikidata ×4 + `text` + guards at `1/4/8/10/12T` elapsed wall time, without duplicating any held queue entry).
  - **SCOPED OBSTRUCTION / STOP** if M1+M2 fails to beat `C1_v2_base` after one bounded mechanistic rescue, preserving exact causal Callgrind/objdump/timing evidence of the obstruction.
