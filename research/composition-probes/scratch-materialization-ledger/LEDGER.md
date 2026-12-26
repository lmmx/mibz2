# Scratch Materialization Ledger (`d870a2a5`, `v0.5.38`)

Every figure below comes from direct measurement on `d870a2a5` (`worker-kernel-stack` enabled by default), `54b17ed5` (`claude/loving-goodall-dg1hv3`), `43e0349e` (wave 3), and the A2 i9 readback (PR #4114). Units distinguish **reserved** capacity, **touched** first-call pages, and **active live** bytes per Open block across concurrent workers.

## 1. Calibrated i9 Ten-Worker Anchor

| Anchor | Value | Source |
|---|---:|---|
| `wikidata-x4`, 10T, fresh output (`838,800,784 B`, `204,786` out pages, `932` Open blocks) | `125.77–127.09 ms` | PR #4114 / `54b17ed5` `TRAFFIC.md` |
| Physical DRAM traffic (`v0.5.38` fresh) | `1.421 GB R + 1.842 GB W = 3.269 GB` | PR #4114 |
| Physical DRAM traffic (`master a60552ac`) | `1.414 GB R + 1.840 GB W = 3.254 GB` | `54b17ed5` `TRAFFIC.md` |
| `1 ms` wall at 10T (`4.89 GHz`) | `48.9M` core cycles = `52,468` cycles/Open-block | derived |
| A2 net DRAM line price (already net of L3 hit it replaces) | `22 [12, 32]` cycles/line (`10–33` broad) | PR #4114 (`+2.69M` reads, `+58M` stall_mem) |
| `1,000` DRAM lines/block saved (932 Open blocks) | `0.420 [0.229, 0.610] ms` | derived from `22 [12, 32]` cyc/line |
| First-touch fault + serial free (`model/price.py`) | `~1.14 us` fault + `0.15–0.20 us` free ≈ `0.130 [0.110, 0.160] ms / 1,000 pages` | `54b17ed5` `model/price.py` |
| First-call scratch pages (VM, 10T, `wikidata-x4`) | `14,799–15,776` pages (~`58–62 MiB` touched, `~88–98 MiB` reserved) | `54b17ed5` `data/scratch-pages.txt` |
| Random-victim L3 replay (`arena-replay.txt`, DRAM lines/blk) | `ship 19,774` / `v2 16,449` / `arena 12,088` / `arenaS 10,318` | `54b17ed5` / `43e0349e` |
| Random-victim `arena` unit breakdown (`12,088` lines/blk) | `syms 699`, `queues 2,165`, `strips 228`, `links 4,167`, `tape 1,945`, `dict+other 2,884` | `54b17ed5` `data/arena-replay.txt` |
| Random-victim `arenaS` dict line share (`10,318` lines/blk) | `tape 1,755`, `dict 771` | `54b17ed5` `data/arena-replay.txt` |

**Hard constraint (#4114):** A2 removed `133.65 MiB` of `rep stosb` page-tape zeroing; L2 RFO fell `-2.09M`, but controller DRAM reads **rose `+2.69M` (`+160 MB`)**, `stall_mem` rose `+58M` cycles, and wall regressed `1.0044 [1.0019, 1.0069]` (`+0.56 ms`). Removing `rep stosb` on immediately overwritten tape memory is strictly forbidden as an assumed free win.

## 2. Active `Plan` → `Finish` Materialization Ledger (`wikidata-x4`, 10T)

Census baselines from `data/census.txt` (`wikidata`: 233 Open blocks; `distinct-c00`: 342 Open blocks) joined to `54b17ed5:data/scratch-pages.txt` (`>= 32 KiB` allocs freed in the call).

| Allocation / Site | Copies | Touched Pages | Reserved MiB | Growths | Active Live Bytes / Open Block (`wiki` / `c00`) | Materialization Waste & Verdict |
|---|---:|---:|---:|---:|---|---|
| `buf.pre` word tape (`program.rs:118`) | 39 | 4,265 | 33.7 | 74 | `u16_512p 253.5 KiB` / `443.3 KiB` (`u16_2Kf 341.0` / `524.6 KiB`) | **81.6% / 76.0% of visits are `<256` literals** stored in 16-bit slots. `T1_mask16` shrinks active tape `-30.8% / -29.9%` (`-21.1% / -24.6%` 2 KiB frames). **STOPPED (16-code loop)** by `while mask!=0` `Bcm` ceiling (`+9.8k / +19.9k Bcm/blk`). Also `program.rs:115` still zero-fills `max_pages * 512`, so solo `minflt` drops only `-111` pages. |
| `queues` / `out` (`runs/ranks.rs:342`) | 10 | 3,480 | 13.6 | 0 | `outq_offset 352.1 KiB` / `557.3 KiB` (`1.42 MiB` buf); `cuts` `1.22` / `2.71` used vs `14` zeroed | Owned by 2 KiB shared frame pool (`43e0349e`). Unused `cuts` epochs (`12.8 / 11.3 KiB`) re-zeroed every block (**`D2` included in `P3_red`**, safe because `ranks.rs:421–426` overwrites all 256 words unconditionally). |
| `o.edges` (`open.rs:765`) | 10 | 2,212 | 13.3 | 17 | `452.7 KiB` / `828.1 KiB` (`m=113,169` / `207,017`) | **Redundant `copy_from_slice` of `r.strips`** (`38.9 KiB` / `38.2 KiB`) every Open block (**`D1` in `P3_red`**, kills `-9.02M Ir` `__memcpy_avx_unaligned_erms`, `-3.55M Dw`, `-198k D1mr`, `-123k D1mw` on `wiki`). `17*ns+12 > m` is `0/233` (`wiki`) and `0/342` (`c00`): cannot shrink allocation. |
| `s.ll` swapped into `buf.pre` (`mtf.rs:934`) | 14 | 1,453 | 12.0 | 0 | `mtf_fallback`: `48/48` `wiki` max `45 B`; `23/23` `c00` max `40 B` | **Spurious 900 KiB buffer promotion**: `contiguous.rs:226` swaps tiny `s.ll` into `buf.pre`; later Program blocks fault those 1,453 pages as word tapes. Stopping the swap when `s.ll.len() <= 65_536 && buf.pre.capacity() < 65_536` (**`D3` in `P3_red`**) removes reserved bloat (~8.5–12 MiB reserved) without claiming those 1,453 touched pages disappear. |
| `Program.long` / `spelling` (`open.rs:771`) | 53 | 1,099 | 5.6 | 56 | `35.9 KiB` / `21.0 KiB` (`202/233` `wiki`, `339/342` `c00` `< 48 KiB`) | `spelling.reserve(48K → 16K)` trims upfront over-reservation. `LONG_TABLE` 1k→4k saves only `11 B/blk` (`wiki`) / `2 B/blk` (`c00`): **STOP**. Post-edit dead-long compaction saves `265 B/blk` / `117 B/blk`: **STOP**. |
| `Program.slots` / `inline16` (`out_scratch_flat.rs:136`) | 53 | 703 | 3.1 | 46 | `27.3 KiB` / `49.1 KiB` (`widths` `1.7` / `3.1 KiB`) | **53.2% (`wiki`) / 67.4% (`c00`) of short words are duplicates!** `dm1k` in dead `header[1024..2048]` (`P1_b2`) captures 99.7%/99.8% of exact dedup, cuts `emit()` distinct 64B dict lines `-17.6% / -41.9%`, and saves **351 zero-overlap pages (`-1.51 MiB`)** on `wikidata-x4`. Yet **STOPPED on i9 CPU price ceiling** (`+77.3k Ir/blk`, `+532 Bcm/blk` > `167–300` realistic dict DRAM lines/blk). |
| `syms` (`block.rs:732`) | 10 | 490 | 8.6 | 0 | `107.2 KiB` / `184.3 KiB` | Mostly sparse demand-zero tail; handled by stage-pool return (`54b17ed5` v2), not Plan→Finish intermediate waste. |
| `r.strips` (`runs/ranks.rs:348`) | 10 | 149 | 6.1 | 0 | `used_mean 38.9 KiB` / `38.2 KiB`, `used_max 64.7 KiB`, `cap_max 635.3 KiB` | **6.1 MiB reserved for 64 KiB peak**. `D1c` (dynamic grow check inside `ranks::front`) regressed `+32.9M Ir / +31.2M Dr` (`wiki`) and `+78.7M Ir / +90.2M Dr` (`c00`) due to register spill (`mut strip0/strip_end`): **STOP**. |
| `rle_meta` / `bands` (`out_scratch_flat.rs:859`) | 10 | 148 | 0.6 | 10 | `bands 28.4 KiB` / `43.0 KiB`, `rle_meta 2.1` / `2.9 KiB` | Small (`<0.6 MiB` total); `b2v9` (PR #4111) already targets RLE1 candidate discovery. |
| `ScanScratch.runs` | 10 | — | 0.7 | 0 | `811` (`3.2 KiB`) / `1,655` (`6.6 KiB`) vs `72.0 KiB` | Too small (`<70 KiB`/worker) to move the 10T L3 cliff. |

## 3. Constructor-First Price Ceilings (`wikidata-x4`, 10T, 932 Open blocks)

Break-even DRAM lines/block required just to pay added `Ir` (`0.33 [0.20, 0.45] cyc/Ir`) + `Bcm` (`12 [8, 18] cyc/Bcm`) at i9's `22 [12, 32] cyc/line`:

| Candidate | `dIr/blk` | `dBcm/blk` | Break-Even Lines/blk | Realistic Lines Saved (solo / +arena) | Verdict |
|---|---:|---:|---:|---:|---|
| **`P3_red` (monomorphized `ext_strips`)** | `-38,715` | `-774` | **`-1,003` (net win at 0 DRAM)** | `~180 / ~120` | **Theoretical upside** (if LLVM layout drift in `eliminate_narrow_bm8_avx2` is removed) |
| **`P3_clean` (as built, `rank.map`)** | `+31,005` | `-721` | **`+72 [+14, +81]`** | `~180 / ~120` | **Viable survivor** (`-0.05 [-0.24, +0.11] ms` solo) |
| `P3_red` (earlier `if let Some` variant) | `+42,710` | `-774` | `+218 [+73, +441]` | `~180 / ~120` | Superseded by `P3_clean` (`+0.01 [-0.22, +0.20] ms`) |
| `P1_b2` (`dm1k`, `INLINE=16`) | `+77,289` | `+532` | `+1,450 [+616, +3,696]` | `~167–300 / ~100–160` | **STOP (CPU ceiling vs dict share)**; real `-1.51 MiB` RSS |
| `P2_t1_fast_v2` (`T1_mask16`, 16-code) | `+15,155` | `+9,808` | `+5,577 [+2,547, +15,280]` | `~600 / ~410` | **STOP (`while mask!=0` Bcm ceiling)** |
| `P1_b2 + b3_lit8` (`INLINE=8`, keep lits) | `+280,924` | `+7,092` | `+8,082 [+3,529, +21,173]` | `~400 / ~220` | **STOP (`9..16B` spill → `bl64` Bcm/Ir)** |
| `P1_b2 + b3_strip` (`INLINE=8`, no lits) | `+67,760` | `+25,118` | `+14,717 [+6,703, +40,218]` | `~450 / ~250` | **STOP (`if c<256` Bcm ceiling)** |
| `P2_t1_avx2` (8-lane, safe spell) | `+454,615` | `+10,943` | `> +12,000` | `~600 / ~410` | **STOP (libc `memcpy` Bcm/Bi)** |
| `P2_t1` (scalar `T1_mask16`) | `+1,349,880` | `+43,327` | `> +42,000` | `~600 / ~410` | **STOP (30× over ceiling)** |

## 4. Killed Mechanisms (Prior STOPs & Census Kills)

- **`LONG_TABLE` `1024 → 4096`:** only `11 B/blk` (`wiki`) / `2 B/blk` (`c00`) extra deduped bytes.
- **Post-`edited_length` dead-code/`long` compaction:** only `1.6` / `1.3` unreferenced codes/blk (`265` / `117 B/blk`).
- **Shrinking `o.edges` `17*ns+12` / `Narrow` 12 B/node:** `0/233` (`wiki`) and `0/342` (`c00`) satisfy `17*ns+12 > m`; allocation is 100% dominated by `4 * m`.
- **Inlining 2–3 B words in `FlatSlice` (`bm8`):** `len=2,3` are `39.9%` of puts (`589.6k/1.48M` `wiki`, `1.01M/2.53M` `c00`), but only `11.5–11.6%` of bytes; churn is dominated by `>16B` words (`46.3%` / `45.2%` of bytes).
- **`D1c` dynamic grow check on `r.strips` in `ranks::front`:** spilled registers (`+32.9M Ir / +31.2M Dr` `wiki`, `+78.7M Ir / +90.2M Dr` `c00`).
- **Excluded by scope / prior STOPs:** 2 KiB shared frame pool rebuild, A2 reopening / removing `rep stosb` fills (#4114), `ClaimDead` dead-scratch filling, `clflush`/`clflushopt`, huge pages, SMT finisher (PR #4113).

## 5. Overlap Matrix

| Candidate | `b2v9` (PR #4111) | 2 KiB Shared Frame Pool (`54b17ed5`/`43e0349e`) | SMT Lifecycle (PR #4113) |
|---|---|---|---|
| **`P3_red` (`D1+D2+D3`)** | **Zero code conflict** (`b2v9` modifies `retained.rs`, `interval_rle.rs`, `program.rs`, and different hunks of `open.rs`/`out_scratch_flat.rs`/`outq.rs`). Note: `b2v9`'s `PrefixQueues::visit` reads `spill.cuts`, unaffected by `D2` skipping zeroing past `cuts_used`. | **Orthogonal & additive/clean**: `D1` removes `r.strips`→`o.edges` copy (not in frame pool); `D2` avoids cold `cuts` pages; `D3` prevents `mtf_fallback` 900 KiB promotion into `buf.pre`. | Independent |
| `P1_b2` (reference, stopped on CPU ceiling) | Zero file conflict with `interval_rle.rs`/`retained.rs`/`program.rs`. | Orthogonal (`dict` is outside frame pool; complements `arenaS`). | Independent |
| `P2_t1_fast_v2` (reference, stopped on Bcm ceiling) | Touches `out_tail_tour.rs` & `program.rs` (rebase past `b2v9`'s +3/-2 line `capture` signature edit). | **Multiplicative** if `Bcm` is solved (`-21.1%` / `-24.6%` 2 KiB tape frames). | Independent |
