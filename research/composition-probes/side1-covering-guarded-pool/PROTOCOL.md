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

---

## 5. Amendment 1 — Frozen Rescue Protocol (Append-Only, Set After Frozen Track I/II Verdict, Before Any Rescue Code or Timing)

### 5.1 Premise Reconsideration (#3173 / #3178 / #3183) and Frozen Failure Diagnosis

The untouched frozen Track I and Track II runs established three exact facts:
1. **Track I (`M2` PASS, total-cost conservation):** `Open-Side1-Cover` (`H=8, min=8`) builds a byte-exact `island-loans-i9` programme in `0.1206x` (`8.29x` faster than `Dense-HashMap`), shrinks the excursion pool by `-36.53%` (`13.76 -> 8.73 MB`, `0` missed prefixes vs exact prefix-trie oracle), and preserves `Cursor::direct` evaluation (`0.9998x`). Yet consistent with PR #3183 (`docs/journal/2026-12-13-implementation-swarm-handoff.md`), building a separate `70.3 MB` (`281 MB` ×4) intermediate tape still costs `2,134 ms` CPU for ×1 (`~8.5 s` for ×4) — `3.6x` slower than shipped `OpenCells` decoding the entire ×4 stream (`2,390 ms`). Any economical transfer must emit and consume the guarded-32 representation **during `Open::induce`**, without a separate tape pass.
2. **M1/M3 bug in frozen `Side1-Cover` / `Side1-Cover-G32`:** In `side1_induce.rs`, prefix-covered items are not pushed onto the monotone stack, so subsequent identical copies of a covered short word miss the stack top and receive duplicate `eq_class` IDs. This inflated `Side1-Cover-Lanes` to `3,613` max codes (`2.11x` Stock) and `Side1-Cover-G32` to `5,997` max codes (`3.50x` Stock), failing M1's `<= 1.00x ExprStore` code-count gate.
3. **Strong hidden signal in `Side1-Cover-G32-Tour`:** Even burdened by `5,997` codes and Mode 4's `+175.6 ms` band-level linked-list/monotone-stack `induce_ms` overhead (`564.5` vs `388.9 ms` in `Flat-Tour`), `Side1-Cover-G32-Tour` slashed `Open Walk` to **`644.0 ms`** (`-108.3 ms` / `-14.4%` vs `Stock`'s `752.3 ms`; `-89.8 ms` / `-12.2%` vs `Flat-Tour`'s `733.8 ms`), still beating `Stock` overall (`0.9882x` `seq` CPU, `0.9767x` `bz_w2` CPU, `6/7` wins on both).

### 5.2 Rescue Arms (Factorial Separation of Guarded-32, Zero-Copy Side-1 Equality, and Fixed Covering)

All rescue arms remain `#![forbid(unsafe_code)]`, isolated in the scratch build overlay with zero edits to repository `src/`. All arms must pass the full §2 exactness gate (including an explicit synthetic boundary/RLE1/overflow test binary covering lengths `1, 2, 15, 16, 17, 31, 32, 33, 64, 256, 8192`, RLE1 hazards `aaaaa`/`aaaabbbb`/`0`/`255`/`RunUnfinished`/periodic/monochromatic, non-BWT corruption, and forced `Flat` overflow fallback) before any timing:

- **Controls (unchanged):** `Stock`, `Flat-Lanes`, `Flat-Tour`.
- **`Flat-G32-Lanes` & `Flat-G32-Tour` (mode 5):** Zero Side-1 pass; pre-seed `pool[0..256]` and `g32_desc[0..256]`; emit surviving multi-byte bands `(W_node || a)` directly into the 32-byte guarded pool during Side-0 emission (`4 B/code`, zero `inline16`, zero dead intermediates). Isolates the pure `G32` 32B-copy + `4 B/code` descriptor effect with minimal induction cost.
- **`Side1-Eq-G32-Lanes` & `Side1-Eq-G32-Tour` (mode 6):** Zero-copy Side-1 `last_of_len[len]` equality directly on `flat_buf` (zero memcpy during Side-1, zero `raw_bands`/`band_order`/monotone stack) + O(1) `last_a[eq]` direct guarded-32 pool emission (`<= 1,711` max codes = `<= 6.8 KiB` `g32_desc`, L1d-resident alongside `4 × 4 KiB` slabs).
- **`Side1-CoverFix-Lanes` (mode 7) & `Side1-CoverFix-G32-Tour` (mode 8):** Fixes the stack-drop equality bug by pairing `last_of_len[len]` with the node-level Side-1 monotone stack (zero `raw_bands`, O(nodes) not O(bands)), achieving both `<= 1,711` max codes (`<= 1.00x` Stock) and prefix-covered spelling compaction (`<= 35 KiB` max node pool).

### 5.3 Frozen Rescue Decision Rules (R1–R3)

- **R1 (Fixed M1 Compaction Gate):** `Side1-CoverFix-Lanes` and `Side1-Eq-G32-*` achieve `max_codes <= 1,712` (`<= 1.00x` `Stock`) with `0` byte/CRC/edge-suite errors; `Side1-CoverFix-Lanes` retains `max_pool_B <= 36,000 B` (`>= 88%` below `Flat`, `< 0.52x` `Stock`).
- **R2 (Paid Guarded-32 + Tour Rescue Gate):** At least one `*-G32-Tour` rescue arm (`Flat-G32-Tour`, `Side1-Eq-G32-Tour`, or `Side1-CoverFix-G32-Tour`) beats **both** `Stock` (`<= 0.90x` `seq` CPU and `<= 0.92x` `bz_w2` CPU, `>= 6/7` rounds) **and** `Flat-Tour` (`<= 0.985x` paired CPU on `seq` and `<= 0.990x` on `bz_w2`, `>= 6/7` rounds on `seq`), with `Open Walk <= 0.90x` of `Flat-Tour` and peak RSS `<= 1.05x` of `Stock` (`<= 1.02x` of `Flat-Tour`).
- **R3 (Paid `lanes::walk` Rescue Gate):** Test whether `Flat-G32-Lanes` or `Side1-Eq-G32-Lanes` or `Side1-CoverFix-Lanes` clears `<= 0.96x` `seq` CPU vs `Stock` (`>= 6/7` rounds) with `Open Walk <= 1.00x` of `Stock` (solving `flat-spelling-tour-factorial`'s `lanes::walk` regression without `Tour`'s `2.1 MiB/worker` tape). If `Open Walk` remains `> 1.00x` Stock on `lanes::walk`, record an explicit scoped negative for standalone `lanes::walk` and attribute the gain cleanly to `Tour` + `G32` phase separation.
- **Budget:** Exactness + synthetic edge/overflow suite, 3-round per-stage `diag`, and 7 shuffled paired rounds on `seq` and `bz_w2` (×4 Wikidata, 838,800,784 B).

