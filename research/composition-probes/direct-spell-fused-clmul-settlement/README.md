# Direct-Page Hoisted Spelling, Bounds-Free Chase, AVX2 Slot8, and Early-Break Fused PCLMULQDQ+RLE1 Page Settlement

**Investigation:** `decoder-composition--direct-spell-fused-clmul-settlement`  
**Mechanism:** `direct-page-hoisted-u16-evac-fused-clmul-rle1-settlement`  
**Status:** Verified locally (deterministic Callgrind + exploratory VM ablations + full byte-exact, malformed, and B5 verification); packaged for physical i9-10900K qualification (`bench/cooperative/bench-direct-spell-fused-clmul-i9.json`).

---

## 1. Motivation & Starting Evidence

Physical `#3437` (`pool-ideal-delivery`, i9-10900K, 10T, Wikidata ×4 = 838.8 MB) established:
- `paid-lend` baseline: `131.91 ms` (`6.36 GB/s`), `5.61 Gcyc`, `13.24 Gins`, IPC `2.36`, `0.84M` LLC misses, `109 MiB` RSS.
- `priority: "CE"`: Construction (`C`, `-4.81 Gins`, 35.4%) and Emission (`E`, `-4.05 Gins`, 29.8%) together account for **65.2% of all instructions** (`-8.87 Gins`) and move `137.26 -> 92.21 ms` even while paying an 838.8 MB replay copy (`-12.02%` super-additive interaction).

Physical `#3446` (`osf-page-settlement`, i9-10900K, 10T, Wikidata ×4, 20 pairs) established:
- Local 8 KiB page settlement cleared `DEVELOP-PAID` (`earn/stock = 0.9742 [0.9667, 0.9818]`), while revealing `earn/local = 1.0147` due to running a separate `find_runs_avx2` scan over every 8 KiB chunk.

Contemporary `v0.5.29` Callgrind profiling on `wikidata.bz2` (`3,449.51M` total `Ir`, `3,377.41M` decoder-only `Ir`, 233 Open blocks = 99.9999% of bytes) exposed five directly composable overheads across `C1`, `E1`, `E2`, and `R`:
1. **`E2` (`650.21M Ir` + `memcpy`)**: Stock `spell_out_u16_v2` copies every 512B tail page into a stack `[u16; 256]`, widens evacuated pages from `u16` to `u32` (2× traffic), checks bounds per code, and dispatches GLIBC `memcpy` on ~1.71M `LONG` words.
2. **`R` (`186.98M Ir` + `~221M` `memmove` + `12.95M` L1d read misses)**: Whole-block `unrle_in_place` re-reads the entire ~900 KiB block from L2/L3 for `find_runs_avx2`, shifts via `memmove`, then re-reads again for `clmul_update`.
3. **`E1` (`316.86M Ir`)**: `run_out_u16_v2` executes `61.8M` instructions of per-step `*links.get((x & mask) as usize)?` bounds checks plus scalar 8×`u64` quantum packing despite `Kernel::finish` wiring all `m` entries strictly into `0..m`.
4. **`C1` (`502.23M Ir`)**: `construct_first_slot8` runs a 14.9M-record `records_injective` pre-scan (avoidable in O(256) from `seq_to_unseq`) and emits SSE2 2×16B iota stores with per-run `out[cur..cur+32]` bounds checks despite `OutQMeta`'s 32-byte chunk guard zone.

---

## 2. Implemented Architecture (`candidate.patch`)

Five orthogonal, B5-audited changes composed into one clean overlay (leaving root `src/` untouched):

1. **Direct-page 2×-unrolled hoisted spelling + packed-`u16` evacuation + inline `copy_long_slice` (`src/open/out_tail_tour.rs`)**:
   - Reads little-endian `u16` code pairs directly from the tail of `out` via `out.split_at_mut(safe_top)` with zero intermediate page copy.
   - Hoists `d + cnt * INLINE <= safe_top` once per 256-code page, loads two `u16` codes per `u32` read, and tests both lengths with a single `((l0 | l1) & 0x80) == 0` branch (`INLINE == 16`, `LONG == 0xFF`).
   - Evacuates remaining pages directly into dead `edges` as packed `u16` bytes (`edges_as_bytes_mut`, half the memory traffic, zero scalar widening).
   - Replaces GLIBC `memcpy` PLT calls on unclamped `LONG` words (`len >= 16`) with inline 32B/16B `copy_long_slice`.
2. **Bounds-free 8-lane chase + direct 64B quantum write (`src/open/out_tail_tour.rs`)**:
   - `run_out_u16_v2_fast` uses the `Kernel::finish` invariant `(e & mask) < m` (`*links_ptr.add(...)`) and `write_u16_quantum32_fast` (direct 64B non-overlapping copy on little-endian targets).
3. **Local 8 KiB L1-hot RLE1 + early-break AVX2+PCLMULQDQ settlement (`src/open/out_tail_tour.rs`, `src/crc.rs`, `src/bwt.rs`, `src/lib.rs`)**:
   - `PageSettlement<FUSED>` settles every ~8 KiB of freshly spelled bytes while hot in L1d, with exact 4-byte seam carry, deferred settlement on tail-page collision, and clean retry from retained `Runs` on short cycles, `>2n` expansion, or unfinished terminal quartets.
   - `clmul_update_clean_rle1_avx2` (`FUSED = true`) fuses 256-bit AVX2 quartet detection (`vpcmpeqb` + `vpmovmskb`) with 128-bit VEX PCLMULQDQ CRC-32 folding in one pass and breaks immediately on the first 64B block containing a quartet (0 wasted CRC work on chunks requiring expansion).
4. **O(256) `Runs::injective` + branchless AVX2 `process_chunk_slot8_avx2` (`src/runs.rs`, `src/open.rs`)**:
   - `seq_is_injective(&b.seq_to_unseq, b.eob)` proves injectivity in O(256), eliminating the 14.9M-record pre-scan.
   - `process_chunk_slot8_avx2` emits one `vpbroadcastw + vpaddw + vmovdqu` 32B store per thin run with zero per-run bounds checks (B5-verified via `out.len() >= 2048` and `OutQMeta`'s 32B guard zone).

### Abandoned Variants (Recorded Honestly)
- **`w == 1` branch in `process_chunk_slot8`**: regressed `+21 ms` (`297.54 -> 318.84 ms`) from ~23.5% branch misprediction on 14.9M records; replaced by branchless AVX2 32B store.
- **128-bit XMM non-early-break `clmul_update_detect_rle1`**: cost `242.7M Ir` vs `187.7M Ir` unfused because XMM bit-packing took 32 ops/64B and folded CRC even on chunks with quartets; replaced by 256-bit AVX2 early-break `clmul_update_clean_rle1_avx2`.

---

## 3. Local Evidence (Deterministic Callgrind + Exploratory VM)

### 3.1 Deterministic Callgrind (`wikidata.bz2`, real `OpenCells` 2T, `--cache-sim=yes`)

| Stage | Stock (`m0`) Ir | `full+unfus` (`m4`) Ir | `full+fus2` (`m5`) Ir | Delta (`m5 - m0`) | `m0` D1mr | `m5` D1mr |
|---|---:|---:|---:|---:|---:|---:|
| `S:huff_decode` | 309.02M | 310.31M | 310.31M | +1.28M | 0.53M | 0.53M |
| `M:mtf_rle2_front` | 422.06M | 422.06M | 422.06M | +0.00M | 0.90M | 0.90M |
| `C1:slot8_pass1` | 502.23M | 402.52M | 402.52M | **-99.71M (-19.9%)** | 0.55M | 0.55M |
| `C2:induced_dict` | 584.40M | 584.89M | 584.89M | +0.50M | 3.22M | 3.22M |
| `C3:wire_edges` | 82.12M | 82.50M | 82.12M | +0.00M | 1.00M | 1.00M |
| `E1:8lane_chase` | 316.86M | 226.90M | 226.90M | **-89.97M (-28.4%)** | 23.29M | 23.28M |
| `E2:spell+evac` | 650.21M | 454.07M | 454.07M | **-196.13M (-30.2%)** | 1.98M | 4.08M |
| `R:rle1+crc` | 186.98M | 198.57M | 183.72M | **-3.25M (-1.7%)** | **6.56M** | **1.74M** |
| `L:libc_mem` | 257.75M | 36.10M | 36.62M | **-221.14M (-85.8%)** | **6.39M** | **1.06M** |
| `H:harness_hash` | 72.10M | 72.10M | 72.10M | +0.00M | 3.28M | 3.28M |
| `O:other` | 48.99M | 50.89M | 50.89M | +1.90M | 0.18M | 0.18M |
| **TOTAL** | **3,449.51M** | **2,854.80M** | **2,840.20M** | **-609.31M (-17.66%)** | **48.16M** | **39.93M (-17.10%)** |
| **Decoder-only (ex hash)** | **3,377.41M** | **2,782.70M** | **2,768.10M** | **-609.31M (-18.04%)** | **44.88M** | **36.65M (-18.34%)** |

Memory references (`m0` -> `m5`): `Dr` `752.32M -> 529.51M` (**-29.62%**), `Dw` `493.65M -> 304.24M` (**-38.37%**), `D1mr` `48.16M -> 39.93M` (**-17.10%**), `D1mw` `11.67M -> 11.43M` (**-2.08%**). Compared to unfused settlement (`m4`), early-break fused AVX2+PCLMULQDQ (`m5`) saves a further `-14.60M Ir` and `-20.90M Dr`.

### 3.2 Exploratory VM Paired Ablation (`OpenCells` 2T, 12 rounds, `wikidata.bz2`)

> **Note:** VM timings are exploratory only and do not substitute for physical i9 qualification.

| Arm | Median (ms) | Geo Ratio vs Stock [95% CI] | Wins | Delta |
|---|---:|---|---:|---:|
| `0:stock` | 312.70 | `1.0000 [1.0000, 1.0000]` | — | +0.00 ms |
| `1:direct_v2` | 294.08 | `0.9399 [0.9192, 0.9611]` | 11/12 | -18.62 ms |
| `2:dir_v2+unfus` | 297.36 | `0.9459 [0.8934, 1.0014]` | 10/12 | -15.34 ms |
| `3:dir_v2+fus2` | 289.85 | `0.9511 [0.8669, 1.0434]` | 11/12 | -22.85 ms |
| `4:full+unfus` | 285.96 | `0.8963 [0.8726, 0.9206]` | 12/12 | -26.74 ms |
| **`5:full+fus2`** | **280.63** | **`0.8852 [0.8644, 0.9066]`** | **12/12** | **-32.07 ms (-11.48%)** |

Guard corpora (`5:full+fus2` vs `0:stock`, 10 rounds): `runs.bz2` `3.34 ms vs 3.50 ms` (7/10 wins), `pattern.bz2` `9.36 ms vs 9.70 ms`, `records.bz2` `34.00 ms vs 32.70 ms` (`1.0060 [0.9613, 1.0527]`, 5/10 wins).

### 3.3 Verification Summary
- Library test suite on staged candidate: all tests passing including `direct_spell_tests::*`, `crc::tests::fused_clmul_detect_rle1_exhaustive`, `open::b5::*`, `open::checks::*` (with AVX2 slot8), `open::allocation_tests::*`, `rle::tests::*`, and `pooled::tests::*`.
- Byte-exact parity vs `libbzip2` across all modes (`seq` + `OpenCells-2T` + `BzReader::parallel_in_memory`) on all 7 corpora (`wikidata.bz2`, `text.bz2`, `runs.bz2`, `pattern.bz2`, `random.bz2`, `records.bz2`, `text-x8.bz2`).
- Malformed-input `ErrorKind` parity on all 6 `research/composition-probes/fused-adaptive-open-stack/data/malformed/*.bz2` fixtures.
- Zero `vzeroupper` instructions inside hot loops of `process_chunk_slot8_avx2` and `clmul_update_clean_rle1_avx2`.
- Full B5 memory-safety proof in [B5.md](B5.md).

### 3.4 Post-Review Soundness Repairs & 0.5.31 Direct-Placement Composition (`682f189a` base)

Following independent exact-head review at `ceec7138048f` (`Verdict: NOT FIT TO QUEUE`, reviewer `321db5b750bb3500`), all three blocking soundness defects and all four non-blocking nits were repaired and verified on top of 0.5.31 `origin/master` (`682f189a`, which ships guarded direct placement in `decode_parallel`):

1. **Strict in-bounds GEP in `spell_codes_until_long`:** replaced `while p_cur.add(4) <= p_end` with `let pair_end = p_cur.add(((cnt - start_wi) & !1) * 2); while p_cur < pair_end`, eliminating past-the-end pointer arithmetic on both even and odd slices. Verified under Miri on zero-slack `Box<[u8]>` buffers (`miri_spell_codes_until_long_exact_even_and_odd_slices`).
2. **Sound safe helpers:** `write_u16_quantum32_fast` now takes `dst: &mut [u8; 64]` (statically checked) and `copy_long_slice` enforces `assert_eq!(dst.len(), len)` unconditionally (zero-cost in release; elided at all call sites).
3. **Complete `Runs::injective` reset on reuse:** cleared `injective = false` in every `Runs` mutator (`load_shared`, `records_mut`, `front_with_syms`, `front_scalar_with_syms`, `front_avx2`, `front_compact_with_syms`, `front_scalar_compact_with_syms`, `front_avx2_u8`) and verified with `miri_runs_reuse_resets_injective_flag` under Miri and native tests.
4. **Nits resolved:** gated `process_chunk_slot8_avx2` on `feature = "out-scratch-flat"` (zero warnings under `cargo check --locked --no-default-features`), aligned `B5.md` §3 prose with `src/crc.rs`, fixed `SeqRouted::invert_and_unrle_runs` `open_blocks` test counter on `NotHandled`, and added `PYTHONPATH` to the `unittest` reproduction command.
5. **0.5.31 `placed::contiguous` direct-placement composition (zero new `unsafe`):** wired `invert_and_unrle_runs` into `placed::contiguous::Decoder::plan` and `Buffer::finish` so settled blocks (`unfused`, `fused`) skip both the `rle::plan` L2/L3 re-scan and the `Buffer::finish` RLE1+CRC pass (pure `dst.copy_from_slice`), while `direct` isolates C1+E1+E2 on stock `rle::plan + finish`.
6. **Miri & debug-assert verification:** all 289 library tests pass in debug-assert mode (`cargo test --locked --lib`), and all six Miri witnesses (`miri_open_kernel_small_columns`, `miri_slot8_default_a6a_parity_and_batch_straddle_mark`, `miri_clmul_detect_rle1_boundaries`, `miri_runs_reuse_resets_injective_flag`, `miri_spell_codes_until_long_exact_even_and_odd_slices`, and `-C target-feature=+avx2` `miri_slot8_avx2_and_injective_boundaries`) pass under nightly Miri.

---

## 4. Frozen Physical i9-10900K Qualification Contract

- **Recipe:** [bench/cooperative/bench-direct-spell-fused-clmul-i9.json](../../../bench/cooperative/bench-direct-spell-fused-clmul-i9.json)
- **Validator:** `just validate-bench-direct-spell-fused-clmul-i9` (`.just/bench.just` + `validate.py`, discovered by `bench/ab_recipe_ci.py`).
- **Workload:** Unpinned i9-10900K, 10T, public Rust `mibz2::decode_parallel(&data, 10)` returning a complete contiguous `Vec<u8>` on top of 0.5.31 direct placement across five pinned corpora:
  - Primary focal workload: `research/composition-probes/prefix-budget-placement/wikidata-x4.concat` (`47,419,732` B input → `838,800,784` B output, SHA-256 `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`, `ab` hash `0bb184f44d120804`).
  - Guards: `corpora/wikidata.bz2` (`a8830caee5c511a6`), `text-x8.bz2` (`826eacf18008d332`), `text.bz2` (`fc777964fd9417b8`), `random.bz2` (`bb2c86aa2b3fdab2`).
- **Grid:** 2 batches × 8 paired rounds + 1 warmup = 16 pairs/cell, 4 arms (`stock`, `direct`, `unfused`, `fused`), `batch_seconds = 1000`, `budget_seconds = 2000` (`expect=34m`, calibrated from `#3529` / `#3502`).
  - `stock`: completely unpatched 0.5.31 `HEAD` (`stock-child`, 4.868 GB/s direct placement).
  - `direct`: direct-page 2× hoisted spell + packed-`u16` evac + `copy_long_slice` + `run_out_u16_v2_fast` + `process_chunk_slot8_avx2` + O(256) `Runs::injective`, on stock `placed::contiguous` `rle::plan + finish`.
  - `unfused`: `direct` + local 8 KiB `PageSettlement<false>` wired into `placed::contiguous`.
  - `fused`: `direct` + local 8 KiB `PageSettlement<true>` (early-break AVX2+PCLMULQDQ) wired into `placed::contiguous`.
- **Pre-data decision rule (`score.py`, `test_score.py` 8/8):**
  - Hierarchical selection across `SHIP-FUSED` → `SHIP-UNFUSED` → `SHIP-DIRECT`: requires `wikidata-x4` `api_s` point `<= 0.97` and `hi < 1.0` (>5.0 GB/s on top of 0.5.31's 4.868 GB/s), non-inferiority to simpler constituents (`lo <= 1.0`), no primary `wall` regression (`lo <= 1.0`), no guard regression `> 5%` (`lo <= 1.05` on `api_s` and `wall` across `wikidata`, `text-x8`, `text`, `random`), and bounded median peak RSS (`<= 1.10x` on `wikidata-x4`, `<= 1.15x` on guards).
  - Otherwise `WALL-CONFLICT` / `GUARD-CONFLICT` / `MEMORY-CONFLICT` / `RETIRE` / `UNRESOLVED`.

## 5. Reproduction

```bash
# Stage and test candidate locally without touching root src/
python3 research/composition-probes/direct-spell-fused-clmul-settlement/stage.py target/ds-test probe
cargo check --locked --no-default-features --manifest-path target/ds-test/Cargo.toml
cargo test --locked --manifest-path target/ds-test/Cargo.toml --lib

# Compiled-child validation across both batches + unit tests
python3 -B research/composition-probes/direct-spell-fused-clmul-settlement/validate.py

# Verify score.py unit tests and carry check
PYTHONPATH=research/composition-probes/direct-spell-fused-clmul-settlement \
  python3 -m unittest research/composition-probes/direct-spell-fused-clmul-settlement/test_score.py
python3 research/composition-probes/direct-spell-fused-clmul-settlement/score.py --carry <READY_PIN>
```
