# Can a Block's Copy List Be Found from the BWT for < ~33 ns/copy? (6b, Rank 6): Decisive STOP

- **Claim ID:** `explore--copy-list-from-bwt`
- **Mechanism:** `bwt-run-copy-list-discovery`
- **Base commit:** `21a7b15bc0856cf9a6d7481130f632b470e3d833`
- **Registration (frozen before timing):** [registration.md](registration.md) (commit `6ae267fd4`)
- **Probe (100% safe Rust, `#![forbid(unsafe_code)]`):** [probe/](probe/)
- **Raw results:** [results/vm-runs.txt](results/vm-runs.txt)

## Summary Verdict

**Decisive STOP (ruled out against the frozen kill rule).** Discovering a block's copy list from the compressed BWT structure cannot clear the `< ~33 ns/copy` budget on either Wikidata or non-Wikidata corpora.

1. **Irreducible coordinate-discovery floor alone is 8.4×–19.2× over budget:** On Wikidata (`JCC-32B`), even without copy-length discovery, predecessor search, or literal assembly, just building the run-level `LF` map (`189.4 ns/oracle_copy`) plus walking the irreducible `m_min_rows = 204,265` non-contractible rows in 8-lane MLP (`86.8 ns/oracle_copy`) costs **276.2 ns / oracle_copy** (`1,080.3 µs/blk`, **8.4× over 33 ns/copy**; default build **633.6 ns / oracle_copy** = **19.2× over**). On `docs_md` (`JCC-32B`) the floor is **399.6 ns/copy** (**12.1× over**); on `rust_src` (`JCC-32B`) **323.8 ns/copy** (**9.8× over**).
2. **Exact constructive BWT-to-copy-list (`RunCopy`) is 88× over budget and 7.6×–13.5× slower than shipped `mibz2`:** Verified 100% byte-exact + CRC-32 across all 126 blocks, `RunCopy` takes **2,913.7 ns / oracle_copy** (`3,356.6 ns / emitted_copy`) to find the copy list on Wikidata `JCC-32B`, and **7.61× slower** total (`23.56` vs `3.10 ns/B`) than shipped `decode_block::<OpenCells>`.
3. **i9 run:** **None deserved.** Rank 6 is ruled out.

## Structural Census (Exact, 126 Blocks Verified Byte-Exact + CRC-32)

| Corpus | Blocks | Mean `n` (B) | BWT runs `r` | Singletons `r_1` (% of `r`) | Unsplit `w>=2` | Irreducible `m_min_rows` | Oracle copies (`>=8 B`, dist `>=32`) | `r / copy` | `r_1 / copy` | `m_min / copy` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` | 64 | 534,385 | 40,752 | 29,482 (72.3%) | 8,344 | 204,265 | 3,912 | **10.42** | **7.54** | **52.22** |
| `docs_md.bz2` | 28 | 869,947 | 328,009 | 228,029 (69.5%) | 57,938 | 592,117 | 50,945 | **6.44** | **4.48** | **11.62** |
| `rust_src.bz2` | 34 | 890,193 | 168,697 | 81,784 (48.5%) | 65,026 | 499,344 | 33,229 | **5.08** | **2.46** | **15.03** |

## VM Timings (5 interleaved repeats, median, default & JCC-32B aligned builds)

### 32-byte branch-aligned (`JCC-32B`)

| Stage | Wikidata `ns/oracle_cp` (`ns/B`) | `docs_md` `ns/oracle_cp` (`ns/B`) | `rust_src` `ns/oracle_cp` (`ns/B`) |
|---|---:|---:|---:|
| `shipped_decode_block` (paid, fresh+CRC) | 423.2 (`3.098`) | 276.4 (`16.171`) | 314.0 (`9.768`) |
| `oracle_exec_warm` (no fresh/RLE1/CRC) | 25.7 (`0.188`) | 37.9 (`2.217`) | 37.5 (`1.165`) |
| `oracle_exec_paid` (fresh + RLE1 + CRC) | 50.5 (`0.370`) | 63.8 (`3.733`) | 74.7 (`2.324`) |
| `floor_run_lf_build` | 189.4 (`1.386`) | 372.0 (`21.766`) | 283.0 (`8.803`) |
| `floor_min_cycle_walk_8lane` | 86.8 (`0.635`) | 27.6 (`1.614`) | 40.8 (`1.270`) |
| **`FLOOR_TOTAL` (`lf + walk_8lane`)** | **276.2** (`2.022`) | **399.6** (`23.380`) | **323.8** (`10.073`) |
| `runcopy_find_only` (from runs) | 2,913.7 (`21.329`) | 2,900.2 (`169.693`) | 2,299.8 (`71.547`) |
| `RUNCOPY_TOTAL` (`mtf + find + exec`) | 3,218.9 (`23.563`, **7.61×**) | 3,201.6 (`187.325`, **11.58×**) | 2,610.1 (`81.199`, **8.31×**) |

### Default build

| Stage | Wikidata `ns/oracle_cp` (`ns/B`) | `docs_md` `ns/oracle_cp` (`ns/B`) | `rust_src` `ns/oracle_cp` (`ns/B`) |
|---|---:|---:|---:|
| `shipped_decode_block` (paid, fresh+CRC) | 539.2 (`3.947`) | 198.4 (`11.609`) | 328.2 (`10.209`) |
| `oracle_exec_warm` (no fresh/RLE1/CRC) | 41.0 (`0.300`) | 35.7 (`2.088`) | 24.4 (`0.759`) |
| `oracle_exec_paid` (fresh + RLE1 + CRC) | 116.0 (`0.849`) | 44.7 (`2.617`) | 73.2 (`2.277`) |
| **`FLOOR_TOTAL` (`lf + walk_8lane`)** | **633.6** (`4.638`) | **303.0** (`17.730`) | **354.0** (`11.013`) |
| `runcopy_find_only` (from runs) | 4,675.1 (`34.222`) | 2,370.7 (`138.711`) | 2,321.4 (`72.217`) |
| `RUNCOPY_TOTAL` (`mtf + find + exec`) | 5,223.6 (`38.238`, **9.69×**) | 2,679.0 (`156.747`, **13.50×**) | 2,600.3 (`80.896`, **7.92×**) |

## Why Rank 6 Fails (The Coordinate-Change Obstruction)

1. **BWT order ≠ text order:** To emit an executable copy `{ dst_pos, src_pos < dst_pos, len }`, the decoder must know text-order positions (`SA`) of copy endpoints so every copy references an *earlier* position. In the BWT, text order is encoded only implicitly as the single `n`-cycle `LF`.
2. **52.2 non-contractible rows and 10.4 BWT runs per oracle copy:** Even on Wikidata, `72.3%` of BWT runs are singletons (`w = 1`), and even if every unsplit `w >= 2` run were contracted for free, `204,265` non-contractible rows remain per block (`52.22` per oracle copy). Resolving text coordinates across those rows (`lf_build + 8-lane cycle walk`) alone costs **276.2 ns / oracle_copy** (`8.4×` over budget) — and that is before computing copy lengths, finding earlier occurrences (`src_pos < dst_pos`), or extracting literals.
3. **Paid execution erodes the downstream prize:** Charging fresh memory + RLE1 + CRC-32 raises oracle execution from `0.188` to `0.370 ns/B` on Wikidata (`3.73 ns/B` on `docs_md`, `2.32 ns/B` on `rust_src`), leaving no headroom to pay for BWT-to-LZ77 conversion.

## What Could Still Be Wrong

- **Stronger contraction (e.g. full Rauzy / Fanout-1 pullback):** Contracts `m_min_rows` further on Wikidata (e.g. to ~62K–114K retained rows instead of 204K), but *is itself* `Open` interval elimination — which already costs ~0.50–0.70 ns/B (~120–170 ns/oracle_copy on Wikidata, still 4–5× over 33 ns/copy) and already directly produces a spellable program without needing LZ77 copy discovery.
- **VM load variance:** Sibling swarm peers shared the 4-vCPU VM during timing; interleaved medians are controlled within each build, and the 8.4×–19.2× gap above 33 ns/copy is far beyond noise.
- **Non-bzip2 formats:** Only bzip2's BWT was tested; formats that store explicit copy lists (LZ77/zstd) avoid the coordinate-change obstruction by construction.
