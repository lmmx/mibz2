# Open Interval Elimination Without Placeholder Pieces or Word Copying (Neon 5 vs Carbon 5)

- **Claim ID:** `decoder-composition--open-cons-coord-elim`
- **Baseline:** `origin/master` @ `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33 `Kernel::induced_out_scratch_flat`, `OSF`)
- **Verdict:** **KILLED** (decisive STOP on both Stage Gate and Whole-Decoder Gate; no i9 run registered).
- **Winner between Neon 5 and Carbon 5:** **Carbon 5a** (`c5a_cons`: uniform untagged 8-byte cons cells + cross-band memoized `LONG` flatten) decisively beat both **Carbon 5b** (`c5b_implicit_gap`) and **Neon 5** (`n5_coord_lazy`), yet **all designs lost decisively to shipped `Stock` (`OSF` / `FlatSliceElim`)** by `+32% to +168%` on induction+sealing.

## Exactness & Safety
All prototypes are `#![forbid(unsafe_code)]`, built out-of-tree via overlay in `target/probe-cons-coord/` (zero `src/` edits). All 10 V2 binaries (`default` + `JCC-32B` × 5 arms) passed 100% byte-for-byte parity across `mibz2::decode`, `mibz2::decode_parallel(_, 4)`, and `BzReader::parallel_in_memory_as(_, 4, Some(4))` plus malformed-input checks (truncated stream, flipped CRC bit, corrupted magic) on all three corpora:
- `wikidata.bz2`: `209,700,196 B`, FNV-1a `0x7e03818a3b10adaa`, 233 Open blocks
- `struct_csv.bz2` (non-Wikidata structured CSV): `37,888,014 B`, FNV-1a `0x7780dab88540c489`, 43 Open blocks
- `rust_src.bz2` (non-Wikidata Rust source): `8,546,929 B`, FNV-1a `0x0caa9bebb9d31dee`, 0 Open blocks (fallback guard)

## VM Benchmark Results (V2, 5 Paired Reversed Rounds, `lto = "fat"`, Fresh Output Memory)

### Wikidata (`233` Open blocks, `209.7 MB` decoded)

| Build | Route | Arm | `ind_ms` | `ind_rat` | `wall_ms` | `w_rat` | `cpu_ms` | `c_rat` | RSS (MiB) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| `default` | `seq` | `stock` | 101.50 | 1.0000 | 679.46 | 1.0000 | 703.44 | 1.0000 | 224.1 |
| `default` | `seq` | `c5a_cons` | 143.83 | 1.4170 | 731.39 | 1.0764 | 752.44 | 1.0697 | 224.1 |
| `default` | `seq` | `c5a_cons_dedup` | 148.31 | 1.4612 | 741.84 | 1.0918 | 760.47 | 1.0811 | 224.1 |
| `default` | `seq` | `c5b_implicit_gap` | 159.27 | 1.5692 | 765.89 | 1.1272 | 786.85 | 1.1186 | 224.3 |
| `default` | `seq` | `n5_coord_lazy` | 258.01 | 2.5420 | 860.40 | 1.2663 | 882.54 | 1.2546 | 224.4 |
| `default` | `whole4` | `stock` | 143.28 | 1.0000 | 269.22 | 1.0000 | 893.25 | 1.0000 | 258.0 |
| `default` | `whole4` | `c5a_cons` | 189.11 | 1.3199 | 266.73 | 0.9907 | 879.86 | 0.9850 | 259.0 |
| `default` | `whole4` | `c5a_cons_dedup` | 198.16 | 1.3830 | 270.96 | 1.0065 | 910.67 | 1.0195 | 258.6 |
| `default` | `whole4` | `c5b_implicit_gap` | 231.16 | 1.6134 | 279.61 | 1.0386 | 935.07 | 1.0468 | 260.7 |
| `default` | `whole4` | `n5_coord_lazy` | 344.07 | 2.4014 | 296.18 | 1.1001 | 1017.13 | 1.1387 | 259.5 |
| `jcc32` | `seq` | `stock` | 92.66 | 1.0000 | 670.00 | 1.0000 | 686.79 | 1.0000 | 224.2 |
| `jcc32` | `seq` | `c5a_cons` | 128.43 | 1.3860 | 696.17 | 1.0391 | 719.16 | 1.0471 | 224.1 |
| `jcc32` | `seq` | `c5a_cons_dedup` | 132.13 | 1.4260 | 694.61 | 1.0367 | 717.01 | 1.0440 | 224.1 |
| `jcc32` | `seq` | `c5b_implicit_gap` | 148.49 | 1.6025 | 723.88 | 1.0804 | 744.01 | 1.0833 | 224.4 |
| `jcc32` | `seq` | `n5_coord_lazy` | 246.11 | 2.6560 | 811.67 | 1.2115 | 835.01 | 1.2158 | 224.3 |
| `jcc32` | `whole4` | `stock` | 118.98 | 1.0000 | 243.73 | 1.0000 | 811.33 | 1.0000 | 257.9 |
| `jcc32` | `whole4` | `c5a_cons` | 192.20 | 1.6154 | 263.55 | 1.0813 | 868.11 | 1.0700 | 259.3 |
| `jcc32` | `whole4` | `c5a_cons_dedup` | 191.33 | 1.6080 | 257.93 | 1.0583 | 874.66 | 1.0781 | 258.7 |
| `jcc32` | `whole4` | `c5b_implicit_gap` | 220.56 | 1.8537 | 266.98 | 1.0954 | 910.14 | 1.1218 | 260.4 |
| `jcc32` | `whole4` | `n5_coord_lazy` | 318.70 | 2.6785 | 282.27 | 1.1581 | 967.25 | 1.1922 | 257.6 |

### Non-Wikidata (`struct_csv`, `43` Open blocks; `rust_src`, `0` Open blocks)

| Corpus | Build | Route | Arm | `ind_ms` | `ind_rat` | `wall_ms` | `w_rat` | `cpu_ms` | `c_rat` |
|---|---|---|---|---:|---:|---:|---:|---:|---:|
| `struct_csv` | `default` | `seq` | `stock` | 7.10 | 1.0000 | 160.68 | 1.0000 | 162.95 | 1.0000 |
| `struct_csv` | `default` | `seq` | `c5a_cons` | 9.67 | 1.3619 | 165.09 | 1.0275 | 166.83 | 1.0239 |
| `struct_csv` | `default` | `seq` | `c5b_implicit_gap` | 11.80 | 1.6620 | 169.92 | 1.0575 | 171.32 | 1.0514 |
| `struct_csv` | `default` | `seq` | `n5_coord_lazy` | 14.44 | 2.0336 | 173.56 | 1.0802 | 175.24 | 1.0754 |
| `struct_csv` | `jcc32` | `seq` | `stock` | 6.46 | 1.0000 | 150.76 | 1.0000 | 152.06 | 1.0000 |
| `struct_csv` | `jcc32` | `seq` | `c5a_cons` | 9.18 | 1.4209 | 155.48 | 1.0313 | 154.43 | 1.0156 |
| `struct_csv` | `jcc32` | `seq` | `c5b_implicit_gap` | 11.70 | 1.8100 | 153.63 | 1.0190 | 155.24 | 1.0209 |
| `struct_csv` | `jcc32` | `seq` | `n5_coord_lazy` | 14.02 | 2.1696 | 159.38 | 1.0572 | 160.33 | 1.0544 |
| `rust_src` | `default`/`jcc32` | `seq`/`whole4` | all arms | 0.00 | 1.0000 | ~61 / ~37 | ~0.98–1.03 | ~63 / ~113 | ~0.96–1.03 |

## Phase-Breakdown Causal Attribution (233 Wikidata Open Blocks, `diag_phases.py`)

| Arm | `setup+elim` (ms) | `sort` (ms) | `seal` (ms) | Total `ind` (ms) | Nodes | Steps | Cons | Splits | Codes (`>255`) | Trace Steps |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` | 78.76 | 0.00 | 18.98 | **97.85** | 1,802,974 | 2,668,970 | 0 | 0 | 326,317 | 0 |
| `c5a_cons` | 68.71 (-12.8%) | 0.00 | 73.10 | **142.02** | 1,802,974 | 2,668,970 | 1,647,746 | 0 | 326,317 | 0 |
| `c5a_cons_dedup` | 72.94 (-7.4%) | 0.00 | 80.27 | **153.45** | 1,802,974 | 2,668,970 | 1,647,746 | 0 | 187,260 | 0 |
| `c5b_implicit_gap` | 77.48 (-1.6%) | 23.49 | 76.44 | **177.69** | 947,135 | 2,668,970 | 1,647,746 | 192,114 | 326,317 | 0 |
| `n5_coord_lazy` | 59.30 (-24.7%) | 0.00 | 221.92 | **281.36** | 1,802,974 | 2,668,970 | 0 | 0 | 187,260 | 11,244,755 |

## Key Findings
1. **Immediate `FlatSlice` byte copying is nearly free at `LIMIT = 16`:** Deleting 100% of word work during elimination (`n5_coord_lazy`) saves only `19.46 ms` (`78.76 -> 59.30 ms`), and replacing `FlatSlice::put` with 8-byte untagged cons cells (`c5a_cons`) saves only `10.05 ms` (`78.76 -> 68.71 ms`). Because `FlatSlice` is L2-resident (`~141 KiB/block`) and `~94%` of merges are short (`<= 16 B`), `FlatSlice::put` hides two branchless 16-byte `movups` loads/stores behind doubly-linked list latency, and makes `seal` a single 16-byte load (`18.98 ms`).
2. **Deferred word reconstruction costs 3.8×–11.7× more in `seal` than it saves in `elim`:** Even with true cross-band `LONG` memoization and 1–2 B fast paths, `c5a_cons` `seal` took `73.10 ms` (`+54.12 ms` vs `stock`) due to branchy short-tree stack flattening and `memo` zeroing. `n5_coord_lazy` required `11.24M` tile-trace steps (`221.92 ms` = `1.06 ns/B`, `17×` over Neon 5's `0.06 ns/B` kill threshold).
3. **O(1) implicit-gap elimination cuts nodes `-47.5%` without cutting steps:** `c5b_implicit_gap` eliminated `855,839` dummy gap nodes (`1,802,974 -> 947,135`, only `192,114` dynamic splits) with zero balanced trees, but total Rauzy steps remained identical (`2,668,970`), 40-byte `IgNode` + 4-way branch dispatch slowed `setup+elim` (`77.48` vs `68.71 ms`), and sorting `827,858` finished bands by `top` added `+23.49 ms`.
4. **Short-word deduplication at `LIMIT = 16` does not pay:** Cutting short codes `-42.6%` (`326,317 -> 187,260`) cost `+4.5–7.2 ms` in `seal` with zero downstream speedup.

## Cross-Session Composability
- **Session 4 (merge unsplit runs before construction):** `Stock` (`FlatSlice`) composes cleanly with pre-welded multi-byte strips; Carbon 5a becomes slightly harder (variable-length ribbon leaves instead of 1-byte atoms); Neon 5 becomes harder (variable-length tile emissions). Carbon 5a only becomes interesting if Session 4 lowers `LIMIT` enough to push `FlatSlice` past L2 (`> 256 KiB/block`).
- **Session 5 (build backwards):** `Stock` and Carbon 5a compose neutrally (swap `put(x, y)` to `put(y, x)`). Carbon 5b is harder (finished bands must be re-sorted by the opposite side's coordinate). Neon 5 avoids `.reverse()` on trace, but remains dominated by its `11.2M`-step lazy trace cost.
