# Collective Algebraic Verification of Fragmented Decompression (`unreduced-weight-algebraic-crc`)

**Investigation:** `decoder-composition--unreduced-weight-algebraic-crc`  
**Mechanisms:** `unreduced-weight-clmul-inner-product` (WPIP), `raw-rle1-edit-algebra-verify`, `tiled-gather-fused-clmul-delivery`  
**Protocols:** Frozen baseline [PROTOCOL.md](PROTOCOL.md) (preserved from `preserve/20261212T171702Z-b6e122/unreduced-weight-algebraic-crc` at `418716e2`, reproduced in [results_frozen.txt](results_frozen.txt)); post-`#3178`/`#3183` addendum [ADDENDUM.md](ADDENDUM.md) (frozen at `233f5151`, measured in [results_addendum.txt](results_addendum.txt) and [results_addendum_v2.txt](results_addendum_v2.txt)).  
**Verdict:** **CAPABILITY ESTABLISHED LOCALLY; NO PHYSICAL i9 SPEND JUSTIFIED** on current `origin/master`.

## 1. Summary of Findings

On pinned Wikidata (`corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes), all four mechanisms match `mibz2::crc::crc32`, every block header `b.crc`, every stream combined CRC, and `#3102`/`#3178`'s exact 8-byte `Fold` (`fold[0] * 4 = 2207528678264994632`) across 431/431 blocks and 4/4 adversarial unit-test suites (lengths `0..=300`, empty/1-byte blocks, `> 1 MiB` offset fallback, byte-0 RLE1 count edits, `c ∈ {0, 1, 255}`, 100% single-bit flip and piece-swap rejection).

1. **Fine-cut standalone verification (`#3103`, 3,992,660 Priority-N pieces, Row layout):**
   - WPIP (`A4_wpip_physical_branchless`) eliminates all **191,735,268** slicing-by-16 data table lookups to **0**, collapses 3.99M per-piece reductions to **431** block reductions, and processes payload bytes sequentially in contiguous physical row order using degree-bounded unreduced 63-bit suffix weights (`POW_HI_X32[h] * POW_LO[l]`, 1 `pclmulqdq`, 8 KiB L1d tables) plus an explicit charged `O(K)` suffix-offset pass (`8.34 ms`).
   - L3-cold time drops from **239.48 ms** (`A1`, 0.88 GB/s) to **51.40 ms** (**4.66×**, 4.08 GB/s; **54.12 ms / 4.40×** after adding runtime bounds hardening), clearing the frozen `>= 3×` gate and eliminating **87.8%** of the fragmentation penalty over whole-block `A0` (`25.39 ms`, 8.26 GB/s).
   - **Collective algebra vs individual short-piece SIMD attribution:** A strong individual zero-table per-piece CLMUL + Barrett drop-in (`A1b_short_clmul_logical`) achieves only **1.49×** (`160.20 ms` on Row), because it still pays 3.99M serial Barrett reductions and 209.7 MB of scattered physical reads. Collective unreduced accumulation in logical order (`A2`) reaches **1.96×** (`121.32 ms`). Order-independent contiguous physical traversal (`A4`) provides the decisive second jump to **4.40×** (`54.12 ms`) and is **layout-invariant** (`54.12 ms` Row, `55.72 ms` Stable, `54.81 ms` Natural). Even on `Natural` (zero scatter), collective WPIP beats individual short-piece CLMUL by **1.48×** (`54.81` vs `81.17 ms`).
2. **`#3178` Coarse-cut regime (`openings.tsv`, 45,167 pieces/copy, 3,953,892 lookups):**
   - Physical WPIP (`W3b = 27.48 ms`, `W3 = 27.88 ms`, 7.52–7.63 GB/s) beats per-piece `crc::update_with` (`W1 = 33.99 ms`, 6.17 GB/s) by **1.22–1.24×**, closing ~64–69% of the gap to whole-block `W0` (`24.51 ms`), whereas individual short-piece CLMUL (`W2 = 32.82 ms`) gains only **1.04×** and gather-then-whole (`W4 = 44.27 ms`) loses badly (matching `#3178`'s physical `W − J = −18.98 ms` reversal).
   - **However**, cross-checking `#3178`'s physical i9 outcome (`outcome-i9-20261213T091403Z.txt`) shows arm `W` (`31.90 ms`) is already reader-bound (`read_ms = 29.77 ms`, `wait_ms = 0.79 ms`, 9-worker `verify_ms = 47.48 ms` vs unsplit `E`'s `43.19 ms`). Cutting 64% of that `+4.29 CPU-ms` delta across 9 workers projects to `~0.3 ms` wall — not enough to justify workstation spend.
3. **Delivery regimes — honest winner map:**
   - *Contiguous output buffer (`dst[0..N]` + CRC):* **Unfused `C1_gather_then_whole_crc` wins** (`106.04 ms`, only `+14.64 ms` marginal CRC above gather-only `C0 = 91.40 ms`), beating `C3_phys_wpip_then_gather` (`108.56 ms`), L1d-tiled `C4a..c` (`112.35–113.75 ms`), and naive fusion `C2` (`254.14 ms`).
   - *Streaming `Fold` + CRC without full-block copy:* **`D3_stack_tiled_clmul_fold_4K` wins** (`128.32 ms` frozen / `130.58 ms` hardened, **2.68×** faster than `D1 = 344.18 ms`, and **28–31 ms faster than `D0_fold_only_logical = 158.6–159.6 ms` with no CRC!**). Separating the two effects via `D0b_stack_tiled_fold_only_4K` (`104.86 ms`) shows L1d stack tiling saves **53.76 ms** by eliminating 3.99M misaligned `Fold` seams, and fusing continuous 4-lane CLMUL costs only **+25.72 ms** (within `+1.05 ms` of the whole-block oracle!). Yet `D0b` still pays `~91 ms` of scattered physical reads (`C0`), so 4 copies on a single reader (`~420–530 ms`) still cannot approach `#3178`'s `83.88 ms` 10 GB/s target — confirming that **coarse cuts (`W`), not reader-side stack tiling**, solve `#3178`'s reader bottleneck.
   - *Dual-order deferred placement (`#3102`, 12,068 pieces, 2 orders):* Order-independent piece-digest extraction + zero-payload algebraic re-verification (`E3`) verifies both orders in **27.77 ms** vs **47.52 ms** (`E1`, **1.71×**), with a marginal alternate-order cost of **`E4 = 0.217 ms`** (**1,934 GB/s**, **219×** vs `E1`, zero payload reads). On coarse cuts (`W8b`), marginal 2nd-order verification is **0.411 ms** (**510 GB/s**, 82.7×).
4. **Pre-expansion verification (`raw-rle1-edit-algebra-verify`, Persistent III untrimmed):**
   - Exact over all 431 Wikidata blocks (`3,992,737` raw pieces, `12,029` edits, `7` byte-0 edits, `10,752` `c = 0` deletions, `463` `c = 1` neutral rewrites), recovering all 1,863 trimmed/dropped raw bytes with zero RLE1 expansion.
   - **Paid pricing vs shipped AVX2 `mibz2::rle::unrle` (`B0c` / `F0c`):** On Wikidata (`0.99997×` RLE1 expansion), shipped AVX2 `unrle + crc32` (`47.27 ms` L3-cold) beats both pre-supplied `B2` (`64.71 ms`) and separate edit-scan-charged `B2b` (`481.82 ms`, `0.098×`). On RLE1-heavy inputs (Synthetic `6.52×` expansion), pre-supplied `F1` (`4.14 ms`, 6.60 GB/s expanded) beats shipped AVX2 `unrle + crc32` (`5.90 ms`, **1.42×**), but paying a separate scalar raw scan (`F1b = 13.46 ms`, `0.44×`) erases the gain — echoing `#3183`: weighted edits only pay off when emitted during acquisition without an extra scan, and on high-expansion RLE1 workloads.

## 2. Key Measured Tables (Local 2-vCPU Intel Xeon @ 2.30 GHz, L3-Cold Medians, `N = 5`)

### A. Frozen Protocol (`results_frozen.txt`, 209,700,196 B, 431 Wikidata blocks)

| Suite / Regime | Arm | Med (ms) | IQR (ms) | GB/s | vs Baseline |
|---|---|---:|---:|---:|---:|
| S1 Standalone Fine (Row, 3.99M pcs) | `A0_whole_oracle` | 25.394 | 0.600 | 8.258 | 9.43× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A1_frag_baseline_update_with` | 239.481 | 2.948 | 0.876 | 1.00× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A2_wpip_logical_rev` | 120.301 | 4.734 | 1.743 | 1.99× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A3_wpip_physical` | 52.522 | 0.378 | 3.993 | 4.56× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A4_wpip_physical_branchless` | 51.404 | 0.434 | 4.079 | 4.66× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A5_wpip_physical_2x` | 57.147 | 0.585 | 3.669 | 4.19× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A6_wpip_phys_suffix_pass_only` | 8.340 | 0.190 | 25.145 | 28.72× |
| S1 Standalone Fine (Row, 3.99M pcs) | `A7_wpip_physical_safe_scalar` | 580.034 | 28.011 | 0.362 | 0.41× |
| S2 Pre-Expansion (Persistent III B) | `B2_raw_edit_wpip_physical` | 56.988 | 0.268 | 3.680 | 4.18× vs `B1` |
| S3 Contiguous Delivery (`dst` + CRC) | `C0_gather_only_no_crc` | 91.399 | 1.884 | 2.294 | 2.78× |
| S3 Contiguous Delivery (`dst` + CRC) | `C1_gather_then_whole_crc` | 106.037 | 1.315 | 1.978 | 2.40× |
| S3 Contiguous Delivery (`dst` + CRC) | `C2_gather_fused_frag_crc` | 254.136 | 1.606 | 0.825 | 1.00× |
| S3 Contiguous Delivery (`dst` + CRC) | `C3_phys_wpip_then_gather` | 108.559 | 0.399 | 1.932 | 2.34× |
| S3 Contiguous Delivery (`dst` + CRC) | `C4c_tiled_gather_clmul_16KiB` | 112.353 | 1.105 | 1.866 | 2.26× |
| S4 Streaming `Fold` + CRC (3.99M pcs) | `D0_fold_only_logical` | 159.622 | 2.256 | 1.314 | 2.16× |
| S4 Streaming `Fold` + CRC (3.99M pcs) | `D1_frag_crc_and_fold` | 344.181 | 5.046 | 0.609 | 1.00× |
| S4 Streaming `Fold` + CRC (3.99M pcs) | `D2_phys_wpip_and_fold` | 174.325 | 0.590 | 1.203 | 1.97× |
| S4 Streaming `Fold` + CRC (3.99M pcs) | `D3_stack_tiled_clmul_fold_4K` | 128.317 | 2.830 | 1.634 | 2.68× |
| S5 Dual-Order `#3102` (2×209.7 MB) | `E1_both_orders_frag_update` | 47.522 | 0.179 | 8.825 | 1.00× |
| S5 Dual-Order `#3102` (2×209.7 MB) | `E3_digest_once_reverify_2ord` | 27.773 | 0.177 | 15.101 | 1.71× |
| S5 Dual-Order `#3102` (2nd order) | `E4_reverify_alt_order_only` | 0.217 | 0.033 | 1933.9 | 219.1× |

### B. Post-`#3178`/`#3183` Addendum (`results_addendum.txt` & `results_addendum_v2.txt`, hardened kernels, L3-Cold)

| Suite / Regime | Arm | Med (ms) | IQR (ms) | GB/s | Note |
|---|---|---:|---:|---:|---|
| A-Add1 Fine Attribution (Row) | `A1_frag_baseline_update_with` | 238.220 | 0.932 | 0.880 | 191.7M lookups |
| A-Add1 Fine Attribution (Row) | `A1b_short_clmul_logical` | 160.197 | 1.285 | 1.309 | 1.49×; 62.7M clmul, 3.99M Barrett |
| A-Add1 Fine Attribution (Row) | `A2_wpip_logical_rev` | 121.323 | 2.579 | 1.728 | 1.96×; 431 block reds, scatter reads |
| A-Add1 Fine Attribution (Row) | `A4_wpip_physical_branchless` | 54.115 | 0.322 | 3.875 | 4.40×; 45.6M clmul, seq reads + bounds |
| A-Add1 Fine Attribution (Natural) | `A1b` / `A2` / `A4` | 81.17 / 56.60 / 54.81 | — | 2.58–3.83 | WPIP beats `A1b` 1.48× even with 0 scatter |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W0_whole_oracle` | 24.514 | 0.381 | 8.554 | 28k lookups |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W1_coarse_frag_update_with` | 33.986 | 0.268 | 6.170 | 3.95M lookups (`#3178` arm `W`) |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W2_coarse_short_clmul_logical` | 32.819 | 0.387 | 6.390 | 1.04× |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W3_coarse_wpip_physical` | 27.882 | 0.338 | 7.521 | 1.22× (Gate 1 local PASS; ~0.3 ms i9 wall) |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W3b_coarse_wpip_branchless` | 27.479 | 0.364 | 7.631 | 1.24× |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W4_coarse_gather_then_whole` | 44.268 | 2.985 | 4.737 | 0.77× (`#3178` arm `J`) |
| A-Add2 `#3178` Coarse-W (45,167 pcs) | `W8b_coarse_reverify_2nd_order` | 0.411 | 0.019 | 510.3 | 82.7× zero payload |
| A-Add3a Fold Separation (Fine Row) | `D0_fold_only_logical` | 158.614 | 1.019 | 1.322 | seam-carry overhead |
| A-Add3a Fold Separation (Fine Row) | `D0b_stack_tiled_fold_only_4K` | 104.857 | 1.954 | 2.000 | 1.51× (`−53.76 ms` seam elimination) |
| A-Add3a Fold Separation (Fine Row) | `D3_stack_tiled_clmul_fold_4K` | 130.581 | 1.703 | 1.606 | `+25.72 ms` marginal CRC (Gate 2 FAIL) |
| A-Add3b Paid Pre-Exp (Wikidata 1.0×) | `B0c_shipped_avx2_unrle_crc` | 47.265 | 3.352 | 4.437 | production AVX2 RLE1 + CRC |
| A-Add3b Paid Pre-Exp (Wikidata 1.0×) | `B2_raw_edit_wpip_pre_edits` | 64.714 | 3.407 | 3.240 | pre-supplied Persistent III edits |
| A-Add3b Paid Pre-Exp (Wikidata 1.0×) | `B2b_scan_edits_plus_raw_wpip` | 481.820 | 40.016 | 0.435 | 0.098× vs `B0c` (Gate 3 FAIL) |
| A-Add3b Paid Pre-Exp (Synth 6.52×) | `F0c_shipped_avx2_unrle_crc` | 5.902 | 0.469 | 4.631 | production AVX2 RLE1 + CRC |
| A-Add3b Paid Pre-Exp (Synth 6.52×) | `F1_raw_edit_wpip_pre_edits` | 4.144 | 0.236 | 6.596 | **1.42×** faster (zero expansion writes) |
| A-Add3b Paid Pre-Exp (Synth 6.52×) | `F1b_scan_edits_plus_raw_wpip` | 13.456 | 0.572 | 2.031 | 0.44× (separate scan kills win) |
| A-Add3c Production 1T Anchor | `Stock_mibz2_decode_block_1T` | 823.725 | 9.142 | 0.255 | MTF+BWT+RLE1+CRC (431 blocks) |
| A-Add3c Production 1T Anchor | `Stock_mibz2_full_decode_1T` | 857.833 | 40.977 | 0.244 | Full `mibz2::decode` (431 blocks) |

## 3. Exact Memory & Operation Footprint

- **Static read-only tables:** `POW_LO` (4 KiB) + `POW_HI_X32` (4 KiB) + `POW_HI_PLAIN` (4 KiB) + `REP_POLY` (1 KiB) + `RIGHT_REV` (272 B) + `MASK_64` (128 B) = **13,712 B (13.39 KiB)**, smaller than `src/crc.rs`'s static `TABLES` (**16,384 B / 16.00 KiB**).
- **Dynamic scratch:** `suf_buf` = `4 B × K` (`<= 64 KiB/block` on Priority-N, `772 B/block` on coarse `W`); `dig_buf` = `4 B × K`; `stack_tiled_clmul_fold` = `4 KiB` stack buffer (zero heap allocation, zero DRAM gather writeback).
- **Exact operations (Fine-A, 3,992,660 pieces):** `A0` = 28,004 lookups / 26.21M `pclmulqdq`; `A1` = 191,735,268 lookups / 2.25M `pclmulqdq`; `A1b` = 0 lookups / 62.67M `pclmulqdq` / 3.99M Barrett reductions; `A3` = 0 lookups / 38.43M `pclmulqdq` / 431 block reductions; `A4` = 0 lookups / 45.57M `pclmulqdq` / 431 block reductions.

## 4. Physical i9 Spend Decision & Limits

- **Decision: NO i9 SPEND JUSTIFIED.** Under [ADDENDUM.md](ADDENDUM.md) §2:
  - Gate 1 (`W1 / W3 = 1.22×` on local VM) projects to `~0.3 ms` wall on `#3178`'s already reader-bound i9 arm `W` (`31.90 ms`, `wait_ms = 0.79 ms`, 9-worker `verify_ms = 47.48 ms`).
  - Gate 2 (`D3 = 130.6 ms` vs `< 35.0 ms`) fails: scattered loads over 3.99M pieces prevent fine cuts from feeding a single reader at 10 GB/s even with zero-DRAM 4 KiB stack tiling.
  - Gate 3 (`B0c / B2b = 0.098×` against shipped AVX2 `mibz2::rle::unrle + crc32`) fails on Wikidata (`0.99997×` RLE1).
- **Where these mechanisms DO earn reuse:** (1) any future multi-order / speculative placement design needing zero-payload re-verification (`0.22–0.41 ms` per alternate order, 83–219×); (2) any future fine-piece worker architecture whose reader bottleneck is solved independently (4.40–4.66× worker CRC speedup, layout-invariant); (3) high-expansion RLE1 streams where BWT acquisition emits Persistent III weighted vertices directly without a separate scan (1.42× over shipped AVX2 `unrle + crc32` at 6.52× expansion).
- **Limits:** Local 2-vCPU Xeon timings are comparative mechanism screens, not i9-10900K production timings. No changes to `src/`, public APIs, or the workstation queue.

## 5. Reproduction

```sh
bash research/composition-probes/unreduced-weight-algebraic-crc/verify.sh
```
