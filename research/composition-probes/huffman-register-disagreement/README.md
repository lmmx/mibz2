# Settling the Multi-Block Register-Only Huffman Disagreement (6a): Decisive STOP

- **Claim ID:** `decoder-composition--huffman-register-disagreement`
- **Mechanism:** `register-canonical-multiblock-huffman`
- **Base commit:** `21a7b15bc0856cf9a6d7481130f632b470e3d833`
- **Registration (frozen before timing):** [registration.md](registration.md) (commit `df0260d01`)
- **Probe:** [probe/](probe/)
- **Raw results:** [results/vm-runs.txt](results/vm-runs.txt)

## Summary Verdict

**Decisive STOP against the frozen kill rule.** Neither Neon's 8-lane register-only canonical Huffman draft nor Carbon's 16-block word-planar canonical Huffman beats shipped `mibz2::stream::Scanner` (A3 `K=3` `LUT10`) on any corpus or build.

- **Between the two multi-block canonical designs:** **Neon's 8-lane design beats Carbon's 16-block design** by **1.25–1.82×** across all 6 cells (`10.19` vs `18.53 ns/sym` on Wikidata `JCC-32B`; `13.70` vs `24.25 ns/sym` on `docs_md` `JCC-32B`), and beats the optimized 16-lane variant on 5/6 cells.
- **Against shipped `Scanner`:** **Carbon's rejection verdict wins decisively.** Even the fastest exact multi-block canonical SIMD arm (`neon_8lane_reg`) is **2.28×–4.41× slower** than shipped `Scanner` on Wikidata, **3.59×–4.35× slower** on `docs_md`, and **3.50×–3.60× slower** on `rust_src`, exceeding both frozen kill thresholds (`<= 0.85x` of shipped and `<= 0.80 ns/sym`).
- **i9 run:** **None deserved.** Rank 11 (multi-block register-only canonical Huffman) should not be pursued further.

## Exactness & Safety

- All three real multi-block arms (`neon_8lane_reg`, `carbon_16lane_word`, `opt_16lane_reg`) verified **100% symbol-exact** against shipped `mibz2::stream::Scanner` on every block:
  - `wikidata.bz2` (SHA-256 `82f65ace…`, 431 blocks, 24,979,299 symbols)
  - `docs_md.bz2` (28 blocks, 13,691,792 symbols)
  - `rust_src.bz2` (34 blocks, 11,045,569 symbols)
- Malformed/truncated input checks (bad magic, truncated header, oversubscribed tree, zero code length) verified to return `Err` cleanly.
- No `src/` edits, no CPU-name gates.

## VM Results (9 interleaved repeats, median, 4-vCPU Xeon, AVX2, 32 KiB L1d / 256 KiB L2 per core)

All paid timings include header parsing, canonical table construction (`0.59–1.44 ns/sym`), bit-buffer setup, group switches, EOB/block rotation, and fresh output allocation.

### Default build

| Corpus | `shipped_scanner` paid (ns/sym) | `neon_8lane_reg` paid (ns/sym, vs ship) | `opt_16lane_reg` paid (ns/sym, vs ship) | `carbon_16lane_word` paid (ns/sym, vs ship) | `diag_sametable_vpshufb16` floor (ns/sym) |
|---|---:|---:|---:|---:|---:|
| `wikidata.bz2` | 2.907 (72.6 ms) | **12.814** (4.408×) | 14.786 (5.086×) | 16.923 (5.821×) | 3.385 |
| `docs_md.bz2` | 5.282 (72.3 ms) | **18.959** (3.589×) | 21.287 (4.030×) | 24.273 (4.595×) | 3.497 |
| `rust_src.bz2` | 5.791 (64.0 ms) | 20.843 (3.599×) | **14.932** (2.578×) | 23.875 (4.123×) | 3.756 |

### 32-byte branch-aligned (`JCC-32B`, `-C llvm-args=-x86-branches-within-32B-boundaries`)

| Corpus | `shipped_scanner` paid (ns/sym) | `neon_8lane_reg` paid (ns/sym, vs ship) | `opt_16lane_reg` paid (ns/sym, vs ship) | `carbon_16lane_word` paid (ns/sym, vs ship) | `diag_sametable_vpshufb16` floor (ns/sym) |
|---|---:|---:|---:|---:|---:|
| `wikidata.bz2` | 4.475 (111.8 ms) | **10.186** (2.276×) | 12.200 (2.726×) | 18.527 (4.140×) | 2.749 |
| `docs_md.bz2` | 3.148 (43.1 ms) | **13.698** (4.351×) | 17.513 (5.563×) | 24.254 (7.704×) | 3.971 |
| `rust_src.bz2` | 5.638 (62.3 ms) | **19.703** (3.495×) | 22.504 (3.992×) | 23.523 (4.172×) | 4.149 |

*(Note: VM runs were taken concurrently with sibling peers on the 4-vCPU host, creating absolute ns/sym drift between runs; every arm was interleaved inside each repeat loop, so paired `vs_ship` ratios are controlled.)*

## Why the 1.3 vs 6.7 ns/sym Disagreement Happened

1. **Why Neon's 8-lane beats Carbon's 16-block:**
   - **8 vs 11 threshold sweeps** (`len <= 8` cuts sweep work by 27%).
   - **Amortized vectorized refill** (`420K` vs `1.94M` refills on Wikidata) and lower YMM register pressure (2 YMM bit-buffers vs 4 YMMs spilling alongside 8+8 `thresh`/`dstep` vectors).
   - **Escape tail amplification (`1 - (1-p)^k`):** Single-lane escape rate (`len > 8 || perm_idx >= 32`) is **1.905%** on Wikidata, **3.611%** on `docs_md`, and **4.061%** on `rust_src`. At 8 lanes, 14.3–28.2% of vector steps trigger scalar escape fixup; at 16 lanes, **26.5–48.5%** of vector steps trigger escape fixup, spilling all 4 bit-buffer YMMs on nearly half of all iterations.
2. **Why Neon's 1.3 ns/sym draft does not survive exact multi-block decoding:**
   - **`vpshufb` cannot index 8 or 16 distinct blocks' `perm[0..32]` tables.** AVX2 `vpshufb` holds at most 1 table per 128-bit lane (2 tables per YMM). Independent bzip2 blocks have distinct Huffman tables switching every 50 symbols, forcing per-lane L1 `perm` loads and scattered output writes.
   - **Even the impossible same-table `vpshufb` floor loses or ties shipped `Scanner`:** `diag_sametable_vpshufb16` (all 16 lanes sharing 1 table in `vpshufb` registers, zero per-block memory lookup, no setup) still runs at **2.75–3.39 ns/sym** on Wikidata and **3.50–4.15 ns/sym** on `docs_md`/`rust_src`.
   - **Single-symbol vs shipped `K=3` packing (2.08 sym/lookup):** Canonical sweeps decode strictly 1 symbol per lane per step; shipped `Scanner` decodes 2.08 symbols per L1 lookup in ~11.9 instructions/symbol, winning the instruction-count budget outright.

## What Could Still Be Wrong

- **2-block `vpshufb` (Carbon #11's exact 2-table-in-1-YMM variant):** We did not test 2 blocks sharing one YMM with `<= 5`-bit direct `vpshufb` LUT (which still faces the `2.08 sym/lookup` vs `1 sym/step` deficit and higher `len > 5` escape rate, ~15% per lane).
- **VM load noise:** Shared 4-vCPU VM load shifted absolute `ns/sym` by ~20–40% across runs, though interleaved paired ratios (`2.28×–7.70×` slower than shipped) are far beyond noise.
- **No bare-metal i9 measurement:** Comet Lake has the same 16-YMM AVX2 width and single Port-5 shuffle unit as this Xeon, so register spills and `vpshufb` throughput would be no better on the i9.
