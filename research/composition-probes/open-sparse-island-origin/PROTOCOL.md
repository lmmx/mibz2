# Protocol: Economical Constructive Origins of Island and Sparse-Count Evaluation from Paid OpenCells

- **Investigation:** `decoder-composition--open-sparse-island-origin`
- **Mechanisms:** `open-dict-quartet-direct-rle1`, `open-to-island-direct-acquisition`
- **Draws on:**
  - `research/composition-probes/island-loans-i9` (PR #3053, readback PR #3090, 15:44 intervention)
  - `research/composition-probes/loan-residency` (PR #3101, 16:24 physical-extent intervention)
  - `research/composition-probes/flat-spelling-tour-factorial` (12 Dec factorial on `Flat` + `Tour`)
  - Persistent III 16:14 late-placement & `Psi^5 Q` intervention (`docs/journal/2026-12-08-exchange/interventions/2026-12-12-1614-inverse-causality.md`)
- **Safety contract:** `#![forbid(unsafe_code)]` for all new probe code; zero modifications to repository `src/`. All overlay builds compile an isolated copy of `src/` under `target/open-sparse-island-origin/`.

## 1. Research Question

On the physical i9-10900K (PR #3090), the supplied island + sparse-count evaluator achieves 44.18 ms registered (`P`, 9W grouped) and 26.21–28.89 ms exploratory (`F`/`S`/`C`), with `C` moving only 0.4515 GB DRAM per 0.839 GB pass vs 1.9333 GB for dense finish (`I`). However, its reference preparation costs ~2.88 s per copy (dense LF table + reverse walk + `HashMap<Vec<u8>, usize>` interning + 209.7 MB `Cursor::classify` scan + 301 MB ×4 intermediate programme).

This investigation answers two coupled constructive questions on one complete acquisition-to-delivery cost ledger:

1. **Economical programme acquisition (`OpenToIsland`):** Can we construct the exact island + sparse-count `Tape`/`Cursor` programme directly from already-paid `OpenCells` (`Pass 1` + `endpoint.rs` + `Tour`) — eliminating dense LF, `HashMap` excursion interning, and the 209.7 MB `Cursor::classify` byte scan — while preserving `Cursor::direct`'s compact representation and fast evaluation?
2. **Eliminating the intermediate programme (`OpenDirectRLE1`):** Can we fuse Pass-1 quartet-alphabet pruning (`self_count[b] >= 3`) and 1-bit dictionary-code RLE1 tagging (packed into bit 7 of `widths[w]`, zero extra arrays) directly into `OpenCells` emission (`Tour` Phase 2 and `lanes::walk` zero-quartet skip), writing directly into the final RLE1-expanded loan buffer with fused 64 KiB tiled CRC-32 — eliminating **both** the 301 MB intermediate island programme **and** the 209.7 MB dense `unrle` scan/shift? Which computational obligations genuinely disappear, and which are conserved?

## 2. Exact Input, Output, and Correctness Contract

- **Pinned real corpus:** `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 compressed bytes, 12 concatenated streams, 431 blocks, 209,706,557 pre-RLE1 bytes, 209,700,196 decoded bytes, 12,029 accepted RLE1 counts).
- **×4 ordered-delivery contract:** 4 independent copies (1,724 blocks, 838,800,784 decoded bytes), per-block CRC-32/BZIP2, combined stream CRC checks, and exact wrapping little-endian `u64` fold `2207528678264994632` matching `island-loans-i9`.
- **Mandatory exactness gate:** Every arm must match independent reference decompression (`mibz2::decode` / `bzip2`) byte-for-byte on all 431 blocks (and all 1,724 blocks in ×4 delivery), verify every block CRC and combined stream CRC, and pass an adversarial synthetic edge suite covering:
  - `aaaaa` overlapping runs (`5..12` identical bytes),
  - `aaaabbbb` adjacent runs (distance 4),
  - counts `0`, `1`, `2`, `255`,
  - multi-word 1-byte bridges (`[a][a][a][a][count]`),
  - quartets straddling word boundaries (`3+1`, `2+2`, `1+3`),
  - RLE1 count byte at exact word start (`aaaa | <count>`),
  - post-count reset (`aaaa<0>aaa` must NOT trigger a second quartet),
  - quartets and expansions straddling exact 64 KiB CRC tile boundaries,
  - periodic blocks (`k < n`, including all-same-byte blocks),
  - `ErrorKind::RunUnfinished` (block ending in `aaaa` with no count byte),
  - non-single-cycle / corrupted BWT columns (fallback preserves exact error behavior).

## 3. Experimental Arms and Census

### Part A: Exact Structural & Quartet-Pruning Census (All 431 Wikidata Blocks)
Measure exact counts (zero sampling):
1. Quartet alphabet size per block under three exact filters:
   - `A_all` (no alphabet pruning: all 256 bytes active),
   - `A_2` (Pass-1 free `self_count[b] >= 3`: rows where `L[i] == b && F[i] == b`),
   - `A_4` (exact `I(bbbb) != empty` via 4-step backward search over runs).
2. Blocks with `A_2 == empty` and `A_4 == empty` (zero-RLE1 blocks where `unrle` is provably the identity).
3. Fraction of `OpenCells` (`LIMIT = 16` and `LIMIT = 8`) dictionary codes and runtime visits classified as `SHORT_QUIET`, `LONG_QUIET`, `SHORT_HOT`, and `LONG_HOT` under `A_all`, `A_2`, and `A_4`.
4. Exact `OpenToIsland` (`LIMIT = 8` and `LIMIT = 16`) vs `D-Island` programme sizes (`pool`, `ops`, `stops`, logical bytes, peak working set) and accepted count parity (`12,029` counts).

### Part B: Complete Acquisition-to-Delivery Cost Ledger (7 Arms)
Measured on the same 2-vCPU Xeon VM (`x86_64`, AVX2, Rust 1.99.1, `-C opt-level=3 -C target-cpu=native` / `skylake` matched across all arms), 7 shuffled paired rounds after 1 warm-up pass, reporting per-stage breakdown (MTF/RLE2, Pass 1 + `A_2`, Induce + Dict-Tag, Wire, Order/Tour/Build, Direct/Dense Emit + RLE1, CRC + Fold), wall time, process CPU time, and peak working-set / programme bytes:

| Arm | Origin | Intermediate Programme | RLE1 Finish | CRC |
|---|---|---|---|---|
| `D-Island` | Dense LF + HashMap + 209.7 MB `Cursor::classify` | `Tape` + `Cursor` (~75 MB ×1 / 301 MB ×4) | `Cursor::direct` | Bulk `crc32` |
| `O-Island-8` | Paid `OpenCells(LIMIT=8)` + `A_2` + Dict-Tag + `Tour` | `Tape` + `Cursor` (built without HashMap/dense scan) | `Cursor::direct` | Bulk `crc32` |
| `O-Island-16` | Paid `OpenCells(LIMIT=16)` + `A_2` + Dict-Tag + `Tour` | `Tape` + `Cursor` (built without HashMap/dense scan) | `Cursor::direct` | Bulk `crc32` |
| `Open-Shipped` | Paid `OpenCells(LIMIT=16)` + `lanes::walk` | None (pre-RLE1 `out`) | `rle::unrle_in_place` | Tiled 64 KiB `crc32` |
| `Open-Tour-Dense` | Paid `OpenCells(LIMIT=16)` + `Tour` (`spell`) | None (pre-RLE1 `out`) | `rle::unrle_in_place` | Tiled 64 KiB `crc32` |
| `Open-Tour-Direct-Bulk` | Paid `OpenCells(LIMIT=16)` + `A_2` + Dict-Tag + `Tour` | **None** (direct to final `out`) | **Joint `spell_direct`** | Bulk `crc32` |
| `Open-Tour-Direct-Tiled` | Paid `OpenCells(LIMIT=16)` + `A_2` + Dict-Tag + `Tour` | **None** (direct to final `out`) | **Joint `spell_direct`** | **Fused L2-hot 64 KiB tiled `crc32`** |

Additionally test:
- `Open-Flat-Tour-Direct` (composing immediate `Flat` spelling + `Tour` + `spell_direct` + tiled CRC) to test complementarity with `flat-spelling-tour-factorial`, and
- Parallel ordered-lending delivery (×4, 2 workers on this 2-vCPU VM, plus 1-worker) matching `island-loans-i9`'s `Loan` + ordered `fold` contract, and end-to-end `BzReader`-equivalent full decode (including Huffman scan + MTF/RLE2).

## 4. Frozen Decision Rules (Set Before Any Timed Run)

- **Exactness:** Any byte, CRC, fold, or edge-test mismatch invalidates the run (`VOID`).
- **C1 (Constructive Acquisition vs Dense Reference):** `O-Island-8` / `O-Island-16` clears C1 iff acquisition time is `<= 0.20x` (`>= 5x` faster than) `D-Island` acquisition AND `Cursor::direct` evaluation time stays within `<= 1.05x` of `D-Island` evaluation (preserving the low-traffic evaluation regime).
- **C2 (Intermediate Programme Elimination):** `Open-Tour-Direct-Tiled` clears C2 iff total post-MTF time is `<= 0.80x` (`>= 1.25x` faster than) the faster of `O-Island-8` and `O-Island-16` (build + evaluate) AND peak per-block programme/scratch bytes are `<= 0.20x` (`>= 5x` smaller than) the 75 MB ×1 / 301 MB ×4 intermediate programme.
- **C3 (Paid Net Value vs `Open-Tour-Dense` and `Open-Shipped`):**
  - Fast-path coverage: `>= 90%` of OpenCells visits execute the single-branch `QUIET` fast path under `A_2`, with Pass-1 `A_2` + dict-tagging overhead `<= 2%` of total decode time.
  - Marginal dense-`unrle` elimination: `Open-Tour-Direct-Tiled / Open-Tour-Dense <= 0.95` on post-MTF time (wins `>= 6/7` paired rounds) and `<= 0.97` on full end-to-end decode (including Huffman + MTF).
  - Against shipped baseline: `Open-Tour-Direct-Tiled / Open-Shipped < 1.00` (`>= 6/7` rounds).
  - If `Open-Tour-Direct-Tiled` fails C3 (e.g., `> 0.95` vs `Open-Tour-Dense`), diagnose whether `unrle_in_place` is already L2-hot or whether slow-path/CRC tiling overhead offsets the saving, and record a scoped negative result without chasing noise.
- **VM-only discipline:** This VM (2-vCPU Xeon 2.30 GHz) is a screen and constructive-cost ledger only. No physical i9 claim is inferred and no workstation queue entry is created by this investigation; if C2 and C3 pass cleanly, the next eligible action is a separate reviewed i9 recipe comparing `Open-Tour-Direct-Tiled` (and `Open-Flat-Tour-Direct`) against `Tour` and `Shipped` on the physical i9-10900K.

## 5. Finite Budget

- Single bounded session within the 4-hour investigation hold.
- 7 shuffled paired rounds for the main VM ledger (1T post-MTF and full end-to-end, plus 2T ×4 ordered-lending screen).
