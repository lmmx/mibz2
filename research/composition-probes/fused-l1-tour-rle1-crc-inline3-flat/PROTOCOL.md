# Frozen Protocol: L1-Tiled Fused Tour–RLE1–CRC32 & Inline3 Compact Flat Spelling

**Investigation:** `decoder-composition--fused-l1-tour-rle1-crc-inline3-flat`  
**Mechanism:** `l1-tiled-direct-final-tour-rle1-crc-inline3-compact-flat`  
**Base pin:** `origin/master` `cfcee379725c8af1d0a185522785f54496b1ec8e`  
**Date frozen:** 2026-12-12 (frozen before any timed measurements)  
**Safety & Scope:** All new modules `#![forbid(unsafe_code)]`. Zero edits to repository `src/`, public APIs, or production defaults. All overlays compile into isolated scratch build directories under `target/fused-l1-tour/`. No physical i9 queue entry submitted from this VM investigation.

---

## 1. Research Question

PRs #3070 and #3072 established that Immediate Flat Spelling (`Flat`) and 96-anchor 8-lane Absorbing-Sentinel Touring (`Tour`) combine super-additively (`FT/U = 0.929..0.966` process CPU), because `Tour` separates Phase 1 (dependent edge chasing on `edges[..m]`) from Phase 2 (sequential write-once emission). However, `FT` carries three severe physical costs documented in PR #3070/#3072/#3073 and Seat D's i9 intervention (`2026-12-12-1607-physical-issue.md`):

1. **Tour 96-`Vec` RSS ratchet & DRAM traffic:** `96 Vec<u16>` buffers independently ratchet to extreme-value maxima (`2,168 KiB/worker`, `17.3 MiB` @ 8W), driving `+420..580 MB/pass` extra DRAM traffic on i9.
2. **Flat `spelling` & `inline16` bloat:** Dumping all intermediate and short (`<= 15 B`) words into a `512 KiB` byte tape and dropping `LONG` (`>= 16 B`) `Dictionary::contents` deduplication inflates live `spelling` `6.5×` (`48.5 -> 313 KiB`, exceeding i9's `256 KiB` L2) and `inline16` `1.74×`.
3. **Unexploited sequential-order cross-stage fusion:** Unlike out-of-order 4-lane `lanes::walk`, `Tour::spell` emits words in strict sequential cycle order (`0..n`). Yet `FT` still writes the full `~486 KiB` pre-RLE1 block into `out`, after which `rle::unrle_in_place` (in `BzReader`/`decode_pooled`) re-reads the entire `out` buffer for `find_runs`, shifts the tail twice via `copy_within` whenever any RLE1 run exists, and re-reads `out` for `crc32` (and `decode_block` copies `s.ll` -> `out` via `unrle` + re-reads `out` for `crc32`).

**Question:** Can a unified `#![forbid(unsafe_code)]` construction combining:
- **`PagedTour` (`fallback.tt`-backed):** Single flat pool of fixed `512`-`u16` (`1 KiB`) pages packed 2 codes per `u32` inside `OpenCells`'s lifetime-disjoint `fallback.tt` (`Vec<u32>`, zero `96-Vec` ratchet, zero new tour allocation on mixed Wikidata streams);
- **`Inline3-CompactFlat`:** Register-packed `0..=3`-byte handles inside `u32` (zero flat-tape reads/writes for 1–3 B words, `256 KiB` L2-resident scratch tape), zero short-word hashing, and preserved `LONG` (`>= 16 B`) `Dictionary::contents` deduplication & compaction into L2-resident `self.spelling` (`~43.5 KiB` live); and
- **L1-Tiled Direct-Final Fused `Spell -> RLE1 -> CRC32`:** Spelling in `16 KiB` L1d-resident tiles directly into `out`, checking `find_runs` while L1-hot (zero-copy + L1-hot `crc::update_with` on clean tiles; `16 KiB` L1-hot tile expansion with zero whole-block `copy_within` shift on RLE1-hit tiles; exact 2-byte `(prev_byte, prev_run)` cross-tile state machine including `RunUnfinished`),

preserve or exceed `FT`'s CPU advantage over unmodified stock `U` across `seq`, public `BzReader` (`bz_w1..w3`), and `decode_pooled` (`pool_w1..w3`), while slashing `FT`'s `+2,584 KiB/worker` RSS overhead to near-zero (`<= 1.015x` `C` RSS on `bz_w3`, `<= 1.035x` on `pool_w3`) and eliminating whole-block RLE1 `copy_within` and L2/L3 `out` re-reads?

---

## 2. Arms (7 Matched Arms)

All overlay arms live in one binary (`overlay`) switched via runtime configuration, paired against an independent unmodified `origin/master` binary (`U`):

| Arm | Binary | Induction | Tour / Walk | RLE1 + CRC32 |
|---|---|---|---|---|
| `U` | `stock` | Stock `Open` | Stock 4-lane `lanes::walk` | Stock `unrle` / `unrle_in_place` + `crc32` |
| `C` | `overlay` | Stock `Open` | Stock 4-lane `lanes::walk` | Stock `unrle` / `unrle_in_place` + `crc32` |
| `FT` | `overlay` | Baseline `Flat` (`512 KiB`, no dedup) | Baseline `96 Vec<u16>` `Tour` (`2.17 MiB`) | Stock `unrle` / `unrle_in_place` + `crc32` |
| `PT` | `overlay` | Stock `Open` | `fallback.tt`-backed `PagedTour` (`1 KiB` pages) | Stock `unrle` / `unrle_in_place` + `crc32` |
| `T_L1` | `overlay` | Stock `Open` | `fallback.tt`-backed `PagedTour` | **L1-Tiled Direct-Final Fused `Spell->RLE1->CRC32`** |
| `IF_PT` | `overlay` | **`Inline3-CompactFlat`** (`256 KiB` scratch + `LONG` dedup/compact) | `fallback.tt`-backed `PagedTour` | Stock `unrle` / `unrle_in_place` + `crc32` |
| `IFT_L1` | `overlay` | **`Inline3-CompactFlat`** | `fallback.tt`-backed `PagedTour` | **L1-Tiled Direct-Final Fused `Spell->RLE1->CRC32`** |

---

## 3. Exactness & Safety Gate (Pre-Timing, Mandatory)

Before any timed run:
1. **Unit & adversarial RLE1/tile-seam/malformed suite (`test_edge`):**
   - Exhaustive tile-boundary RLE1 tests: runs of count `0`, `1`, `28`, `255` straddling `16 KiB` tile seams at every offset (`tile - 4 .. tile + 4`), back-to-back runs `aaaa\0bbbb\xff`, `aaaaa` (count byte equals run byte), `LONG` words straddling tiles, blocks that expand `> 2×` (`shift > n`), `RunUnfinished` at EOF across tile seams, single-byte / empty / periodic / Fibonacci / doubling / random / all-256-byte / multi-stream blocks, and 45+ truncated/corrupt/bit-flipped/bad-CRC streams verified across `C`, `FT`, `PT`, `T_L1`, `IF_PT`, `IFT_L1` on `seq`, `bz_w2`, `pool_w2`.
   - `Inline3-CompactFlat` exactness: verifies `0..=3`-byte inline handles, `>= 4`-byte tape handles, `len >= 8191` escape handles, spiral power-by-squaring, `LONG` deduplication collision resistance, and overflow fallback (`FLAT_SPACE` exhaustion) against stock `Open`.
2. **Full pinned Wikidata `×1` and `×4` byte-for-byte parity:**
   - Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, `209,700,196` B `×1`, `838,800,784` B `×4`, ordered `u64` fold `2207528678264994632`).
   - 100% byte-for-byte equality across all 7 arms × all routes (`seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`).
   - Exact engagement invariants: `932` Open admissions on `×4`, `0` `Inline3-Flat` overflows, `0` `PagedTour` fallbacks, `0` pool fallbacks.

---

## 4. Measurement Protocol & Decision Rules

- **Corpus:** Pinned Wikidata `×4` (`1,724` blocks, `838,800,784` B per pass).
- **Routes:** `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`.
- **Stage 1 Screen (all 7 arms on `seq`, `bz_w2`, `pool_w2`, 5 balanced randomized rounds + 3-rep `diag` dissection):**
  - Records process CPU (`getrusage` `ru_utime + ru_stime` in exact microseconds AND `/proc/self/stat` ticks), monotonic wall ms, `VmHWM` (KiB), `minflt`, per-worker peak retained capacities (`tour_cap`, `flat_scratch_cap`, `spelling_cap`, `edges_cap`, `inline_cap`), `Inline3` hit rate, `LONG` dedup rate, and L1-tiled RLE1 clean-tile vs hit-tile counts.
- **Stage 2 Confirmation (`U`, `C`, `FT`, and best surviving candidate(s) across all 7 routes, 7 balanced randomized rounds):**
  - Fresh process per observation, randomized arm order per round, 1 untimed warmup + 1 timed pass (or single timed pass with exact `getrusage` CPU delta for the timed pass only!).
- **Decision Rules (Frozen):**
  - **D1 (CPU Preservation & Gain):** `IFT_L1` (or winning ablation) PASSES CPU if median paired process CPU beats unmodified stock `U` by `>= 4.0%` (`<= 0.960× U`) on `seq`, `bz_w2`, `bz_w3`, `pool_w2`, `pool_w3` (with `>= 6/7` paired wins vs `C`) AND matches or beats `FT` (`<= 1.005× FT` CPU).
  - **D2 (Physical RSS & Capacity Elimination):** `IFT_L1` PASSES memory if per-worker extra retained capacity over `C` is reduced by `>= 80%` relative to `FT`'s `+2,584 KiB/worker` (`<= +500 KiB/worker`), live `spelling` stays L2-resident (`<= 64 KiB` mean), and `VmHWM` ratio `IFT_L1/C <= 1.020` on `bz_w3` and `<= 1.045` on `pool_w3`.
  - **D3 (Cross-Stage Fusion Value):** `T_L1` vs `PT` and `IFT_L1` vs `IF_PT` measure whether L1-tiled fused `Spell->RLE1->CRC32` yields a clean paired CPU reduction (`<= 0.985×` on `seq` and `bz_w2`/`pool_w2`) beyond decoupled `PagedTour`.
  - **D4 (Scope & Stop):** If an arm regresses CPU (`> 1.005× FT`) or fails RSS, diagnose the exact bottleneck from `diag` counters and attempt at most ONE justified architectural rescue within the finite budget.

---

## 5. Finite Budget

- Elapsed budget: `<= 90` minutes from claim acquisition (lease expires `19:18 UTC`).
- Build + exactness + screen + 7-round confirmation + dissection + PR integration within one coherent session.
- Zero physical i9 dispatch; VM diagnostic & architectural proof only.
