# Frozen Experimental Protocol: Collective Algebraic Verification of Fragmented Decompression

- **Investigation ID:** `decoder-composition--unreduced-weight-algebraic-crc`
- **Mechanisms:**
  1. `unreduced-weight-clmul-inner-product` (WPIP: degree-bounded unreduced 63-bit suffix weights + left-zero-padded 16B chunks + 4-lane unreduced 256-bit accumulators + single per-block reduction)
  2. `raw-rle1-edit-algebra-verify` (pre-expansion verification directly from raw BWT pieces + Persistent III untrimmed weighted count vertices via geometric-series polynomial table `REP_POLY[256]`)
  3. `tiled-gather-fused-clmul-delivery` (consumption-fused L1d-hot 4 KiB/16 KiB tiled gather + continuous 4-lane 64B CLMUL carrying `(x0..x3)` across tiles with single per-block reduction; plus order-independent pre-placement piece-digest re-verification for dual/multi-order streams)
- **Draws on (pinned to `origin/master` `77b19c28a840b7ca011271ae58872c08c62cb873`):**
  - `research/composition-probes/deferred-placement/GEOMETRY.md` (PR #3103)
  - `research/composition-probes/deferred-placement/README.md` (PR #3102)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-inverse-relocation.md` (Persistent III weighted relocation)
  - `src/crc.rs` (shipped CRC-32/BZIP2 implementation)

## 1. Question

Can fundamentally different collective verification mechanisms eliminate the severe CRC fragmentation penalty documented in PR #3103 (191,735,268 table lookups vs 28,004 whole-block on 3,992,660 Priority-N pieces; mean 52.5 B/piece; 95.45% `< 128 B`) across **actual decoder-derived pieces** on `corpora/wikidata.bz2`, when **all** acquisition costs (suffix-offset computation, weight generation, edit patching, piece descriptor traversal, and full memory traffic) are charged?

Specifically, we settle four concrete uncertainties:
1. **Algorithmic & memory-order separation (Standalone Verification):** On row-ordered physical piece buffers (both Priority-N 3.99M pieces and PR #3102 12,068 dual-order pieces), how much of the fragmentation penalty is eliminated by **WPIP** in physical order vs logical order vs shipped `crc::update_with`, and how close does it get to the whole-block contiguous `crc::crc32` oracle?
2. **Pre-expansion algebraic verification (Persistent III untrimmed weighted vertices):** Can `raw-rle1-edit-algebra-verify` verify exact expanded CRC-32/BZIP2 directly from **raw (pre-RLE1) untrimmed Priority-N pieces** (recovering all 1,863 trimmed/dropped raw bytes and handling counts at byte 0 of a piece) without expanding or reading RLE1 run bytes, and what is its exact cost vs expanded verification?
3. **Consumption-fused delivery vs pre-placement verification:** When the consumer requires either (a) a contiguous decoded block buffer (`decode_parallel` contract) or (b) PR #3102's 8-byte-aligned streaming `Fold` over logical slices, does **L1d-tiled gather-fused continuous 4-lane CLMUL** beat both naive per-piece `update_with` and unfused gather + whole-block CRC / physical-WPIP + gather?
4. **Multi-order / dual-order re-verification (PR #3102):** When one physical rendering serves multiple logical piece orders (PR #3102's 233 changed blocks, 12,068 pieces, 2 valid orders), what is the paid cost of order-independent pre-placement piece-digest construction plus zero-payload algebraic re-verification of alternate orders?

## 2. Workloads (Actual Decoder-Derived Pieces)

All measurements use the pinned Wikidata corpus (`corpora/wikidata.bz2`, sha256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes):

1. **Workload A — Priority-N Trimmed (PR #3103 exact reproduction):**
   - 431 blocks, 3,992,660 total pieces (2,162,394 early + 1,830,266 late gaps), 209,700,196 expanded bytes, stored contiguously in **row order** (`Storage::Row`, matching PR #3103) with logical permutation `order[]`.
   - Exact census cross-check: `table_lookups = 191,735,268`, `whole_lookups = 28,004`, `crc_short = 3,810,930`.
2. **Workload B — Priority-N Untrimmed Weighted Vertices (Persistent III):**
   - Same 431 blocks and Priority-N half-selector links, **without** trimming at 4-equal-plus-count sites (`2,162,434` early spans + late gaps), attaching Persistent III's exact weighted count edits `(pos_in_piece, prev_byte, count)` to raw pieces — including count edits at byte 0 of a piece!
   - Stored in raw (pre-RLE1) row order; verified directly against every block's exact expanded CRC-32/BZIP2!
3. **Workload C — Dual-Order Deferred Placement (PR #3102 exact reproduction):**
   - 431 blocks (233 changed blocks with 12,068 pieces, 198 trivial blocks), one row-ordered physical rendering, verified under **both** `order[0]` (original) and `order[1]` (alternate), matching both block CRCs and both independent `Fold` sums (`folds[0].wrapping_mul(4) == 2207528678264994632`).
4. **Workload D — RLE1-Heavy Stress & Adversarial Exactness Suite:**
   - Exhaustive short lengths `0..=257` across all byte alignments `0..16`, all split boundaries, single-byte pieces (`L_p = 1`), zero-length pieces, count edits at index `0`, `c = 0` deletion, `c = 1` neutral rewrite, `c = 255` max expansion, chained consecutive count edits, single-bit corruption detection (every 1-bit flip must fail CRC verification), and synthetic runs-heavy blocks (large RLE1 expansion ratio).

## 3. Exactness & Safety Contract

- **Exact CRC-32/BZIP2 semantics:** Every arm MUST produce the exact `b.crc` for all 431 blocks of `wikidata.bz2` (and all 12 stream combined CRCs, plus both orders on Workload C, plus 100% pass on Workload D including single-bit corruption rejection).
- **Exact `Fold` semantics:** Every streaming `Fold` arm MUST match PR #3102's reference 8-byte-aligned block `Fold` on all 431 blocks (and both orders on Workload C).
- **Memory safety:**
  - All data-structure setup, piece extraction, offset construction, and scalar reference implementations are safe Rust.
  - SIMD kernels (`pclmulqdq,sse4.1,ssse3,sse2`) have explicit pointer-bound invariants documented in code (16-byte slack invariant on physical buffer end, verified by `assert!` before entering `unsafe` blocks, plus runtime `is_x86_feature_detected!` dispatch and scalar parity tests).
- **Full paid cost accounting:**
  - Every timed arm includes: suffix-offset calculation (for physical-order WPIP), weight lookups/multiplication, edit list traversal, piece descriptor indexing, memory reads/writes, and final block reduction.
  - Precomputed static constant tables (`POW_LO`, `POW_HI`, `REP_POLY`, `RIGHT_REV`) are compile-time / once-per-process constants (just like `src/crc.rs`'s static 16 KiB `TABLES`), with their exact byte footprints reported.
  - No arm may reuse pre-hashed results across timed rounds; L3-cold measurements explicitly evict LLC (64 MiB flush buffer) between rounds.

## 4. Arms & Decision Rules

### Standalone Verification (Workload A: 3.99M Priority-N pieces, row-ordered)
- `A0_whole_oracle`: `mibz2::crc::crc32` on contiguous logical buffer (lower bound).
- `A1_frag_baseline`: `mibz2::crc::update_with` per piece in logical order (PR #3103 baseline).
- `A2_wpip_logical`: WPIP in logical order (streaming suffix decrement, 0 data table lookups).
- `A3_wpip_physical`: O(K) suffix-offset pass + WPIP in contiguous physical row order.
- `A4_wpip_physical_2x`: 2-piece interleaved WPIP in contiguous physical row order (ILP saturation).
- `A5_wpip_physical_safe_table`: Portable safe-Rust unreduced-weight / precomputed-shift reference (measures SIMD vs algorithmic contribution).

### Pre-Expansion Verification (Workload B: Untrimmed Priority-N raw pieces + Persistent III weighted vertices)
- `B1_expand_then_whole`: expand raw pieces to logical buffer + `crc32` oracle.
- `B2_raw_edit_wpip_physical`: O(K) expanded suffix-offset pass + `raw-rle1-edit-algebra-verify` directly over raw physical-order pieces + sparse weighted edits (zero RLE1 expansion!).
- `B3_synthetic_runs_contrast`: same comparison on a synthetic RLE1-heavy corpus (high expansion ratio) to expose the exact scaling crossover.

### Consumption-Fused Delivery (Workload A: 3.99M pieces, row-ordered)
- **Contiguous Output Delivery (`dst[0..N]` + exact CRC):**
  - `C1_gather_then_whole_crc`: gather pieces into `dst`, then `crc::crc32(&dst)`.
  - `C2_gather_fused_frag_crc`: gather pieces while calling `crc::update_with` per piece (naive fusion).
  - `C3_phys_wpip_then_gather`: `A4_wpip_physical_2x` + gather pieces into `dst`.
  - `C4_tiled_gather_clmul`: gather into `dst` with L1d-hot 4 KiB / 16 KiB tiled continuous 4-lane 64B CLMUL (carrying `x0..x3` across tiles, 1 reduction per block).
- **Streaming `Fold` Delivery (PR #3102 `Fold` + exact CRC, no full contiguous copy):**
  - `D1_frag_crc_and_fold`: per-piece `crc::update_with` + `Fold::feed` in logical order.
  - `D2_phys_wpip_and_fold`: physical-order WPIP + logical-order `Fold::feed`.
  - `D3_stack_tiled_clmul_fold`: gather pieces into a 4 KiB L1d-hot stack tile, flush continuous 4-lane 64B CLMUL + aligned 8-byte `Fold` per tile (zero seam-carry byte tail until block end!).

### Dual-Order Pre-Placement Re-Verification (Workload C: PR #3102 12,068 pieces, 2 orders)
- `E1_both_orders_frag`: PR #3102's `crc::update_with` over both `order[0]` and `order[1]`.
- `E2_both_orders_wpip_phys`: physical-order WPIP twice (for `order[0]` and `order[1]`).
- `E3_digest_once_reverify_both`: compute order-independent 32-bit piece digests `(C_p, L_p)` ONCE in physical order (zero-table CLMUL), then verify BOTH `order[0]` and `order[1]` algebraically from the 12,068 digests alone (zero payload reads on second order!).

### Measurement & Decision Rule
- **Environment:** Local 2-vCPU Intel Xeon @ 2.30 GHz (`pclmulqdq`, `sse4_1`, `ssse3`, `avx2`), Rust 1.99.1 `--release`, interleaved paired rounds (`N = 7` warm rounds + `N = 5` L3-cold rounds with 64 MiB LLC eviction, reporting median, IQR, min/max, and GB/s).
- **Success criteria (exploratory capability establishment on local hardware; no i9/production claim without target-machine confirmation):**
  1. 100% bit-exact CRC-32/BZIP2 and `Fold` parity across all 431 blocks, all workloads, and all adversarial tests (including 100% single-bit flip rejection).
  2. On Workload A (3.99M Priority-N pieces), demonstrate **>= 3x speedup** over `A1_frag_baseline` (eliminating the 191.7M-lookup cliff) and quantify the remaining gap vs `A0_whole_oracle` in exact cycles/byte, GB/s, and table lookups (`0` vs `191.7M`).
  3. On Workload B, demonstrate 100% exact verification of untrimmed Persistent III pieces (including byte-0 count edits) directly from raw bytes without RLE1 expansion.
  4. On Workloads A/C (delivery & dual-order), determine cleanly from measured paid times WHICH mechanism actually wins in each consumer regime (pre-placement standalone, contiguous output delivery, streaming `Fold` delivery, and multi-order re-verification), documenting any arm that loses honestly.
- **Finite budget:** Single bounded session within the 2-hour lease; no workstation queue dispatch or production `src/` changes.
