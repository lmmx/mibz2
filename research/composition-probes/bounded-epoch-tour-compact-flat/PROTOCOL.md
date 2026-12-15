# Protocol: Bounded-Epoch Direct-to-Out Touring & Selective-LONG Compact Flat Spelling

- **Investigation:** `decoder-composition--bounded-epoch-tour-compact-flat`
- **Mechanism:** `epoch-direct-out-tour-selective-long-flat`
- **Base pin:** `origin/master` `c3d012bb5b3f3df8061c56ad46922a22749cd0cc`
- **Safety & Scope:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`, public APIs, or defaults. All candidate arms compile into isolated scratch directories under `target/bounded-epoch-tour/` with identical `rustc` flags (`--edition=2021 -Copt-level=3 -Ccodegen-units=1 --cfg feature="pooled-division"`), compile-time specialized per arm (zero runtime mode-switch tax).
- **Corpus:** Pinned Wikidata (`target/corpus/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 raw bytes, reference raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, `×4` resident = 1,724 blocks, 838,800,784 decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).

## Research Question

PRs #3070 and #3072 proved that immediate flat spelling (`Flat`) and 96-anchor 8-lane absorbing-sentinel touring (`Tour`) interact super-additively (`FT/S = 0.899–0.931` process CPU, `45/45` wins), yet both incur severe physical costs:
1. `Tour`'s `96 × Vec<u16>` tour tape retains up to `2.22 MiB/worker` (`+8.4%..+19.5%` RSS at `W=8`, violating the `<= 1.08×` RSS gate) and adds `+421..+581 MB/pass` DRAM traffic on physical i9 (`2026-12-12-tour-release-readback.md`).
2. Raw `Flat` retains a `512 KiB/worker` append-only tape containing `~270 KiB` of dead intermediate concatenations and un-deduplicated `LONG` words (`313 KiB` live vs `48.5 KiB` stock) and inflates `inline16` `1.74×` (`16.5 -> 28.7 KiB`, max `62.3 KiB`), causing standalone `Flat` to lose on stock `lanes.rs` (`F/S = 0.993–1.029`).

We test three executable, zero-unsafe mathematical/architectural inventions designed to preserve or exceed `FT`'s CPU gain while slashing its physical memory and DRAM traffic:

1. **Selective-LONG Compact Flat Spelling (`CF` and `CFS`):**
   - `CF`: Keeps `FlatElim`'s DAG-free, DFS-free immediate flat elimination in a dynamically grown transient scratch (never retained as `spelling`), skips short-word hashing (`n < 15`), and deduplicates + compacts *only* live `LONG` words (`n >= 15`, `~450/block`) through a `4 KiB` stack direct-mapped hash table into a compact L2-resident `self.spelling` (`~43.5 KiB` live, `FLAT_LONG = false`).
   - `CFS`: Extends `CF` with a zero-loop 1-probe `8 KiB` L1-resident direct-mapped `u128` hash table for short words (`n < 15`), restoring both `inline16` (`~16.5 KiB` L1d-resident) and `spelling` (`~43.5 KiB` L2-resident) without DAG or DFS overhead.

2. **Bounded L1-Resident Epoch-Decoupled Direct-to-`out` Touring (`ET`):**
   - Eliminates the `2.22 MiB/worker` full-block tour tape completely.
   - Phase 1 (Chase Epoch): 8 lanes chase `edges[j]` in lockstep using absorbing sentinels (`QUANTUM = 32`) into a fixed stack/L1-resident buffer (`8 × EPOCH × 2 B <= 16 KiB` total; zero heap tape, zero `inline16`/`spelling`/`out` touches). Mid-epoch segment completions record exact per-lane run boundaries and refill anchors immediately to maintain 8-lane MLP.
   - Phase 2 (Spell Epoch): Emits one lane at a time sequentially *directly into `4 KiB` chunks inside `out`* (eliminating `lanes.rs`'s `4 × 4 KiB` slab copies), immediately recycling partial tail slots onto a small free stack on segment completion (`tails <= N * 4 KiB`, total retained scratch `<= 132 KiB`, `~17×–30×` smaller than `Tour`, zero tape DRAM traffic).

3. **Single-Arena Paged & Variable-Width Packed Touring (`PT16` and `PT`):**
   - Replaces `Tour`'s `96 × Vec<u16>` power-of-2 fragmentation with a single contiguous bump-allocated paged arena (`PAGE = 512` units, linked via `next_page: Vec<u32>`), retaining pure 2-phase separation and zero chunk permutation / backward shift.
   - `PT16` stores `u16` codes (`512 u16 = 1 KiB` pages), isolating 96-Vec elimination.
   - `PT` applies 1-byte / 2-byte prefix code packing (`0..127 -> 1 B`, `128..32767 -> 2 B` or `0..223 -> 1 B`, `224..8415 -> 2 B` selected in Phase 0 census) inside `512 B` pages, shrinking live tour tape footprint into the `256 KiB` L2 cache.

## Experimental Phases & Frozen Decision Rules

### Phase 0: Exactness Gate + Micro-Census & Parameter Screen (`seq` Wikidata ×1/×4)
- **Pre-timing exactness gate (mandatory before any timed comparison):**
  1. `test_edge`: 100% byte-exact on all valid edge streams (empty, 1 B, single-run, alternating, Fibonacci 500k, periodic mixed crossing `4 KiB` slabs, doubling 880k, random 300k, all-256-byte, multi-stream) and exact `Ok/Err` parity on all 45 truncated/corrupt/bit-flipped streams across `seq`, `bz_w2`, `pool_w2` for every arm.
  2. Full Wikidata `×4` (`838,800,784 B`) byte-for-byte parity against independent Python `bz2.decompress` (`wikidata.raw`) for every arm across `seq`, `bz_w2`, and `pool_w2`, with exact engagement invariants (`932/932` Open blocks, `0` fallbacks/overruns).
- **Census:** Exact code-width distribution (`<128`, `<224`, `<256`, `>=256`), `LONG`/`short` counts, `inline16` and `spelling` live/allocated bytes, `flat_scratch` peak, and tour tape/scratch peak bytes across all 233 Wikidata Open blocks.
- **Screen:** Compare `ET` parameters `(N ∈ {32, 48}, EPOCH ∈ {512, 1024})` and `PT` cutoff (`128` vs `224`) on `seq` (3 balanced reps) to freeze the single best `ET` and `PT` parameterization before the full public-decoder grid.

### Phase 1: Full Matched Public-Decoder & Pool Grid (Balanced Randomized Rounds)
- **Arms:** `S` (unmodified stock), `FT` (unbounded PR #3070/#3072 reference), `CF`, `CFS`, `ET`, `CF_ET`, `CFS_ET`, `CF_PT16`, `CFS_PT` (each compiled as its own zero-switch binary).
- **Routes:**
  - Sequential public kernel: `seq`
  - Public `BzReader::parallel`: `bz_w1`, `bz_w2`, `bz_w3`, `bz_w8` (default `4*W` slots) and `bz_w8_2w` (`2*W = 16` slots)
  - Parallel-scan `decode_pooled`: `pool_w1`, `pool_w2`, `pool_w3`, `pool_w8`
- **Rounds:** 5 balanced randomized rounds per arm × route (plus 3-rep quiet stage dissection on `seq` and per-thread `schedstat` attribution on `bz_w3`, `bz_w8`, `pool_w8` for the finalists vs `S` and `FT`).
- **Metrics:** Steal-immune process CPU (`rusage` user+sys ms & timed-pass `utime+stime` ticks), wall time (median + order stats), peak RSS (`VmHWM` KiB), minor page faults, exact per-worker retained scratch bytes, and tape bytes written/read.

### Frozen Decision Rules
- **D1 (Standalone Compact Flat Rescue):** `CF` or `CFS` rescues standalone `Flat` on stock `lanes.rs` iff `arm/S` process CPU `<= 0.965` across `seq`, `bz_w2`, `bz_w3`, `pool_w3` (majority paired wins in every route) AND `arm/S` RSS `<= 1.03`.
- **D2 (Bounded Epoch Tour vs Unbounded `FT`):** `CF_ET` or `CFS_ET` succeeds as a zero-tape replacement iff `arm/S` process CPU `<= 0.94` across `seq`, `bz_w2`, `bz_w3`, `bz_w8`, `pool_w3`, `pool_w8` AND `arm/S` peak RSS `<= 1.04` at `bz_w8` & `pool_w8` AND per-worker tour scratch `<= 160 KiB` (`>= 13×` below `Tour`'s `2,220 KiB`).
- **D3 (Packed Single-Arena Paged Tour vs Unbounded `FT`):** `CF_PT16` or `CFS_PT` succeeds as a compact full-tour replacement iff it matches or beats `FT` CPU (`arm/FT <= 1.015`, `arm/S <= 0.93`) while cutting per-worker tour capacity `>= 4×` (`<= 550 KiB`) and holding `arm/S` peak RSS `<= 1.06` at `bz_w8` (and `<= 1.03` with `slots = 2*W`).
- **D4 (Hardware Dispatch Gate):** No physical i9 run is queued directly from this VM-only study; if any arm passes D2 or D3 cleanly with `>= 6%` process CPU savings over unmodified stock `S` and `<= 1.05×` RSS at `W=8`, record it as a candidate mechanism with exact pins and remaining physical questions (including Seat D's serial-scanner supply boundary in `BzReader`).
