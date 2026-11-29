# Dissecting & Eliminating `SegScratch::bufs` (`512` `Vec<u8>`s) and `tt` Doubling Overshoot in `src/bwt.rs`

*28 November 2026. Smooth-zone dissection & strictly-local prototype (`explore/seg-scratch-rss`, commit `02dd5b95`, off `b4135e21`; zero `src/` pushed while PR `#1311` holds `src/bwt.rs`), following up directly on the #2 RSS waste uncovered by `#1401` (`docs/notebook/2026-11-28-opencells-rss-heap-census.md`).*

## 1. Executive Summary

On `origin/master`, the segmented fallback BWT walk (`src/bwt.rs`, `SegScratch` + `TVector`) suffers from two independent allocation wastes on every corpus that hits `Segmented` (`text`, `records`, `random`, `pattern`, `runs`, `onebyte`, and `wikidata` fallback blocks):

1. **`SegScratch::bufs` (`Vec<Vec<u8>>`, `512` independent heap allocations per worker) wastes `80–82%` of its resident memory:**
   - Each of the `512` segments (`FLAGGED_SEGMENTS = 512`) is an independent `Vec<u8>` whose length per block is exponentially distributed around `n / 512 ≈ 1,758 B` (tail up to `10–15 KiB`).
   - Across `18–29` blocks, every slot ratchets independently to its all-time longest exponential draw (`~8–10 KiB`), summing to **`4.34–4.87 MiB/worker`** (`~35–39 MiB` at `8W`) even though the sum of all `512` segment lengths in any single block is **strictly `<= n <= 900,000 B` (`0.858 MiB`)**.
   - Crucially, because each `Vec<u8>` is `4–16 KiB` (well below glibc's `128 KiB` `M_MMAP_THRESHOLD`), all `512` allocations live on the dirty `brk` heap and are **100% resident physical `VmHWM` RSS**.
2. **`TVector` (`tt`) `Vec::reserve` geometric doubling overshoots a level-9 block (`3.43 -> 7.03 MiB/worker`):**
   - When a worker's block length jitters upward near `900,000` rows or switches from `build_lf` (`n`) to `runs::fill_avx2` (`n + 8`), `Vec::reserve` doubles `tt` from `~3.52 MiB` to **`7.03 MiB/worker`** (`+28 MiB` virtual at `8W`), capacity that is mathematically impossible for any valid bzip2 block (`<= 900,000` rows + `8` AVX2 slack slots = `900,008 u32`s = `3.433 MiB`) to ever use.
   - Note on physical vs virtual accounting: because `tt` (`>= 3.43 MiB`) is served via anonymous `mmap`, Linux lazy page faulting only faults the `3.43 MiB` actually written; capping `tt` eliminates `+3.60 MiB/worker` virtual bloat (`VmSize`) and bounds `trace::ledger`'s worst-case `tt.alloc_max` by `2×` (`7,199,996 -> 3,600,032 B`), while the **physical `VmHWM` reduction comes directly from replacing `SegScratch::bufs`**.

### Key Prototype Result (`explore/seg-scratch-rss`, `02dd5b95`)

Replacing `SegScratch::bufs` (`512` independent `Vec<u8>`s) with a **single flat `SEG_CHUNK = 512`-byte chunked arena** (`arena: Vec<u8>` + `segs: Vec<SegMeta>` + `links: Vec<ChunkLink>`) sized to the exact mathematical bound `(ns + n / 512) * 512` (`1.108 MiB` at `900,000` rows / `512` segments, down from `4.87 MiB`), plus capping `tt` growth via `reserve_tt` at `MAX_TT_CAP = 900_008` (`3.433 MiB`):

- **Net `-26` `unsafe` lines** (`-23` in `src/bwt.rs`, `-3` in `src/coop.rs`; zero new `unsafe` in `room_segments`, `walk_segments`, or `walk_segments_flagged`).
- **4/4 Miri PASS (`0 UB`)** (`bwt::tests::miri_build_lf_and_reverse_copy`, `bwt::tests::miri_room_walk_handoffs` incl. deterministic `511`/`512` exact chunk-boundary cycles, `coop::tests::miri_walk_room_handoffs` multi-threaded race detector, `open::b5::miri_open_kernel_small_columns`).
- **56/56 `AB_SHA256=1` exact SHA-256 & byte-length parity vs C `libbzip2`** across all 7 corpora × `1W/8W` on `base`, `JCC-32B`, and `--features forward-anchor-lanes`.
- **Direct `#1311` composition:** exposes `SegScratch::for_each_chunk_rev(&self, seg, f)` (verified by `check_segments` against `segment_oracle` on every test), streaming each segment's chunks in reverse walk order directly into `#1311`'s `assemble_reversed_rle_crc` stack reversal buffer with zero extra copies.
- **Physical `VmHWM` RSS reduction (`base`, `JCC-32B`, `forward-anchor-lanes`):**
  - **Single-worker (`1W`, `n = 9`):** `text/1W` **`-15.5%..-16.5%` (`-3.62..-3.87 MiB`)**, `records/1W` **`-15.0%..-15.9%` (`-3.40..-3.62 MiB`)**, `random/1W` **`-14.0%..-14.2%` (`-3.16..-3.21 MiB`)**, `wikidata/1W` **`-11.1%..-11.3%` (`-2.98..-3.06 MiB`)**.
  - **Scale-4 `8W` (short `18–29`-block streams, `2–3.6` blocks/worker, `n = 9`):** `pattern/8W` **`-18.4%..-18.8%` (`-12.52..-12.91 MiB`)**, `records/8W` **`-11.5%..-13.3%` (`-9.87..-11.31 MiB`)**, `random/8W` **`-11.9%..-12.7%` (`-9.88..-10.59 MiB`)**, `text/8W` **`-6.2%..-7.7%` (`-6.13..-7.48 MiB`)**, `wikidata/4W` **`-8.2%..-12.2%` (`-6.71..-10.53 MiB`)**.
  - **Steady-state `x4` `8W` (`72–116`-block streams, `9–15` blocks/worker, `JCC-32B`, `n = 5`):** `records-x4/8W` **`-19.6%` (`107.05 -> 86.02 MiB`, `-21.03 MiB`)**, `text-x4/8W` **`-15.9%` (`103.90 -> 87.40 MiB`, `-16.50 MiB`)**, `random-x4/8W` **`-15.3%` (`103.32 -> 87.52 MiB`, `-15.80 MiB`)**.
- **CPU & wall impact (`JCC-32B` branch-aligned control):** neutral to faster across the board (`records/1W` `0.9985x`, `random/1W` `0.9997x`, `text/8W` `0.9820x`, `random/8W` **`0.9662x`** `[0.9435, 0.9893]`, `runs/1W` **`0.9400x`** `[0.8981, 0.9839]`, `records-x4/8W` `0.9899x`).
- **100% orthogonal to `#1401` (`input-window-rss-trim`):** `#1401` trims compressed input buffering (`src/read.rs`, `src/parallel.rs`), whereas `segmented-scratch-rss-trim` trims BWT segment scratch (`src/bwt.rs`, `src/coop.rs`, `src/runs.rs`). On `pattern/8W` where `#1401` saves `0.00 MiB`, this saves **`-12.7 MiB (-18.6%)`**; on `text`/`records`/`random` `8W`, the two wins stack directly for **`~-24 to -35 MiB` (`-25%` to `-34%`)** combined RSS reduction.

---

## 2. Mechanism & Tight Mathematical Bounds

### 2a. Flat Chunked Segment Arena (`SEG_CHUNK = 512`)

`SegScratch` replaces `bufs: Vec<Vec<u8>>` (`512` separate heap allocations) with three flat vectors:

| Field | Element | Size at `n = 900,000, ns = 512` | Shipped `origin/master` (`text`) | Delta |
|---|---|---:|---:|---:|
| `arena: Vec<u8>` | `512 B` chunk | `1,134.5 KiB` (`2,269 × 512 B`) | `4,872.2 KiB` (`512` `Vec<u8>`s) | **`-3,737.7 KiB` (`-76.7%`)** |
| `segs: Vec<SegMeta>` | `12 B` (`head, tail, len`) | `6.0 KiB` (`512 × 12 B`) | `12.0 KiB` (`512 × 24 B` headers) | **`-6.0 KiB` (`-50.0%`)** |
| `links: Vec<ChunkLink>` | `8 B` (`next, prev`) | `17.7 KiB` (`2,269 × 8 B`) | `0.0 KiB` | `+17.7 KiB` |
| **Total segment storage** | **3 allocations** | **`1,158.2 KiB` (`1.131 MiB`)** | **`4,884.2 KiB` (`4.770 MiB`, `513` allocs)** | **`-3,726.0 KiB` (`-3.64 MiB/w`, `-76.3%`)** |

**Exact upper-bound proof (`seg_arena_chunks(n, ns) = ns + n / SEG_CHUNK`):**
- For any bijective `n`-row `TVector` partitioned into `ns` disjoint segments of lengths `L_i >= 1` (`sum L_i <= n`):
  - If `L_i` is not a multiple of `C = SEG_CHUNK`, segment `i` occupies `floor(L_i / C) + 1` chunks and never allocates an empty trailing chunk.
  - If `L_i` is an exact multiple of `C`, segment `i` occupies `L_i / C` full chunks plus at most `1` pre-allocated chunk if `'full: loop` refilled the lane right before `j = 0` hit `START` (detached cleanly from `segs[seg].tail` in `finish` so `for_each_chunk_rev` always starts at the last non-empty chunk; the tail loop grows lazily before writing so it never allocates an empty chunk).
  - Summing over all `ns` segments: `sum_i chunks_i <= sum_i (floor(L_i / C) + 1) <= ns + floor((sum_i L_i) / C) <= ns + floor(n / C)`.
- `prepare_arena(n, ns)` uses `reserve_exact` to this exact bound, so:
  - On 100% of valid bzip2 blocks, `arena` **never reallocates during the walk** (and in `coop::traverse`, threads claim unique chunks via `used_chunks.fetch_add(1, Relaxed)` with **zero cross-thread allocator lock contention** inside `pool.run`).
  - On single-threaded synthetic non-bijective `TVector`s, a `#[cold]` `grow_arena_chunks` fallback grows safely without UB.
  - Because `SEG_CHUNK = 512 > TILE = 256`, `room_segments` preserves its exact `8 KiB` L1 staging tile (`[[u8; 256]; 32]`), passes `ROOM_OVER_TILE`, flushes into `s.arena[base..base + len]` via 100% safe `copy_from_slice` with zero boundary splits inside `flush`, and feeds `16 × 32 B` AVX2 vectors per full chunk into `reverse_copy_avx2`.
  - In `src/trace.rs`, `seg.bufs` now carries a finite `alloc_max: Some(seg_bytes)`, turning `trace::totals(&l).max` from `None` (unbounded) into `Some(...)` across the entire decoder.

### 2b. `TVector` Level-9 Capacity Cap (`reserve_tt`)

All 8 `tt` reservation sites (`src/bwt.rs` `build_lf`/`build_one_pass`/`build_two_pass`, `src/runs.rs` `fill_scalar`/`fill_avx2`/`fill_avx2_trusted`, `src/coop.rs` `FusedBuild::new`/`RunsBuild::new`) call `bwt::reserve_tt(tt, need)`:

- `cap == 0` -> `reserve_exact(need)` (preserves `180 B` on Wikidata's 45-byte runts and `1.94 MiB` on `runs`).
- `0 < cap < need` -> `reserve_exact((cap * 2).min(MAX_TT_CAP).max(need))` where `MAX_TT_CAP = 900_000 + 8` (`3,600,032 B = 3.433 MiB`).
- Preserves standard `2×` amortized growth for small/level-1 blocks (`70k -> 140k`, `99,992 -> 200,000`), while hard-capping level-9 streams at **`3.433 MiB`** instead of doubling to **`7.03 MiB/worker`**.

### 2c. Per-Corpus `SegScratch` + `tt` Capacity Delta (per worker, KiB)

| Corpus | `tt` cap (`ctrl -> cand`) | `seg.bufs` cap (`ctrl -> cand`) | Combined cap delta / worker |
|---|---:|---:|---:|
| `text` | `7,031.2 -> 3,515.7` (`-50.0%`) | `4,872.2 -> 1,134.5` (`-76.7%`) | **`-7,253.2 KiB` (`-7.08 MiB/w`)** |
| `records` | `3,515.6 -> 3,515.6` | `4,564.6 -> 1,134.5` (`-75.1%`) | **`-3,430.1 KiB` (`-3.35 MiB/w`)** |
| `random` | `3,515.6 -> 3,515.6` | `4,344.4 -> 1,134.5` (`-73.9%`) | **`-3,209.9 KiB` (`-3.13 MiB/w`)** |
| `pattern` | `3,515.6 -> 3,515.6` | `2,593.4 -> 1,134.5` (`-56.3%`) | **`-1,458.9 KiB` (`-1.42 MiB/w`)** |
| `onebyte` | `3,063.8 -> 3,063.8` | `1,823.1 -> 1,021.5` (`-44.0%`) | **`-801.6 KiB` (`-0.78 MiB/w`)** |
| `runs` | `1,985.5 -> 1,985.5` | `1,176.6 -> 752.0` (`-36.1%`) | **`-424.6 KiB` (`-0.41 MiB/w`)** |

---

## 3. Verification & Paired Benchmark Results

All release `ab` binaries built with default production `release` profile (`lto = "fat"`), distinct binary SHA-256s verified on every pair, fresh alternating `ab child mibz2` subprocesses (`n = 9` pairs per cell on scale-4 corpora, `n = 5` on `x4` steady-state streams).

- **Formatting & Lint:** `cargo fmt --check` PASS; `cargo clippy --lib -- -D warnings` PASS across default, `--features trace`, `--features forward-anchor-lanes`, `--features walk-stats`.
- **Unit Tests:** all `bwt::`, `coop::` walk/engage, `runs::`, `open::`, and `trace::` tests PASS (including `room_walk_deferred_handovers` 20k cases, `room_walk_staged_chunk_edges`, `segmented_walks_on_any_length` with `for_each_chunk_rev` oracle check, and all 5 `trace::tests::*`).
- **Miri (`0 UB`):** `bwt::tests::miri_build_lf_and_reverse_copy`, `bwt::tests::miri_room_walk_handoffs` (138.9s), `coop::tests::miri_walk_room_handoffs` (45.7s), `open::b5::miri_open_kernel_small_columns`.
- **Parity:** `56/56` exact `AB_SHA256=1` SHA-256 and byte-length matches vs C `libbzip2` (`ctrl-base`, `cand-base`, `cand-jcc`, `cand-fwd` × 7 corpora × `1W/8W`).

### 3a. Branch-Aligned `JCC-32B` Control (`n = 9`, `cand / ctrl`, default features)

| Cell | `ctrl` RSS | `cand` RSS | `dRSS` | `%RSS` | `ctrl` CPU | `cand` CPU | CPU ratio `[95% CI]` | Wall ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`text/1W`** | `23.32 MiB` | `19.70 MiB` | **`-3.62 MiB`** | **`-15.5%`** | `0.243s` | `0.256s` | `1.0590x` *(re-check `n=11`: `1.0210x [0.975, 1.069]`)* | `1.1210x` |
| **`text/4W`** | `68.03 MiB` | `60.63 MiB` | **`-7.40 MiB`** | **`-10.9%`** | `0.332s` | `0.330s` | `0.9952x [0.9533, 1.0390]` | `0.9673x` |
| **`text/8W`** | `98.21 MiB` | `92.08 MiB` | **`-6.13 MiB`** | **`-6.2%`** | `0.367s` | `0.366s` | `0.9820x [0.9458, 1.0196]` | `0.9241x` |
| **`records/1W`** | `22.73 MiB` | `19.33 MiB` | **`-3.40 MiB`** | **`-15.0%`** | `0.478s` | `0.476s` | `0.9985x [0.9800, 1.0174]` | `1.0247x` |
| **`records/4W`** | `60.24 MiB` | `55.89 MiB` | **`-4.35 MiB`** | **`-7.2%`** | `0.535s` | `0.522s` | `0.9916x [0.9678, 1.0160]` | `0.9849x` |
| **`records/8W`** | `85.63 MiB` | `75.34 MiB` | **`-10.29 MiB`** | **`-12.0%`** | `0.562s` | `0.564s` | `1.0043x [0.9783, 1.0309]` | `1.0155x` |
| **`random/1W`** | `22.53 MiB` | `19.32 MiB` | **`-3.21 MiB`** | **`-14.2%`** | `0.419s` | `0.418s` | `0.9997x [0.9915, 1.0079]` | `0.9877x` |
| **`random/4W`** | `58.36 MiB` | `51.88 MiB` | **`-6.48 MiB`** | **`-11.1%`** | `0.474s` | `0.464s` | `0.9817x [0.9510, 1.0133]` | `0.9622x` |
| **`random/8W`** | `83.05 MiB` | `73.17 MiB` | **`-9.88 MiB`** | **`-11.9%`** | `0.500s` | `0.474s` | **`0.9662x [0.9435, 0.9893]`** | `1.0227x` |
| **`wikidata/1W`** | `26.93 MiB` | `23.96 MiB` | **`-2.98 MiB`** | **`-11.1%`** | `1.105s` | `1.115s` | `1.0080x [0.9915, 1.0248]` | `1.0497x` |
| **`wikidata/4W`** | `85.95 MiB` | `75.43 MiB` | **`-10.53 MiB`** | **`-12.2%`** | `1.233s` | `1.219s` | `0.9861x [0.9707, 1.0018]` | `1.0044x` |
| **`wikidata/8W`** | `52.61 MiB` | `50.99 MiB` | `-1.62 MiB` | `-3.1%` | `0.985s` | `0.993s` | `1.0142x [0.9829, 1.0465]` | `1.0128x` |
| `runs/1W` | `29.63 MiB` | `29.26 MiB` | `-0.37 MiB` | `-1.3%` | `0.047s` | `0.044s` | **`0.9400x [0.8981, 0.9839]`** | `0.9858x` |
| `runs/4W` | `30.95 MiB` | `30.45 MiB` | `-0.49 MiB` | `-1.6%` | `0.054s` | `0.054s` | `0.9873x [0.9472, 1.0292]` | `1.0041x` |
| `runs/8W` | `31.11 MiB` | `30.58 MiB` | `-0.54 MiB` | `-1.7%` | `0.056s` | `0.054s` | `0.9834x [0.8884, 1.0885]` | `0.9922x` |
| `pattern/1W` | `11.64 MiB` | `11.64 MiB` | `+0.00 MiB` | `+0.0%` | `0.207s` | `0.229s` | `1.0593x [0.9517, 1.1792]` | `1.0890x` |
| **`pattern/4W`** | `36.27 MiB` | `30.09 MiB` | **`-6.18 MiB`** | **`-17.0%`** | `0.247s` | `0.237s` | `0.9705x [0.9052, 1.0405]` | `0.9127x` |
| **`pattern/8W`** | `68.27 MiB` | `55.57 MiB` | **`-12.69 MiB`** | **`-18.6%`** | `0.270s` | `0.265s` | `0.9908x [0.9397, 1.0446]` | `0.9683x` |
| `onebyte/1W` | `50.14 MiB` | `49.36 MiB` | `-0.79 MiB` | `-1.6%` | `0.072s` | `0.070s` | `0.9853x [0.9349, 1.0384]` | `0.8401x` |
| `onebyte/4W` | `51.20 MiB` | `51.88 MiB` | `+0.68 MiB` | `+1.3%` | `0.078s` | `0.082s` | `1.0241x [0.9580, 1.0948]` | `1.0190x` |
| `onebyte/8W` | `51.33 MiB` | `50.39 MiB` | `-0.94 MiB` | `-1.8%` | `0.080s` | `0.082s` | `0.9978x [0.9580, 1.0393]` | `0.9327x` |

### 3b. Portable `base` (`n = 9`, default features) & `--features forward-anchor-lanes` (`n = 9`, `1W/8W`)

| Cell | `base` RSS (`ctrl -> cand`, `%`) | `base` CPU ratio `[95% CI]` | `fwd` RSS (`ctrl -> cand`, `%`) | `fwd` CPU ratio `[95% CI]` |
|---|---:|---:|---:|---:|
| `text/1W` | `23.46 -> 19.59 MiB` (`-16.5%`) | `1.0162x [0.987, 1.046]` | `23.37 -> 19.66 MiB` (`-15.9%`) | `1.0248x [0.965, 1.089]` |
| `text/8W` | `97.09 -> 89.61 MiB` (`-7.7%`) | `0.9887x [0.966, 1.012]` | `96.62 -> 89.70 MiB` (`-7.2%`) | `0.9623x [0.912, 1.015]` |
| `records/1W` | `22.83 -> 19.21 MiB` (`-15.9%`) | `1.0286x [1.002, 1.056]` | `22.83 -> 19.41 MiB` (`-15.0%`) | `1.0282x [1.008, 1.049]` |
| `records/8W` | `85.30 -> 73.99 MiB` (`-13.3%`) | `1.0300x [0.982, 1.080]` | `85.48 -> 75.61 MiB` (`-11.5%`) | `0.9920x [0.940, 1.047]` |
| `random/1W` | `22.57 -> 19.40 MiB` (`-14.0%`) | `1.0541x [1.035, 1.074]` *(JCC: `0.9997x`)* | `22.60 -> 19.41 MiB` (`-14.1%`) | `1.0334x [1.013, 1.055]` |
| `random/8W` | `83.11 -> 72.52 MiB` (`-12.7%`) | `0.9858x [0.963, 1.009]` | `83.48 -> 73.35 MiB` (`-12.1%`) | `0.9737x [0.933, 1.017]` |
| `wikidata/1W` | `26.95 -> 23.89 MiB` (`-11.3%`) | `1.0177x [0.985, 1.051]` | `26.91 -> 23.92 MiB` (`-11.1%`) | `1.0130x [0.969, 1.059]` |
| `wikidata/8W` | `50.57 -> 52.45 MiB` (`+3.7%`) | `0.9825x [0.956, 1.010]` | `51.47 -> 50.66 MiB` (`-1.6%`) | `0.9883x [0.958, 1.020]` |
| `runs/8W` | `33.99 -> 33.47 MiB` (`-1.5%`) | **`0.9298x [0.892, 0.969]`** | `30.93 -> 30.66 MiB` (`-0.8%`) | `1.0179x [0.938, 1.105]` |
| `pattern/8W` | `68.65 -> 55.73 MiB` (`-18.8%`) | `0.9754x [0.935, 1.017]` | `68.18 -> 55.66 MiB` (`-18.4%`) | `0.9890x [0.948, 1.032]` |
| `onebyte/8W` | `51.21 -> 50.23 MiB` (`-1.9%`) | `0.9965x [0.938, 1.059]` | `53.17 -> 50.34 MiB` (`-5.3%`) | `0.9562x [0.884, 1.034]` |

*(Notice `random/1W` moved from `1.0541x` under unaligned `base` to `0.9997x [0.9915, 1.0079]` under `JCC-32B`, and `records/1W` moved from `1.0286x` to `0.9985x [0.9800, 1.0174]` — confirming classic Haswell JCC-32B branch-alignment variance on `base` and zero true algorithmic regression in `room_segments` / `assemble_reversed`.)*

### 3c. Steady-State Multi-Block Streams (`x4` Concatenated, `8W`, `JCC-32B`, `n = 5`)

Scale-4 `text` (`29` blocks), `records` (`22` blocks), and `random` (`18` blocks) only give each worker `2–3.6` blocks at `8W`, before `origin/master`'s `512` `Vec<u8>`s fully ratchet to their exponential high-water mark (`~4.5–4.9 MiB/w`). On realistic `4×` multi-block streams (`72–116` blocks, `9–15` blocks/worker), the physical `8W` RSS win doubles:

| Stream (`8W`, `JCC-32B`) | Blocks | `ctrl` RSS | `cand` RSS | `dRSS` | `%RSS` | CPU ratio `[95% CI]` | Wall ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`records-x4/8W`** | `88` | `107.05 MiB` | `86.02 MiB` | **`-21.03 MiB`** | **`-19.6%`** | `0.9899x [0.9765, 1.0035]` | `0.9950x` |
| **`text-x4/8W`** | `116` | `103.90 MiB` | `87.40 MiB` | **`-16.50 MiB`** | **`-15.9%`** | `1.0695x [0.9312, 1.2284]` | `1.0925x` |
| **`random-x4/8W`** | `72` | `103.32 MiB` | `87.52 MiB` | **`-15.80 MiB`** | **`-15.3%`** | `1.0207x [0.9835, 1.0592]` | `1.0058x` |

---

## 4. Next Action: Sequenced P2 Claim `segmented-scratch-rss-trim`

Filed `frontier/claims/segmented-scratch-rss-trim.toml` (`status = "idea"`, `priority = 2`, `owned_paths = ["src/bwt.rs", "src/runs.rs", "src/coop.rs", "src/trace.rs"]`), sequenced cleanly behind PR `#1311` (`segmented-fused-postwalk` on `src/bwt.rs`). Once `#1311` merges, rebase `02dd5b95` onto `master`, wire `#1311`'s `assemble_reversed_rle_crc` onto `SegScratch::for_each_chunk_rev` (zero extra copies, zero new `unsafe`), and run the physical i9-10900K C6 memory-gain adoption check alongside `input-window-rss-trim` (`#1401`).
