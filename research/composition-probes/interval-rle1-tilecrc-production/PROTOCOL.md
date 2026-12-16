# Frozen Protocol: Guarded Production Transfer & Composition of Interval-Certified Pre-Tour RLE1 + L2-Hot Tile-CRC + Wide-Bitmask Spelling

- **Investigation:** `decoder-composition--interval-rle1-tilecrc-production`
- **Programme:** `decoder-composition`
- **Mechanism:** `guarded-interval-rle1-tilecrc-wide-spell-production`
- **Draws on (provenance):** `decoder-composition--bwt-interval-rle1-tilecrc-spell@7f060e134ec598cdba43ac40e6d804cee27eca76` (#3481)
- **Baseline pin (`origin/master`, post-#3468):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5`
- **Safety invariant:** `#![forbid(unsafe_code)]` across all added and modified code (zero new `unsafe`). Root `src/`, `Cargo.toml`, `Cargo.lock`, and `bench/workstation-queue.txt` remain untouched.

## 1. Research Question

Can transferring #3481's safe interval-certified pre-tour RLE1 + `#[cold]` L2-hot tile-CRC + zero-copy 16-code register-packed wide-bitmask collective spelling with packed-`u16` evacuation (`EW_V4`) into a clean, TLS-free, oracle-free, guarded production `OpenCells` candidate on post-#3468 `origin/master`:

1. Eliminate #3481's sequential `s.ll` copy overhead (via direct-into-`out` spelling in `decode_block`/`decode_block_compact` when `out.is_empty()`) and any guard-corpus overhead;
2. Survive **both** pooled scheduling (`BzReader::parallel_in_memory` lent at 2W and 4W post-#3468 `OpenCells`) **and** complete contiguous whole-output `decode_parallel` (returning a fresh contiguous `Vec<u8>` at 2W and 4W, charging allocation, verification, and final LE64 consumption) on Wikidata ×4 (`838,800,784 B`);
3. Deliver genuine additive gains over **each constituent independently** (`W` wide-bitmask + packed-`u16` evacuation alone vs `E` interval-RLE1 + tile-CRC alone vs `EW` composed) against unmodified shipped `origin/master` (`S`);
4. Pass 100% of the library unit test suite (`cargo test --release --locked --lib`), dedicated RLE1/periodic/seam/malformed parity tests, and all 6 off-Wikidata guard corpora (`text`, `text-x8`, `runs`, `pattern`, `records`, `random`); and
5. Produce an independently reviewable, exact-pin physical i9-10900K cooperative comparison (`bench/cooperative/bench-interval-rle1-tilecrc-i9.json`) ready for normal queue authority.

## 2. Arms (Zero-Dispatch Separate Full-LTO Binaries)

All arms are built from exact `origin/master` (`9a8eecd7d`) with identical Rust 1.99.1, `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`:

- **`S` (control):** unmodified shipped `origin/master` (`9a8eecd7d`, post-#3468 `OpenCells` 4–7W).
- **`W` (constituent 1 — wide-bitmask collective spelling + packed-`u16` evacuation):** zero-copy `split_at_mut(safe_top)` 16-code register-packed wide-bitmask spelling + packed-`u16` evacuation in `out_tail_tour.rs`, without pre-tour RLE1 or tile-CRC.
- **`E` (constituent 2 — interval-certified pre-tour RLE1 + L2-hot tile-CRC):** zero-TLS `InverseBwt::invert_runs_post_rle` + `interval_rle.rs` + `#[cold]` 32 KiB tile-CRC over stock scalar OSF spelling, plus direct-into-`out` sequential path.
- **`EW` (composed production candidate):** `W + E` cleanly composed via `InverseBwt::invert_runs_post_rle`, zero TLS, zero globals, `#![forbid(unsafe_code)]`, direct-into-`out` sequential path.
- **Stage 1 targeted refinement screen (kept only if clearly positive; negatives preserved):**
  - **`EW_T16`:** 16 KiB CRC tile (`CRC_TILE = 16 << 10`, L1d-hot) vs 32 KiB (`EW`).
  - **`EW_SKIP0`:** Skip redundant 16B literal copy when `k == prev` (adjacent non-literals) inside `spell_out_wide_u16` / `spell_evac_wide_packed`.

## 3. Measurement Contract & Complete Workloads

- **Primary workload:** Pinned `corpora/wikidata_x4.bz2` (`47,419,732 B`, 4× SHA-verified `corpora/wikidata.bz2` `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `838,800,784 B` decoded).
- **Complete public routes measured (every run checks exact output byte count and consumes all decoded bytes via wrapping LE64 fold):**
  1. `pool_lent_2w`: `BzReader::parallel_in_memory` (`2` workers, lent blocks consumed through EOF)
  2. `pool_lent_4w`: `BzReader::parallel_in_memory` (`4` workers, exercises post-#3468 `OpenCells` 4–7W)
  3. `whole_2w`: `decode_parallel` (`2` workers, fresh contiguous `Vec<u8>` allocated, verified, and consumed)
  4. `whole_4w`: `decode_parallel` (`4` workers, fresh contiguous `Vec<u8>`, post-#3468 `OpenCells` 4–7W)
  5. `seq_1w`: `BzReader::new` (`1` worker, verifies direct-into-`out` sequential transfer)
- **Guard corpora (exact pinned repo files, both `pool_lent_2w` and `whole_2w`):**
  - `text` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`, `ef63d469...`)
  - `text-x8` (8× concatenation of `text.bz2`)
  - `runs` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2`)
  - `pattern` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2`, `bc2b45e4...`)
  - `records` (`research/pooled-division/corpora/records.bz2`, `616e54bd...`)
  - `random` (`research/pooled-division/corpora/random.bz2`, `69a37c69...`)
- **Timing discipline (2-vCPU Linux VM diagnostic evidence — never a physical i9 claim):**
  - Fresh OS process per measurement (`os.wait4` exact user+sys CPU ms, monotonic wall ms, peak RSS KiB, minor page faults).
  - Interleaved round-reversed order across all arms (`A,B,C,D` then `D,C,B,A`), untrimmed paired geometric-mean ratios with 95% t-intervals and win counts.
  - Stage 1 refinement screen: 5 paired rounds on Wikidata ×4 (`pool_lent_2w`, `seq_1w`).
  - Stage 2 factored confirmation: 8 paired rounds on Wikidata ×4 (`pool_lent_2w`, `pool_lent_4w`, `whole_2w`, `whole_4w`, `seq_1w`) + 5 paired rounds per guard corpus (`pool_lent_2w`, `whole_2w`), PLUS dual-build check (`JCC-32B` alignment invariance on primary `pool_lent_2w` and `whole_2w`, 6 paired rounds).

## 4. Verification & Stopping Rules

- **Hard Gate 0 (Correctness & Safety):**
  - `#![forbid(unsafe_code)]` on all new/modified modules.
  - 100% pass on full `cargo test --release --locked --lib` in the staged candidate tree (including new periodic/seam/malformed/CRC-error parity tests).
  - Exact SHA-256 and byte-count parity against `libbzip2` (`bzip2 -dc`) and `S` across all 7 corpora × all routes (`seq`, `pool_lent`, `whole`, `decode_blocks`).
  - Exact `ErrorKind` parity on all 6 malformed fixtures in `research/composition-probes/fused-adaptive-open-stack/data/malformed/` plus synthetic truncated/bit-flipped/bad-CRC streams.
- **Stage 2 Decision Rule (for preparing physical i9 comparison):**
  - **PREPARE-I9:** Gate 0 passes 100%, `EW` beats `S` with 95% CPU CI upper bound `< 0.97` on primary `pool_lent_2w` Wikidata ×4, shows non-regressing (`<= 1.015` CPU/wall) behaviour on `whole_2w`, `pool_lent_4w`, `seq_1w`, and all 6 guard corpora, preserves peak RSS (`<= 1.01×`), and beats or matches both constituents (`W`, `E`) on the primary resident pool target.
  - **SPLIT-CANDIDATE / STOP:** If `EW` regresses a guard corpus or fails to beat `W` alone, diagnose causally, preserve negative findings, and prepare the i9 comparison only for the verified winning mechanism (or stop with preserved evidence if none clears).
- **Physical i9 Cooperative Plan (`bench/cooperative/bench-interval-rle1-tilecrc-i9.json`):**
  - Schema-2 `comparative-development` plan comparing `stock`, `w_spell`, `e_tile`, and `ew_prod` at unpinned i9 10T on Wikidata ×4 (both `BzReader::parallel_in_memory` lent and `decode_parallel` whole-output) plus guard corpora (`text`, `runs`, `pattern`, `records`, `random`), with frozen `score.py`, unit-tested `test_score.py`, `stage.py`, and `child.sh`.
