# Protocol: AffixFlat Shared-Action Elimination × Direct-Slice-in-Scratch Zero-Stitch Touring

- **Investigation:** `decoder-composition--affix-flat-direct-chunk-nostitch`
- **Mechanisms:**
  1. `affix-suffix9-shared-action-flat` (`AffixFlat`): zero-DAG, zero-512KiB-arena immediate elimination keeping short words (`<= 15 B`) inline in `u128` node payloads inside `edges`, representing `LONG` words (`>= 16 B`) as shared-action 16-byte descriptors `(base_start: u32, base_len: u32, suffix: [u8; 8])` with `suffix_len` packed into `lens[code] = 128 | suffix_len` (`0..=8`), bypassing short-word `Dictionary` hashing while compacting & deduplicating only live `LONG` bases into L2-resident `spelling` (`<= 48 KiB` avg).
  2. `direct-slice-in-out-zero-stitch-rle1-tour` (`DirectSlice`): 8-lane absorbing-sentinel decoupled `Q`-step stack-batch edge traversal (`<= 2 KiB` stack batch, **0 B** tour tape, **0 B** lane slabs, **0 B** tails) that spells one lane at a time into continuous recycled variable-fill slices directly inside the block's scratch buffer (`s.ll`), completely eliminating `lanes.rs`'s 4 KiB slab copy, 197 MB chunk permutation, 190 MB backward tail-shift, and `Tour`'s 2.22 MB per-worker tape / +425 MB DRAM traffic, consumed in exact cycle order by single-pass AVX2 `unrle_spans` + 64 KiB L2-tiled PCLMULQDQ CRC32 directly into `out`.
- **Safety & isolation:** `#![forbid(unsafe_code)]` in all new modules; zero edits to repository `src/` (isolated scratch builds under `target/affix-nostitch/`).
- **Primary corpus:** pinned Wikidata `×4` (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `1,724` blocks, `838,800,784` decoded bytes; `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, ordered `u64` fold `2207528678264994632`).
- **Additional guards:** edge/periodic/pathological streams (empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic levels 1 & 9, doubling 880k, random 300k, all-256-byte, multi-stream, all-zeros RLE1 boundary straddles) + 50 malformed/truncated/bit-flipped streams checked for exact `Ok`/`Err` parity across `seq`, `BzReader`, and `decode_pooled`.

## Research Questions & Frozen Decision Rules

### Q1 — Structural Census of `AffixFlat` and `DirectSlice` (233 Open-admitted Wikidata blocks)
Measure exact distributions before finalizing inner parameters:
- `AffixFlat` short (`<= 15 B`) inline join share, `LONG + short (<= 8 B)` zero-copy affix hit rate, `LONG` base deduplication & compaction ratio (`temp_spelling` peak vs compacted live `spelling` vs stock `43.5 KiB` / `Flat` `313 KiB`), `inline16` code count vs stock (`1,059`) and `Flat` (`1,839`).
- `DirectSlice` span count, total slice slack inside `s.ll` (`<= 64 KiB`), and exact RLE1 boundary straddle count.

### Q2 — Matched 2×2 + Reference Factorial Across Actual Public Decoders
Each arm is compiled as a **monomorphized, zero-runtime-dispatch binary** (eliminating same-binary layout tax) with `-Copt-level=3 -Ccodegen-units=1 -Clto=fat` and `--cfg feature="pooled-division"`:
- `U`: Unpatched stock `mibz2` (`lanes::walk` + stock `endpoint.rs` + stock `unrle_in_place` / `finish`).
- `FT_REF`: Original `Flat × Tour` (`512 KiB` `Flat` + `2.22 MB` 96-`Vec` `Tour`) as the upper-bound CPU / high-RSS reference from PR #3072.
- `AF`: `AffixFlat` alone on stock `lanes::walk` (tests whether L2-resident `LONG` dedup + zero-512KiB-arena rescues `Flat` on `lanes::walk`, where standalone `Flat` failed in PR #3072).
- `DS`: `DirectSlice` alone with stock `endpoint.rs` (tests zero-tape decoupled 8-lane direct-in-scratch walk + zero-stitch streaming RLE1+CRC).
- `AF_DS`: Combined `AffixFlat × DirectSlice` (primary candidate).
- Plus parameter/design refinements (e.g. `Q in {32, 64}`, `N in {32, 64, 96}`, `SLICE in {8 KiB, 16 KiB}`, optional short-band `pairs` micro-cache vs zero-short-dedup) screened in Stage 1 before Stage 2 multi-route confirmation.

### Routes Tested (All Paid End-to-End Decoders)
1. `seq`: Public sequential `decode()` / `decode_block` (`OpenCells` + `finish_spans`)
2. `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8`: Public `BzReader::parallel_workers(1, 2, 3, 8)` (actual public streaming decoder!)
3. `pool_w1`, `pool_w2`, `pool_w3`: `decode_pooled` (`1, 2, 3` workers, zero serial scanner)

### Frozen Pre-Timing Exactness Gate (Mandatory Before Any Timing)
- 100% byte-for-byte parity on `wikidata x1` and `wikidata x4` across ALL arms and ALL routes.
- 100% byte-for-byte parity on all synthetic edge/periodic/RLE1-straddle streams and 100% `Ok`/`Err` parity on all 50 malformed/truncated/corrupt streams across `seq`, `bz_w2`, `pool_w2`.
- Isolated `cargo test --lib open::` + `rle::` passing on the winning candidate overlay.

### Frozen Adoption / Progression Criteria (VM Diagnostic Gate; No i9 Claim Without i9 Run)
- **Primary CPU criterion:** `AF_DS / U` paired process CPU `<= 0.940` on `seq`, `bz_w1..w3`, and `pool_w1..w3` (preserving `>= 80%` of `FT_REF`'s CPU win over `U`), AND winning `>= 6/7` balanced rounds.
- **Primary Memory / RSS criterion:** `AF_DS / U` peak `VmHWM` `<= 1.020` on ALL routes (including `bz_w8` and `pool_w3`), vs `FT_REF`'s `1.08–1.13x`, with **0 B** tour tape and `<= 96 KiB` retained `spelling` capacity.
- **Super-additivity check:** Compute interaction ratio $I = (AF\_DS / U) / ((AF / U) \cdot (DS / U))$ and per-stage dissection (`Pass1`, `Induce`, `Wire`, `Walk`, `RLE1+CRC`, `Scanner`).
- **Finite budget:** Stage 1 screen (5 rounds `seq` + `bz_w2` across parameter variants, `<= 15 min`), Stage 2 confirmation (7 balanced randomized rounds across full arm × route grid + 3-rep quiet stage & `schedstat` dissection). No physical i9 dispatch without passing VM gate and explicit separate registration.
