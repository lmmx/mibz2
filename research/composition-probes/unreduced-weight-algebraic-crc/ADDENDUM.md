# Post-#3178/#3183 Addendum Protocol: Coarse Cuts, Mechanism Attribution, Paid Acquisition, and Physical-Spend Gate

- **Investigation ID:** `decoder-composition--unreduced-weight-algebraic-crc`
- **Base frozen protocol:** [PROTOCOL.md](PROTOCOL.md) (preserved verbatim from `preserve/20261212T171702Z-b6e122/unreduced-weight-algebraic-crc` `418716e2`, reproduced verbatim on `origin/master` in [results_frozen.txt](results_frozen.txt)).
- **Why this addendum is required:** Between the original protocol freeze (`77b19c28`) and this completion (`4a099ad6`), two validation swarms merged `#3173`, `#3174`, `#3178`, and `#3183`:
  1. `#3178` (`research/composition-probes/deferred-placement/RESULT.md`) completed the physical i9-10900K deferred-placement diagnostic (`SUPPORTED`, strict reversal `(R − G) − (W − J) = 179.55 ms [176.52, 183.45]`). It proved that on fine Priority-N cuts (3.99M pieces/copy), worker split CRC costs `K − E = 39.37 ms` (`verify_ms` 43.19 -> 357.60 ms across 9 workers), but the single reader's split `Fold` costs `U − E = 184.36 ms` (> 2× the 83.88 ms 10 GB/s target), while full-block gathering (`G = 84.86 ms`) inflates IMC DRAM traffic 2.4× (2.64 vs 1.25 GB). Conversely, **coarse cuts** (`W`: `openings.tsv`, 193 pieces per large block, 45,167 pieces/copy, 3,953,892 CRC lookups/copy) match unsplit `E` (`31.90` vs `31.75 ms`, `verify_ms` `47.48` vs `43.19 ms`) at the lowest IMC traffic (`0.51 GB`).
  2. `#3183` (`docs/journal/2026-12-13-implementation-swarm-handoff.md`) established across four independent probes that phase-local speedups routinely vanish once acquisition/construction is charged inside the clock.

This addendum freezes four targeted experiments to settle every remaining uncertainty without altering any frozen verdict from [PROTOCOL.md](PROTOCOL.md).

## 1. Addendum Questions & Arms

### Suite A-Add1: Mechanism Attribution — Collective Algebra vs Strong Individual Short-Piece CLMUL (Workload A, 3,992,660 Priority-N pieces)
Isolates how much of `A4_wpip_physical_branchless`'s 4.66× speedup (`51.40 ms` vs `239.48 ms`) comes from table elimination vs collective order-independence and single per-block reduction:
- `A0_whole_oracle`: Contiguous whole-block `mibz2::crc::crc32` (28,004 table lookups).
- `A1_frag_baseline`: Per-piece `mibz2::crc::update_with` in logical order (191,735,268 table lookups).
- `A1b_short_clmul_logical`: Strong individual per-piece zero-table PCLMULQDQ + per-piece Barrett reduction in logical order (same sequential API contract as `crc::update_with`, 0 table lookups, 3,992,660 Barrett reductions).
- `A2_wpip_logical_rev`: Collective WPIP in reverse logical order (0 table lookups, 431 block reductions, 0 suffix buffer).
- `A4_wpip_physical_branchless`: Collective WPIP in contiguous physical row order (charges `O(K)` suffix-offset pass, 0 table lookups, 431 block reductions).
- Also reports exact operation counts (`table_lookups`, `pclmulqdq`, `barrett_reductions`) and algorithmic memory traffic bytes (payload reads + offset/order/suffix metadata reads & writes), plus exact contrast across `Storage::Natural`, `Storage::Stable`, and `Storage::Row`.

### Suite A-Add2: `#3178` Coarse-Cut Regime (`openings.tsv`, 45,167 pieces/copy, 3,953,892 CRC lookups)
Reconstructs `#3178`'s exact coarse-cut partition (`deferred-placement/openings.tsv`: 193 pieces in each of 233 large blocks, 1 piece in each of 198 small blocks = 45,167 pieces, 4,136 raw short pieces `< 32` carrying 49,260 bytes, 3,953,892 CRC lookups/copy), stored in physical row order (`W` layout), and compares:
- `W0_whole_oracle`: Contiguous `mibz2::crc::crc32`.
- `W1_coarse_frag_update_with`: `#3178` arm `W` worker CRC (per-piece `crc::update_with`).
- `W2_coarse_short_clmul_logical`: Individual per-piece zero-table CLMUL + Barrett in logical order.
- `W3_coarse_wpip_physical`: Physical-order WPIP (`A3` / `A4` with charged `O(K)` suffix pass).
- `W4_coarse_gather_then_whole`: `#3178` arm `J` worker gather + whole CRC.
- `W5_coarse_fold_only`: `#3178` arm `W` reader split `Fold` (no CRC).
- `W6_coarse_frag_crc_and_fold`: Per-piece `crc::update_with` + `Fold` in logical order.
- `W7_coarse_stack_tiled_clmul_fold`: 4 KiB stack-tiled continuous 4-lane CLMUL + aligned `Fold`.
- `W8_coarse_digest_plus_reverify`: Order-independent digest extraction + zero-payload re-verification (and marginal second-order cost `W8b`).

### Suite A-Add3: Fully Paid Acquisition & Delivery Dissection (Post-`#3183`)
1. **Streaming `Fold` separation (Workload A, 3.99M fine pieces):**
   - `D0_fold_only_logical`: `#3102` / `#3178` `Fold::feed` per piece in logical order (no CRC).
   - `D0b_stack_tiled_fold_only_4K`: 4 KiB L1d stack tile + 4-way unrolled aligned `Fold` (no CRC).
   - `D3_stack_tiled_clmul_fold_4K`: 4 KiB L1d stack tile + continuous 4-lane CLMUL + aligned `Fold`.
   - Separates tiling's seam-elimination speedup (`D0 - D0b`) from the true marginal cost of fused CRC (`D3 - D0b`), and compares `4 * D0b` and `4 * D3` against `#3178`'s 83.88 ms 10 GB/s target.
2. **Fully paid RLE1 pre-expansion pricing (Workload B Wikidata 0.99997× & Workload D Synthetic 6.52×):**
   - `B0_whole_expanded_oracle`: `crc32` on already-expanded contiguous buffer (lower bound, expansion uncharged).
   - `B0b_expand_then_whole_crc`: Full paid `expand_rle1` into contiguous buffer + `crc32` (charging full RLE1 expansion + output writes).
   - `B2_raw_edit_wpip_physical`: `raw_edit_wpip_verify_physical` with pre-extracted sparse edits.
   - `B2b_scan_edits_plus_raw_wpip`: Full paid raw scan detecting all 4-equal-plus-count sites per piece + computing `piece_exp_lens` + `raw_edit_wpip_verify_physical` (zero RLE1 expansion buffer allocated or written!).
   - Anchors all timings against **stock single-threaded `mibz2::decode_block`** on the same 431 Wikidata blocks on this exact VM.

### Suite A-Add4: Safety Hardening & Malformed-Input Verification
- Enforce explicit runtime slice/index bounds assertions before every `unsafe` SIMD loop in `algebra.rs` (`phys_offs.len() == k + 1`, `order` indices `< k`, monotonic offsets within `total_len`, `edit_ranges.len() == k + 1`, `pos_in_piece < raw_len`).
- Add adversarial unit tests covering: empty blocks (`N = 0`), 1-byte blocks, offsets exceeding `FAST_MAX_OFFSET` (`> 1 MiB` fallback path), every single-bit flip in both payload bytes and RLE1 count bytes, piece swaps, and exact parity between `#![forbid(unsafe_code)]`-equivalent scalar references and SIMD kernels.
- Report exact static table memory footprint (13.4 KiB vs `src/crc.rs` 16.0 KiB) and dynamic scratch memory per block.

## 2. Measurement Protocol & Physical-Spend Decision Rule

- **Environment:** Local 2-vCPU x86-64 Intel Xeon @ 2.30 GHz (`pclmulqdq`, `sse4.1`, `ssse3`, `avx2`), Rust 1.100.0 `--release`, interleaved paired rounds (`N = 7` warm + `N = 5` L3-cold with 64 MiB LLC eviction, reporting median, IQR, min/max, and GB/s).
- **Exactness gate:** 100% bit-exact CRC-32/BZIP2 and `Fold` parity on all 431 Wikidata blocks across Workloads A, B, C, Coarse-W, and Synthetic-D, plus 100% unit test pass.
- **Frozen Physical i9 Spend Decision Rule:**
  - A workstation i9 cooperative benchmark (`bench/cooperative/`) is justified **ONLY IF** one of the following holds with all acquisition costs charged inside the clock:
    1. **Coarse-cut paid win (`#3178`-admissible regime):** `W3_coarse_wpip_physical` beats `W1_coarse_frag_update_with` by **>= 10%** (`W1 / W3 >= 1.10`) on the 45,167-piece coarse-cut corpus (representing meaningful room above `#3178`'s already-observed `verify_ms = 47.48 vs 43.19 ms`), **OR**
    2. **Fine-cut single-reader rescue:** `D3_stack_tiled_clmul_fold_4K` reduces fine-cut `Fold + CRC` on 1 copy below **35 ms** (i.e., `4× <= 140 ms` on 1 VM core, plausibly competitive with `#3178`'s `83.88 ms` 10 GB/s target on a faster i9 core without full-block DRAM gather), **OR**
    3. **Production-decoder paid win:** Pre-expansion raw-edit verification (`B2b`) beats `B0b_expand_then_whole_crc` on real Wikidata blocks by **>= 10%** with edit-scan acquisition fully charged.
  - If none of (1)–(3) clears its threshold, record an explicit **NO i9 SPEND JUSTIFIED** verdict for production/workstation promotion, while documenting the confirmed capability boundaries where collective algebraic verification genuinely dominates (fine-cut worker verification 4.66×, RLE1-heavy pre-expansion, and multi-order zero-payload re-verification at 0.21 ms / 219×).
