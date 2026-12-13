# Protocol: Zero-RSS `out`-Tail Packed Tour × Inline-Short Flat & Ranked `inline16`

**Investigation:** `decoder-composition--out-tail-packed-tour-inline-flat`  
**Mechanism:** `out-tail-paged-packed-tour-rank-inline-flat`  
**Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`  
**Safety & isolation:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`; isolated builds in `target/out-tail-tour/`.

## Motivation & Prior Evidence

- **PRs #3070 & #3072 (`Flat × Tour`):** Combining immediate flat spelling (`Flat`) with 96-anchor 8-lane absorbing-sentinel touring (`Tour`) yields super-additive CPU reductions (`FT/U = 0.929..0.966`, `FT/C = 0.910..0.939`), but incurs **`+2,584 KiB/worker`** retained RSS (`2,168 KiB/w` for `Tour`'s 96 `Vec<u16>` tapes + `416 KiB/w` for `Flat`'s `512 KiB` `spelling` arena), driving `pool_w3` RSS to `1.126×` and `bz_w3` RSS to `1.077×`.
- **Physical i9 Readback (`2026-12-12-sentinel-tour-paid-readback.md`, `2026-12-12-tour-release-readback.md`, `2026-12-12-1607-physical-issue.md`):** On i9-10900K at 8 workers, `Tour` cut worker CPU by `-145 core-ms` (`0.911×` process CPU, `12/12` wins; `-14.97 ms` wall when symbols are supplied) but failed the RSS gate (`1.0899× > 1.08×`) and inflated memory-controller DRAM traffic by **`+0.43..+0.55 GB/pass`** (`1.37 -> 1.80 GB/pass`) because `8 × 2.17 MiB = 17.3 MiB` of scattered `Vec<u16>` tapes blew out per-core L2 (`256 KiB`) and shared L3 (`20 MiB`).
- **PR #3073 (`open-four-lane-shared-actions`):** Proved that (a) `LONG` (`>=17 B`) visits are 6.4% of steps emitting 81.3% of bytes from a `43.5 KiB` L2-resident `spelling` buffer where `Dictionary::contents` deduplicates 39.2% of `LONG` bands (cache-load-bearing), and (b) retaining 4 KiB slabs + chunk-permute + tail-shift (`QD_8_4K_A64_Q128`) still trails stock 4-lane `C` (`1.010×`).

## Mathematical & Architectural Mechanisms

1. **`OutTailTour` (`OT_U16`, `OT_P12`, `OT_FR`) — Zero Retained Tour Tape:**
   - During `walk()`, `out` (`n + 16` bytes, `~900 KiB`) is already allocated and empty.
   - Allocate fixed-size `256`-code pages (`512 B` for `u16`, `384 B` for 12-bit packed) **downward from `out[n]`** (`back_top = n - num_pages * PAGE_BYTES`). Because `QUANTUM = 32` divides `256` exactly (`8 × 32`), full quanta **never straddle a page boundary**.
   - **`OT_U16`:** Pure 2-phase 8-lane absorbing-sentinel chase into `out`-tail `512 B` pages (`0` branches in Phase 1 & Phase 2). In Phase 2, spell sequentially into `out[0..d]`; when `d` approaches `back_top` (`~72%` of block already spelled), perform a single cold evacuation of only the remaining unread pages (`~50–70 KiB`) into a bounded reusable `evac` buffer (smaller than stock `lanes::walk`'s `80 KiB` `Arena`!).
   - **`OT_P12`:** Branchless 12-bit packing (`4 codes -> 6 bytes`, `1.5 B/step`, `384 B` pages) whenever `words <= 4095` (100% of Wikidata blocks). Cuts tape size and bandwidth `-25%`, pushes `back_top` higher (`~79%` spelled before evacuation), and shrinks `evac` to `~35–45 KiB` with zero frequency table and zero branches.
   - **`OT_FR`:** Frontier-priority immediate spelling + LIFO page recycling directly inside `out` (`out[0..d]` grows upward while `out[back_top..n]` allocates downward with LIFO page reuse). Tests the exact ODE `B_max = t* - 1 + (1 - t*)^(1/8) = 0.650` (`-35%` peak live pages) against pure 2-phase L1d isolation.
2. **`InlineShortFlat` (`IF_SH`) — Zero `spelling` Bloat + Zero Short-Word Hashing:**
   - Retains stock `Elim`'s `u128` inline short rules (`len <= 15 B`, zero `spelling` writes) and DAG `LONG` rules (`len >= 16 B`), but **completely eliminates `Dictionary::pairs` and `Dictionary::contents` hashing/comparison for the ~94% short bands** (`height < 15`), pushing `(u128 | byte, height + 1)` directly to `inline16`/`lens`.
   - Retains a compact `1024`-entry (`4 KiB`, in dead `edges`) `long_contents` dedup table **only** for the ~6% `LONG` bands, keeping `spelling` at exact stock **`43.5 KiB` live / `96 KiB` cap (`+0 KiB` RSS)**.
3. **`RankCode` (`RK`) — Zero-Cost Band-Width Frequency-Ranked `inline16[0..256]` Hot-Packing:**
   - Accumulates `freq[code] += width` from the exact band widths already computed in `induced()`.
   - Partitions the top-256 most-visited codes into `inline16[0..256]` (`4.0 KiB` = 12.5% of L1d) and remaps `bands[i].code` before `wire()`, testing whether L1d hot-packing rescues standalone `lanes::walk` (`RK_IF_SH`) and accelerates `OutTailTour::spell`.

## Arms

| Arm | Induction | Walk | Purpose |
|---|---|---|---|
| `U` | Stock (untouched `src/`) | Stock `lanes::walk` | Independent unpatched baseline |
| `C` | Stock (overlay binary) | Stock `lanes::walk` | Same-binary control |
| `FT_REF` | `Flat` (`512 KiB`) | `96 Vec<u16>` `Tour` (`2,168 KiB`) | Published PR #3072 reference |
| `OT_U16` | Stock | `out`-tail paged `u16` Tour | Isolate zero-RSS `out`-tail `u16` |
| `OT_P12` | Stock | `out`-tail branchless 12-bit Tour | Isolate `-25%` 12-bit packing |
| `OT_FR` | Stock | Frontier-recycling `out`-tail `u16` Tour | Isolate `0.650` ODE streaming recycling |
| `IF_SH` | `InlineShortFlat` (no short hash, `LONG` dedup) | Stock `lanes::walk` | Isolate zero-bloat short-bypass induction |
| `RK_IF_SH` | `IF_SH` + top-256 ranked `inline16` | Stock `lanes::walk` | Test L1d hot-pack rescue on `lanes::walk` |
| `OT_U16_IF` | `IF_SH` | `OT_U16` | Composed zero-RSS `u16` + `IF_SH` |
| `OT_P12_IF` | `IF_SH` | `OT_P12` | Composed zero-RSS 12-bit + `IF_SH` |
| `OT_U16_RKIF` | `RK_IF_SH` | `OT_U16` | Full composition (`u16` + `IF_SH` + `RankCode`) |
| `OT_P12_RKIF` | `RK_IF_SH` | `OT_P12` | Full composition (12-bit + `IF_SH` + `RankCode`) |

## Pinned Inputs & Exactness Gate (Pre-Timing)

- Corpus: `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), reference `wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- **Pre-timing exactness gate:**
  1. `test_edge`: 12 synthetic/adversarial valid inputs (empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic mixed levels 1 & 9, doubling 880k, random 300k, all-256-bytes, multi-stream, dense `m` fallback) + 45 truncated/corrupt/bit-flipped streams checked identically across `seq`, `bz_w2`, `pool_w2` on ALL arms.
  2. Full Wikidata ×4 byte-for-byte parity (`838,800,784` B, `1,724` blocks, fold `2207528678264994632`) across `seq`, `bz_w2`, `pool_w2` on ALL arms.
  3. Isolated `cargo test --lib open::` on the winning composed overlay.

## Frozen Budget & Decision Rules

- **Stage 1 (Screen & Structural Census):** 1 exactness run + 3-rep `diag` structural/stage dissection (`seq`, `bz_w2`, `pool_w2`) + 5 balanced randomized rounds on `seq` and `bz_w2` across all 12 arms (`120` timed observations).
- **Stage 2 (Multi-Route Confirmation):** Advance top 2–3 composed arms + `U`, `C`, `FT_REF` to 7 balanced randomized rounds across all 7 routes (`seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`).
- **Hypotheses & Decision Rules:**
  - **H1 (Tour Memory & Evacuation):** PASS iff `OT_U16`/`OT_P12` retains `<= 96 KiB/worker` walk scratch (`>= 22×` below `FT_REF`'s `2,168 KiB/w`), achieves `rss/C <= 1.015` across all routes, and retains `>= 85%` of `Tour`'s CPU reduction.
  - **H2 (12-bit Packing & Frontier Recycling):** Quantify exact tape-byte reduction (`OT_P12` target `-25%`), evacuation-byte reduction, peak live-page reduction (`OT_FR` target `~0.65×`), and net CPU delta vs `OT_U16`.
  - **H3 (`IF_SH` + `RankCode`):** PASS iff `IF_SH` keeps `spelling` capacity `<= 96 KiB` (`+0 KiB` vs stock `C`) while recovering `>= 60%` of `Flat`'s induction saving; test whether `RK_IF_SH` improves standalone `lanes::walk` (`cpu/C < 0.985`) or `Tour::spell`.
  - **H4 (Composed Public-Decoder Transfer):** PASS for physical i9 candidate recommendation iff a composed arm beats unpatched stock `U` (`cpu/U <= 0.950`, `>= 5/7` paired wins on `seq` and `bz_w2`/`bz_w3`/`pool_w2`/`pool_w3`) with **`rss/C <= 1.015`** across ALL 7 routes (eliminating `FT_REF`'s `1.077–1.126×` RSS failure). No i9 run is queued here.
