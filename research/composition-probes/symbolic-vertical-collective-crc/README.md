# Symbolic Grammar, Vertical Unreduced CLMUL, and Phase-Monoid Collective Verification

**Investigation:** `decoder-composition--symbolic-vertical-collective-crc`  
**Recovered from:** `origin/preserve/20261212T171702Z-b6e122/symbolic-vertical-collective-crc` (`6eba187eabff041c2a4ed565609639f10f19a5cf`), completed on `origin/master` (`a61c06378b1e54b65388932f3730dd97b022debb`)  
**Frozen protocol:** [PROTOCOL.md](PROTOCOL.md)  
**Raw results:** [results.tsv](results.tsv) · [results_census.txt](results_census.txt) · [findings.tsv](findings.tsv)  
**Scope:** Research probe only (`research/composition-probes/symbolic-vertical-collective-crc/`). Zero `src/` changes, zero workstation queue dispatch.

## 1. Executive Summary & Verdicts (Frozen Rules + `#3178`/`#3183` Reconsideration)

We completed, audited, repaired, and measured three fundamentally different collective CRC-32/BZIP2 and `Fold` verification mechanisms across all three decoder-derived Wikidata workloads (`corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 expanded bytes):

- **W1 (`#3103` Priority-N half-selector partition, `Storage::Row`):** 3,992,660 pieces (mean 52.52 B, 95.4% `< 128 B`), `191,735,268` shipped table lookups vs `28,004` whole-block.
- **W2 (`#3102` two-order deferred-placement loan + island `Tape` grammar):** 233 changed blocks (12,068 pieces, 163,436,346 mod-8 phase-shifted bytes) + 198 trivial blocks, verified in **both** Order 0 and Order 1 for exact CRC-32/BZIP2 and exact 8-byte `Fold`.
- **W3 (Persistent III full-lap weighted relocation):** 24,643,809 untrimmed pieces (mean 8.51 B, 86.5% `<= 16 B`, 99.7% `< 128 B`), 11,985 pieces with accepted count vertices, 344 counts at piece start, 463 zero-delta edits.

Every arm passes **12/12 unit tests** (including exhaustive $256 \times 256$ RLE1 run polynomials, lengths `0..512`, `> 2 MiB` fallback, stride-512 grammar tests, arbitrary permutations, and 1-bit corruption rejection) and **431/431 exact Wikidata block CRCs** (and exact Order 0 + Order 1 `Fold` sums including `folds[0].wrapping_mul(4) == 2207528678264994632`).

### Summary of Frozen Decision Rules (Protocols D1–D3)

| Rule | Target | Frozen Bar | Measured Outcome (2-vCPU Haswell VM, 7 rounds) | Verdict |
|---|---|---|---|---|
| **D1 (W1 CRC)** | `A1b` (`vertical-unreduced-clmul-collective`, physical) | 0 lookups, 431 Barretts, `>= 2.0x` vs `C1`, `<= 2.5x` vs `C0` | **0 lookups, 431 Barretts**, **74.14 ms** (`3.184x` over `C1` 236.09 ms, `1.66x` faster than gather+CRC `C2` 123.13 ms, **`2.916x` of `C0`** 25.43 ms; physical scan alone is 61.20 ms = `2.407x C0`, paid `suffix_dists` adds 13.12 ms) | **PARTIAL / SCOPED WIN** (clears lookups, Barretts, `>= 2x C1`, and beats gather `C2` by 1.66x; total paid `2.916x C0` misses the `<= 2.5x C0` bar due to 13.12 ms `suffix_dists` scatter) |
| **D2a (W2 Grammar)** | `A2a`/`A2b` (`memoized-pool-rle1-grammar-crc`) | `<= 25%` hashed bytes, `>= 1.2x` vs `C1` (1-order) | Compresses hashed bytes to **19.70%** (41.31 MB pool vs 209.70 MB, 0 materialized bytes), beats `2×C1` on 2-order (`36.57 ms`, `1.584x`), **but LOSES on 1-order** (`36.43 ms` vs `28.97 ms` `C1` = **`0.795x`**) and **LOSES render-fused** (`A2b` `78.07 ms` vs `R1` `65.68 ms` = **`0.841x`**). Charging `GrammarProgram::build` adds **972.8 ms** (`1.06x` whole serial decode) | **STOP / SCOPED OBSTRUCTION** (3.85M grammar ops at 54.5 B/op cost more than 4-lane CLMUL over 12k 17.4 KB pieces; acquisition dominates) |
| **D2b (W2 PhaseFold)** | `A3a` (`phase-monoid-fused-crc-fold`) | Beats 2-pass `C1 + Fold::feed` on both orders with 0 Order-1 output reads | **38.26 ms** (10.96 GB/s) vs `C1` **60.07 ms** (**`1.570x` speedup**, `1.81x` vs `C0` 69.16 ms, `2.38x` vs gather `C2` 91.21 ms); Order 1 exact CRC+Fold takes **0.283 ms (740.7 GB/s, 106x)** with **0 output byte reads** | **PASS** |
| **D3 (W3 24.6M)** | `A1b` on Persistent III full-lap (8.51 B/piece) | `>= 3.0x` vs both `C1` and `C3` (`Shifter`) | **255.05 ms** (**`2.854x` vs `C1`** 727.89 ms, **`5.58x` vs `C3`** 1,423.93 ms, **`1.96x` vs gather `C2`** 500.14 ms); `phys_scan` alone is 151.74 ms (`4.80x` vs `C1`), while `suffix_dists` alone hits a **104.14 ms** L3 descriptor scatter floor (`6.45x C0` 16.15 ms) | **SCOPED LIMIT** (crushes `C3` 5.58x and gather 1.96x, just shy of 3.0x vs `C1` because 24.6M random descriptor writes alone cost 6.45x whole-block CRC) |

### Supplementary Confrontation with `#3178` (i9 Fine-Cut Reader-Fold Reversal)

In `#3178` (`research/composition-probes/deferred-placement/RESULT.md`), the i9 workstation diagnostic proved that on fine cuts (W1's 3.99M pieces), splitting the single reader's `Fold` (`U - E = 184.36 ms`) dominates splitting worker CRC (`K - E = 39.37 ms`), so gathering (`G = 84.86 ms`) beats direct split traversal (`R = 244.78 ms`) by 159.81 ms at +2.4× IMC traffic.

Because `PhaseFold` modulo $2^{64}$ is commutative and linear across byte lanes, once `compute_suffix_dists` supplies each physical piece's logical start phase $\phi_p = (N - d_p - L_p) \bmod 8$, a worker can compute **both** exact CRC-32/BZIP2 and exact 8-lane `Fold` in **one** strictly sequential physical pass (`A3c`: `vertical_fused_crc_and_phase_fold_physical`) with zero per-piece Fold metadata, zero scatter reads, and $O(1)$ tail fixup on the final $N \bmod 8 \le 7$ bytes:

| Arm (`W1_3178_CF`, 3.99M pieces, `Storage::Row`, 209.70 MB) | Med ms | IQR ms | GB/s | vs `C1` (`R`) | vs `C0` (`E`) | Table Lookups |
|---|---:|---:|---:|---:|---:|---:|
| `C0_w1_whole_crc_fold` (`#3178` E lower bound) | 34.993 | 0.900 | 5.993 | — | 1.000x | 28,004 |
| `C1_w1_piece_crc_fold` (`#3178` R split direct) | 329.860 | 3.401 | 0.636 | 1.000x | 9.426x | 191,735,268 |
| `C1_w1_piece_fold_only` (`#3178` U split reader fold) | 164.677 | 0.953 | 1.273 | 2.003x | 4.706x | 0 |
| `C2_w1_gather_crc_fold` (`#3178` G gather + whole) | 128.423 | 2.604 | 1.633 | 2.569x | 3.670x | 28,004 |
| `A3c_w1_phys_fold_only` (paid `suffix_dists` + physical `PhaseFold`) | **66.057** | 0.624 | 3.175 | 4.994x | 1.888x | 0 |
| **`A3c_w1_phys_fused_crc_fold` (paid `suffix_dists` + 1-pass physical CRC+`PhaseFold`)** | **90.155** | 0.871 | 2.326 | **3.659x** | 2.576x | **0** |
| `A3c_w1_breakdown_fused_scan` (physical scan share, excl. 13.12 ms `suffix_dists`) | 77.035 | 0.580 | 2.722 | 4.282x | 2.201x | 0 |

**Exact scope of this reversal (answering `#3103` Q.II):**
- For **additive/associative consumers** (such as `#3102`/`#3178`'s `Fold`, checksums, or byte-lane reductions), `A3c` **reverses `#3178`'s fine-cut gather advantage** (`90.16 ms` vs gather `128.42 ms` = **1.42× faster** with zero 209.7 MB copy buffer, zero logical scatter, and 100% worker-parallel execution — cutting the single reader's 3.99M-piece fold to 431 block additions).
- For **ordered byte-stream consumers** (`Vec<u8>` / `Write`), `A3c` cannot replace copying pieces into logical order; there either scatter-gather (`C2` = 123–128 ms) or coarse cuts (~193 pieces/block, where `#3178` showed `W = 31.90 ms ≈ E = 31.75 ms` and our W2 `A1b = 27.09 ms ≈ C0 = 25.89 ms`) remain required.

## 2. Repairs & Audit on Recovered Artifacts (`6eba187eab`)

Inspecting the recovered code before measuring uncovered three substantive issues that we fixed and tested:

1. **Stride-512 vs stride-256 bug in `grammar_crc.rs`:** `algebra.rs` had been upgraded to stride-512 factorized powers (`POW_STRIDE_BITS = 9`, `POW_STRIDE_MASK = 511`), while six weighting blocks in `grammar_crc.rs` still used `& 255` / `>> 8` / `<< 8`, which would mis-index `POW_HI` on any piece longer than 255 bytes. We factored all six call sites into one `#[inline]` helper `weight_pure_lo64` using `POW_STRIDE_MASK` and `POW_STRIDE_BITS`, and added `grammar_pre_expand_and_fused_stride512_exact` testing pieces `> 1024 B`.
2. **Unfair `reference_fold` baseline in W2 `C0`/`C2`:** `bench_verify.rs` originally timed `C0_whole_crc_fold_2ord` and `C2_gather_crc_fold_2ord` with a branchy `chunks(8)` loop (`135.8 ms`) while `C1` used shipped `Fold::feed` (`59.0 ms`). Replacing `reference_fold` in timed `C0`/`C2` loops with shipped `Fold::feed` (`fast_fold`) corrected `C0_whole_crc_fold_2ord` to `69.16 ms` and `C2_gather_crc_fold_2ord` to `91.21 ms`.
3. **B5 memory-safety hardening & branch cleanup in `algebra.rs`:**
   - Replaced `debug_assert_eq!` with O(1) runtime `assert!` checks proving `offsets.len() == m + 1` and `(offsets[m] as usize) + 16 <= buf.len()` (enforcing the 16-byte trailing red-zone invariant even in `--release`) on `vertical_collective_crc_physical`, `vertical_collective_crc_logical`, `digest_pieces_physical`, `phase_fold_physical_simd`, and `vertical_fused_crc_and_phase_fold_physical`.
   - Changed `_mm_prefetch(off_ptr.add(pf_p))` in `compute_suffix_dists` to UB-free `wrapping_add(pf_p)`.
   - Removed the redundant `if d1 == 0` branch in `weight_poly_lo64`/`weight_poly_128` (`POW_HI[0] == 1`), cutting W3 `phys_scan` by 12.4% (`173.31 ms -> 151.74 ms`) while preserving full bounds checks for arbitrary `suffix_dists`.
   - Zero compiler warnings under `rustc -D warnings`.

## 3. Full Paid Acquisition Ledger (`#3183` Discipline)

To contextualise every verification cost against the full decoder on this exact VM (`Intel Xeon @ 2.30 GHz`, 2 vCPUs, AVX2 + PCLMULQDQ, Rust 1.99.1 `--release`), stock serial `mibz2::decode(&wikidata)` measures **914.5 ms** (median of 5 rounds, min 898.9, max 951.9, 0.229 GB/s).

| Stage / Acquisition Cost | Time (ms) | Share of Stock Serial Decode (914.5 ms) | Notes |
|---|---:|---:|---|
| Stock whole-block `C0` CRC (`28,004` lookups) | 16.1–25.9 | 1.8–2.8% | Contiguous DRAM streaming floor (16.1 ms hot L3 in W3; 25.4–25.9 ms in W1/W2) |
| W2 `compute_suffix_dists` (12,068 pieces) | `< 0.1` | `< 0.01%` | Negligible; charged inside W2 `A1b` (27.09 ms) |
| W1 `compute_suffix_dists` (3,992,660 pieces) | **13.12** | 1.43% | Charged inside W1 `A1b` (74.14 ms) and `A3c` (90.16 ms) |
| W3 `compute_suffix_dists` (24,643,809 pieces) | **104.14** | 11.39% | 4.23 ns/piece random L3 writes across ~1.5 MB; `6.45x` whole-block CRC `C0` |
| W2 `GrammarProgram::build` (431 blocks, `HashMap` dict + `Cursor::classify`) | **972.8** | **106.4%** | Exceeds whole serial decode; makes standalone grammar construction uneconomical even before `A2a`'s 0.795x verification loss |
| W3 `build_weighted_block` (431 blocks, MTF + `psi`/`lf` + conflict chains + 24.6M pieces) | **7,245.3** | **792.3%** | Diagnostic reconstruction cost only |

## 4. Detailed Results Across All Workloads

### W1: `#3103` Priority-N (3,992,660 pieces, `Storage::Row`, 209.70 MB)

- `C0_whole_block_shipped`: **25.43 ms** (8.25 GB/s, 28,004 lookups)
- `C1_per_piece_shipped`: **236.09 ms** (0.89 GB/s, 191,735,268 lookups, `9.29x C0`)
- `C2_gather_then_whole`: **123.13 ms** (1.70 GB/s, `1.92x` vs `C1`, `4.84x C0`)
- `C3_weighted_shifter_total`: **457.94 ms** (0.46 GB/s, `0.52x` vs `C1` — 32×32 GF(2) matrix shifter is 1.94× slower than even shipped per-piece CRC)
- `A1a_vertical_clmul_logical`: **132.78 ms** (1.58 GB/s, `1.78x` vs `C1`) — logical scatter across 500 KB `Row` buffers limits speedup
- `A1b_vertical_clmul_physical`: **74.14 ms** (2.83 GB/s, **`3.184x` vs `C1`**, `1.66x` faster than gather `C2`, 0 lookups, 431 Barretts) = `13.12 ms` `suffix_dists` + `61.20 ms` sequential physical scan
- `A1c_predigest_plus_compose`: **77.32 ms** (2.71 GB/s, `3.053x` vs `C1`) = `59.65 ms` physical pre-digest + `17.55 ms` zero-output-read collective compose (`11.95 GB/s`)

### W2: `#3102` Two-Order Deferred Placement + Island Grammar (12,068 pieces, 209.70 MB × 2 orders)

- **1-order CRC:** `C0` `25.89 ms`, `C1` `28.97 ms` (1.12M lookups), `A1b` **`27.09 ms`** (0 lookups, `1.046x C0`), `A2a` `36.43 ms` (`0.795x C1`, 0 materialized output bytes).
- **2-order CRC:** `A1c_predigest_crc_2ord` **`28.17 ms`** (**14.89 GB/s**, `2.057x` vs `2×C1`); `A2a_grammar_pre_expand_crc_2ord` `36.57 ms` (`1.584x` vs `2×C1`, 0 output bytes).
- **2-order CRC + `Fold`:** `C0` `69.16 ms` (reads two 209.7 MB contiguous buffers), `C1` `60.07 ms` (reads one 209.7 MB physical buffer twice), `C2` gather `91.21 ms` (`0.659x C1`), **`A3a_phase_monoid_phys_2ord` `38.26 ms` (10.96 GB/s, `1.570x` vs `C1`, Order 1 alone `0.283 ms` = 740.7 GB/s with 0 output reads)**, `A3b_grammar_phase_monoid_2ord` `109.91 ms` (`0.547x C1`).
- **Render-fused:** `R0_grammar_render_only` `48.15 ms`, `R1_render_plus_per_piece_crc` `65.68 ms` (+17.5 ms CRC), `A2b_render_fused_grammar_crc` `78.07 ms` (+29.9 ms fused CRC, `0.841x R1` — loses because per-op CRC across 3.85M 54.5-byte ops costs more than 4-lane CLMUL over 12k 17.4 KB materialized pieces).

### W3: Persistent III Full-Lap Weighted Relocation (24,643,809 pieces, mean 8.51 B, 209.70 MB)

- `C0_whole_block_shipped`: **16.15 ms** (12.99 GB/s)
- `C1_per_piece_shipped`: **727.89 ms** (0.29 GB/s, 204.74M lookups, `45.1x C0`)
- `C2_gather_then_whole`: **500.14 ms** (0.42 GB/s, `1.455x` vs `C1`)
- `C3_weighted_shifter_total`: **1,423.93 ms** (`0.511x` vs `C1` — 88.2× slower than whole-block CRC!)
- `A1a_vertical_clmul_logical`: **478.72 ms** (`1.520x` vs `C1`)
- `A1b_vertical_clmul_physical`: **255.05 ms** (**`2.854x` vs `C1`**, **`5.58x` vs `C3`**, **`1.96x` vs gather `C2`**, 0 lookups, 431 Barretts) = `104.14 ms` `suffix_dists` + `151.74 ms` sequential physical scan
- `A1c_predigest_plus_compose`: **308.92 ms** (`2.356x` vs `C1`, zero-output-read compose `129.41 ms`)

## 5. Why No i9 Workstation Spend Is Justified Today

Consistent with `#3178` and `#3183`, no workstation queue submission is justified from this probe:
1. `memoized-pool-rle1-grammar-crc` (`A2a`/`A2b`/`A3b`) is already stopped locally: it loses on 1-order verification (`0.795x`), render-fusion (`0.841x`), and grammar `PhaseFold` (`0.547x`), and its construction costs `972.8 ms` (`1.06x` stock serial decode).
2. `vertical-unreduced-clmul-collective` (`A1b`) and `phase-monoid-fused-crc-fold` (`A3a`/`A3c`) are verified, exact, reusable primitives (`algebra.rs`, `phase_fold.rs`) that eliminate the 191.7M lookup cliff (`3.18x`), accelerate dual-order CRC+Fold (`1.57x`, Order 1 in `0.283 ms`), and reverse `#3178`'s fine-cut reader-fold cliff for additive consumers (`90.16 ms` vs `329.86 ms` direct / `128.42 ms` gather). However, `#3183` established that no production-competitive fine-piece or dual-order issuer exists on `master` yet; spending i9 time on supplied-input verification without a paid issuer would duplicate `#3178`'s diagnostic scope without opening a production path.

## 6. Reproduction

```bash
bash research/composition-probes/symbolic-vertical-collective-crc/verify.sh          # build + 12/12 unit tests
bash research/composition-probes/symbolic-vertical-collective-crc/verify.sh --run    # + full W1/W1_3178_CF/W2/W3 suite
```
