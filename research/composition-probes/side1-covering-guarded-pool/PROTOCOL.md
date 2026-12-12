# Protocol: Zero-Hash Side-1 Covering Acquisition and 32-Byte Guarded-Pool Evaluation

- **Investigation:** `decoder-composition--side1-covering-guarded-pool`
- **Mechanisms:** `endpoint-side1-covering-pool`, `flat-cover-guarded32-eval`
- **Pinned base (`origin/master`):** `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
- **Draws on:**
  - `6d091fe6:research/composition-probes/island-loans-i9` (PR #3053 / #3090 physical 44.18 ms / 26-29 ms supplied island + sparse-count evaluator)
  - `6d091fe6:research/composition-probes/flat-spelling-tour-factorial` (`Flat` -30.1% `Open Induce` offset by +16.2% `lanes::walk` L1d regression from `inline16`/`spelling` bloat)
  - `6d091fe6:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1514-inverse-lexical.md` (U-order monotone-stack equality and prefix-covering theorem; open question: *"Can U-order naming be paid while a prior sweep is already touching the destinations?"*)
  - `6d091fe6:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1544-inverse-i9.md` (i9 physical evaluation floor and low-traffic DRAM regime)
- **Safety & Scope:** `#![forbid(unsafe_code)]`, zero changes to repository `src/` (scratch-build overlay for Track II, standalone driver for Track I). VM-only constructive cost ledger; no physical i9 claim and no workstation queue entry created here.

## 1. Research Questions

1. **Q1 (Zero-Hash Side-1 Monotone-Stack Completeness & Compaction):**
   In `OpenCells` (`src/open/endpoint.rs`), `assign_bottom` already traverses every surviving interval-exchange node along **Side 1** (`L::next(a, 0, 1) -> ... -> 0`) in ascending bottom coordinate `dst in 0..m` (`F`-order = lexicographic suffix order = U-order).
   When we replace `ExprStore`'s 24 KiB hash caches (`pairs` + `contents`) with `Flat` immediate rule expansion followed by a single zero-hash Side-1 monotone-stack equality and prefix-covering sweep (with explicit byte-equality guards for non-BWT safety):
   - Does Side-1 equality achieve 100% deduplication completeness (0 missed duplicates vs a `HashMap` oracle) and does Side-1 two-neighbor covering achieve 100% prefix-covering completeness (0 missed covered prefixes vs an exact prefix-trie oracle) across all genuine Wikidata blocks?
   - Does it remain 100% byte- and error-exact on arbitrary corrupted / non-BWT columns where Side-1 monotonicity does not hold?
   - How far does it compress `Flat`'s spelling (`313 KiB` max) and code count (`3,891` max) compared to `ExprStore` (`70 KiB` / `1,712`) and `island-loans-i9`'s `HashMap` excursion pool?

2. **Q2 (Acquisition-to-Delivery Cost Ledger — Island Origin & Paid Zero-Tape Decoder):**
   - **Track I (Island Programme Acquisition Origin — All 431 Wikidata Blocks):**
     Compare `Dense-HashMap` (`island-loans-i9` reference), `Open-Side1-Eq`, `Open-Side1-Cover` (zero-`HashMap` covering-compacted excursion pool feeding `Cursor::direct`'s exact 32-byte guarded-copy evaluator), and `Open-Side1-InlineFirst` (self-referential first-occurrence-inlined back-references, eliminating the separate excursion pool) on build time, pool/ops/stops bytes, and `Cursor::direct` + CRC + ordered fold evaluation time (at both `H=8, min=8` and `H=16, min=8`).
   - **Track II (Paid End-to-End Decoder Composition — All 431 Blocks ×1 and ×4):**
     Measure a matched `#![forbid(unsafe_code)]` scratch-build overlay on pinned `master` (`6d091fe6`) across 7 arms on one complete acquisition-to-delivery cost ledger (Huffman + RLE2 + MTF, Pass 1, Induce, Side-1 Cover, Wire, Walk/Emit, RLE1, CRC-32/BZIP2, combined CRC, ordered fold `2207528678264994632`, plus per-stage breakdown and peak RSS):
     - `Stock`: shipped `ExprStore` + `inline16` + `lanes::walk` + `unrle` + `crc32`
     - `Flat-Lanes`: `Flat` immediate spelling + `inline16` + `lanes::walk` (reproducing the `Flat` walk regression)
     - `Side1-Eq-Lanes`: `Flat` + Side-1 equality dedup -> compact `inline16` + `lanes::walk`
     - `Side1-Cover-Lanes`: `Flat` + Side-1 prefix-covering dedup -> compact covered pool + `inline16` + `lanes::walk`
     - `Side1-Cover-G32-Lanes`: `Flat` + Side-1 covering-compacted 32-byte guarded pool (`desc[code] = (pool_off << 6) | len`, zero `inline16`, 1..=32 B guarded copies without `LONG` spill) + `lanes::walk`
     - `Flat-Tour`: `Flat` + `Tour` (fast reference arm from `flat-spelling-tour-factorial`)
     - `Side1-Cover-G32-Tour`: `Flat` + Side-1 covering-compacted 32-byte guarded pool + `Tour`
     Run on `seq` (1T full decode + per-stage timers) and `bz_w2` (2T ordered `BzReader` delivery on this 2-vCPU VM) over Wikidata ×4.

## 2. Exact Input, Output, and Correctness Contract

- **Pinned real corpus:** Wikidata (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B compressed, 12 streams, 431 blocks, 209,706,557 pre-RLE1 bytes, 209,700,196 decoded bytes, raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
- **×4 ordered-delivery contract:** 4 independent copies (1,724 blocks, 838,800,784 decoded bytes), per-block CRC-32/BZIP2, combined stream CRC checks, and exact wrapping little-endian `u64` fold `2207528678264994632`.
- **Mandatory exactness gate:** Every arm must match independent reference decompression (`bzip2` / Python `bz2`) byte-for-byte on all 431 blocks (×1) and all 1,724 blocks (×4), match every block CRC and combined CRC, AND pass an adversarial synthetic suite covering:
  - Non-BWT / corrupted columns (shuffled L-runs, multi-cycle columns, broken primary) confirming identical bytes/errors to `Stock` `OpenCells` despite broken Side-1 monotonicity.
  - Exact boundary lengths `1, 2, 15, 16, 17, 31, 32, 33, 64, 256, 8192` crossing `INLINE=16`, `GUARD=32`, and `SLAB=4096` boundaries.
  - RLE1 edge cases (`aaaaa`, `aaaabbbb`, counts `0, 1, 2, 255`, `RunUnfinished`, periodic `k < n`, single-byte and all-same-byte blocks).
  - `Flat` tape overflow fallback (forcing small arena cap -> clean fallback to `ExprStore`, byte-exact).

## 3. Frozen Decision Rules (Set Before Any Timed Measurement)

- **Exactness Gate:** Any byte, CRC, fold, or adversarial edge-test mismatch voids the run (`VOID`).
- **M1 (Completeness & Compaction Gate):**
  - On all genuine Wikidata blocks, Side-1 equality has `0` missed duplicates vs `HashMap` (`100.00%`), and Side-1 two-neighbor covering has `0` missed covered prefixes vs an exact prefix-trie oracle.
  - Side-1 covering reduces `Flat`'s max per-block spelling bytes by `>= 60%` (strictly below `ExprStore`'s `70,159 B`) and reduces `Flat`'s distinct code count to `<= 1.00x` of `ExprStore`.
- **M2 (Track I — Island Programme Constructive Origin Gate):**
  - `Open-Side1-Cover` builds a byte-exact `island-loans-i9` `Tape+Cursor` programme in `<= 0.25x` (`>= 4x` faster than) `Dense-HashMap` acquisition time, shrinks the excursion pool by `>= 15%` via zero-`HashMap` prefix covering, and keeps `Cursor::direct` evaluation time `<= 1.05x` of `Dense-HashMap`.
- **M3 (Track II — Paid End-to-End Decoder Gate):**
  - **Rescue of `Flat` on `lanes::walk`:** `Side1-Cover-Lanes` or `Side1-Cover-G32-Lanes` achieves `<= 0.97x` total end-to-end time vs `Stock` on `seq` (1T) and `bz_w2` (2T), winning `>= 6/7` paired shuffled rounds, with `Open Walk <= 1.00x` of `Stock` and peak RSS `<= 1.02x` of `Stock`.
  - **Guarded-32 vs `inline16`:** `Side1-Cover-G32-Lanes / Side1-Cover-Lanes <= 0.98` (else record honest trade-off between `4 B/code` indirection + 32B copy vs `16 B/code` direct `inline16` load).
  - **Composition with `Tour`:** Report `Side1-Cover-G32-Tour` vs `Flat-Tour` on total CPU, wall, and RSS without post-hoc promotion.
  - Any failed gate records an explicit scoped negative/conservation verdict explaining which obligations disappeared and which remained conserved.

## 4. Finite Budget

- Single bounded session within the 3.5-hour hold (expires `2026-12-12T20:35:05Z`).
- Track I: exact structural/oracle census on all 431 blocks + 7 shuffled paired rounds (×1 and ×4).
- Track II: exactness + adversarial suite + 7 shuffled paired rounds on `seq` and `bz_w2` (×4) + 3-round quiet per-stage timing dissection.
